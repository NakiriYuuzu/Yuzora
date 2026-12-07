//! One ACP session per agent pane, keyed by the pane's terminal id.
//!
//! A session owns the agent's process (started in the pane's folder, in its
//! own process group, without a console window on Windows), a writer thread
//! for its stdin, a reader thread for its stdout (one JSON-RPC message per
//! line), the requests it is waiting on, and the [`Transcript`] every message
//! folds into. The view long-polls it with [`Session::poll`].
//!
//! What this client offers the agent: `fs/read_text_file` (local files, up to
//! [`READ_LIMIT`]). No terminals, no writes: the agent does those itself.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, mpsc};
use std::time::Duration;

use serde_json::{Value, json};

use crate::transcript::{self, Event, Phase, Transcript};
use crate::wire::{self, Incoming, StopReason};

/// The largest file `fs/read_text_file` answers with.
pub const READ_LIMIT: u64 = 8 << 20;
/// Lines of the agent's stderr kept to say why it ended.
const STDERR_LINES: usize = 12;
/// How long an agent that exited gets to finish its stderr: a program it
/// started can hold that open long after it is gone.
const STDERR_WAIT: Duration = Duration::from_millis(500);

static SESSIONS: LazyLock<Mutex<HashMap<String, Arc<Session>>>> = LazyLock::new(Default::default);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `terminal`'s session of `argv` in `cwd`: the one running when it was
/// started that way, else a new one. The one it replaces (it ended, or the
/// terminal has run another agent or moved to another folder since) is
/// closed and its agent stopped.
pub fn open(terminal: &str, argv: &[String], cwd: &str) -> Arc<Session> {
    let mut all = lock(&SESSIONS);
    if let Some(s) = all.get(terminal)
        && !s.ended()
        && s.argv == argv
        && s.cwd == cwd
    {
        return s.clone();
    }
    if let Some(old) = all.remove(terminal) {
        old.close();
    }
    let s = Session::start(argv, cwd);
    all.insert(terminal.to_owned(), s.clone());
    s
}

pub fn get(terminal: &str) -> Option<Arc<Session>> {
    lock(&SESSIONS).get(terminal).cloned()
}

/// Ends `terminal`'s session, if it has one, and stops its agent.
pub fn close(terminal: &str) {
    let s = lock(&SESSIONS).remove(terminal);
    if let Some(s) = s {
        s.close();
    }
}

pub struct Session {
    state: Mutex<State>,
    /// Lines for the writer thread (never blocks the caller).
    out: mpsc::Sender<String>,
    stderr: Mutex<VecDeque<String>>,
    /// What it started, and where: open() reattaches only to the same.
    argv: Vec<String>,
    cwd: String,
}

#[derive(Default)]
struct State {
    transcript: Transcript,
    session_id: Option<String>,
    next_id: u64,
    pending: HashMap<u64, Pending>,
    /// The permission requests waiting for the person, by JSON-RPC id, in
    /// the order they came: the transcript shows the first.
    asking: VecDeque<(Value, Event)>,
    waiters: Vec<async_channel::Sender<()>>,
    child: Option<Child>,
    closed: bool,
}

/// What one of our requests was.
#[derive(Debug, Clone, Copy)]
enum Pending {
    Initialize,
    NewSession,
    Prompt,
}

impl Session {
    fn start(argv: &[String], cwd: &str) -> Arc<Session> {
        let (out, lines) = mpsc::channel();
        let session = Arc::new(Session {
            state: Mutex::default(),
            out,
            stderr: Mutex::default(),
            argv: argv.to_vec(),
            cwd: cwd.to_owned(),
        });
        if let Err(reason) = session.clone().run(argv, lines) {
            let mut st = lock(&session.state);
            session.apply(&mut st, Event::Ended(Some(reason)));
            stop(&mut st);
        }
        session
    }

    fn run(self: Arc<Self>, argv: &[String], lines: mpsc::Receiver<String>) -> Result<(), String> {
        let mut child = spawn(argv, &self.cwd)?;
        let (Some(stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
            return Err("The agent started without its pipes.".into());
        };
        lock(&self.state).child = Some(child);
        let thread = |name: &str| std::thread::Builder::new().name(format!("yuzora-acp-{name}"));
        thread("write").spawn(move || write_lines(lines, stdin)).map_err(|e| e.to_string())?;
        let tail = self.clone();
        let (done, stderr_done) = mpsc::channel::<()>();
        thread("stderr")
            .spawn(move || {
                let _done = done;
                tail.keep_stderr(stderr);
            })
            .map_err(|e| e.to_string())?;
        let reader = self.clone();
        thread("read").spawn(move || reader.read(stdout, stderr_done)).map_err(|e| e.to_string())?;
        let mut st = lock(&self.state);
        let params = json!({
            "protocolVersion": wire::PROTOCOL_VERSION,
            "clientCapabilities": { "fs": { "readTextFile": true, "writeTextFile": false }, "terminal": false },
            "clientInfo": { "name": "yuzora", "title": "Yuzora", "version": yuzora_core::VERSION },
        });
        self.request(&mut st, Pending::Initialize, "initialize", params);
        Ok(())
    }

    /// The transcript once it is past `since` (or the session is over), or
    /// a channel that wakes when it changes.
    pub fn poll(&self, since: f64) -> Result<Transcript, async_channel::Receiver<()>> {
        let mut st = lock(&self.state);
        if st.transcript.rev as f64 > since || st.closed || matches!(st.transcript.phase, Phase::Ended { .. }) {
            return Ok(st.transcript.clone());
        }
        let (tx, rx) = async_channel::bounded(1);
        st.waiters.push(tx);
        Err(rx)
    }

    pub fn status(&self) -> &'static str {
        transcript::status(&lock(&self.state).transcript)
    }

    fn ended(&self) -> bool {
        matches!(lock(&self.state).transcript.phase, Phase::Ended { .. })
    }

    /// Starts a turn with the person's message.
    pub fn send(&self, text: String) -> Result<(), String> {
        let mut st = lock(&self.state);
        match (&st.transcript.phase, st.session_id.clone()) {
            (Phase::Ready, Some(id)) => {
                self.apply(&mut st, Event::Sent(text.clone()));
                let params = json!({ "sessionId": id, "prompt": [{ "type": "text", "text": text }] });
                self.request(&mut st, Pending::Prompt, "session/prompt", params);
                Ok(())
            }
            (Phase::Working, _) => Err("[busy] the agent is still on the last message".into()),
            (Phase::Ended { .. }, _) => Err("[ended] the session has ended".into()),
            _ => Err("[starting] the agent is still starting".into()),
        }
    }

    /// Asks the agent to stop the turn; every permission request waiting is
    /// answered as cancelled, as the protocol asks. The turn ends when the
    /// agent says so.
    pub fn cancel(&self) {
        let mut st = lock(&self.state);
        if st.transcript.phase != Phase::Working {
            return;
        }
        for (id, _) in std::mem::take(&mut st.asking) {
            let _ = self.out.send(wire::response(&id, json!({ "outcome": { "outcome": "cancelled" } })));
        }
        self.apply(&mut st, Event::Answered);
        if let Some(id) = &st.session_id {
            let _ = self.out.send(wire::notification("session/cancel", json!({ "sessionId": id })));
        }
    }

    /// Answers permission request `request` (the open one, as the transcript
    /// shows it) with one of its options, or `None` for cancelled; the next
    /// one waiting shows then.
    pub fn answer(&self, request: &str, option: Option<String>) -> Result<(), String> {
        let mut st = lock(&self.state);
        let Some(ask) = st.transcript.permission.as_ref().filter(|a| a.id == request) else {
            return Err(format!("[stale] request {request:?} is not the open one"));
        };
        if let Some(o) = &option
            && !ask.options.iter().any(|x| &x.id == o)
        {
            return Err(format!("[bad_option] {o:?} is not one of the options"));
        }
        let Some((id, _)) = st.asking.pop_front() else {
            return Ok(());
        };
        let outcome = match option {
            Some(o) => json!({ "outcome": "selected", "optionId": o }),
            None => json!({ "outcome": "cancelled" }),
        };
        let _ = self.out.send(wire::response(&id, json!({ "outcome": outcome })));
        self.apply(&mut st, Event::Answered);
        self.ask_next(&mut st);
        Ok(())
    }

    /// Shows the first permission request waiting, if any.
    fn ask_next(&self, st: &mut State) {
        if let Some((_, asked)) = st.asking.front() {
            let asked = asked.clone();
            self.apply(st, asked);
        }
    }

    fn close(&self) {
        let mut st = lock(&self.state);
        st.closed = true;
        self.apply(&mut st, Event::Ended(None));
        stop(&mut st);
    }

    fn request(&self, st: &mut State, kind: Pending, method: &str, params: Value) {
        st.next_id += 1;
        st.pending.insert(st.next_id, kind);
        let _ = self.out.send(wire::request(st.next_id, method, params));
    }

    /// Folds `event` in and wakes whoever waits; the pane headers redraw when
    /// the session's status word changes.
    fn apply(&self, st: &mut State, event: Event) {
        let before = transcript::status(&st.transcript);
        if transcript::apply(&mut st.transcript, event) {
            for w in st.waiters.drain(..) {
                let _ = w.try_send(());
            }
            if transcript::status(&st.transcript) != before {
                yuzora_core::js::request_refresh();
            }
        }
    }

    /// `stderr_done` disconnects when the stderr thread is done.
    fn read(self: Arc<Self>, stdout: impl Read, stderr_done: mpsc::Receiver<()>) {
        let mut reader = BufReader::new(stdout);
        let mut line = Vec::new();
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if let Some(message) = wire::parse(&String::from_utf8_lossy(&line)) {
                        self.handle(message);
                    }
                }
            }
        }
        // Its output closed: the agent is gone or going.
        let child = lock(&self.state).child.take();
        let code = child.and_then(|mut c| c.wait().ok()).and_then(|s| s.code());
        let _ = stderr_done.recv_timeout(STDERR_WAIT);
        let said: Vec<String> = lock(&self.stderr).iter().cloned().collect();
        let mut reason = match code {
            Some(0) => "The agent exited.".to_owned(),
            Some(n) => format!("The agent exited with code {n}."),
            None => "The agent stopped.".to_owned(),
        };
        if !said.is_empty() {
            reason = format!("{reason}\n\n{}", said.join("\n"));
        }
        let mut st = lock(&self.state);
        if !st.closed {
            self.apply(&mut st, Event::Ended(Some(reason)));
        }
    }

    fn keep_stderr(&self, stderr: impl Read) {
        for line in BufReader::new(stderr).lines() {
            let Ok(line) = line else { break };
            let mut tail = lock(&self.stderr);
            if tail.len() == STDERR_LINES {
                tail.pop_front();
            }
            tail.push_back(line);
        }
    }

    fn handle(&self, message: Incoming) {
        let event = transcript::event_of(&message);
        let mut st = lock(&self.state);
        if st.closed {
            return;
        }
        match message {
            Incoming::Response { id, result } => match (st.pending.remove(&id), result) {
                (Some(Pending::Initialize), Ok(_)) => {
                    let params = json!({ "cwd": self.cwd, "mcpServers": [] });
                    self.request(&mut st, Pending::NewSession, "session/new", params);
                }
                (Some(Pending::NewSession), Ok(r)) => match r.get("sessionId").and_then(Value::as_str) {
                    Some(id) => {
                        st.session_id = Some(id.to_owned());
                        self.apply(&mut st, Event::Ready);
                    }
                    None => {
                        self.apply(&mut st, Event::Ended(Some("The agent started no session.".into())));
                        stop(&mut st);
                    }
                },
                (Some(Pending::Prompt), Ok(r)) => {
                    let reason = serde_json::from_value(r["stopReason"].clone()).unwrap_or(StopReason::Other);
                    // The turn is over: what it asked is moot (the transcript drops it too).
                    st.asking.clear();
                    self.apply(&mut st, Event::TurnEnded(reason));
                }
                (Some(Pending::Initialize | Pending::NewSession), Err(e)) => {
                    self.apply(&mut st, Event::Ended(Some(e.message)));
                    stop(&mut st);
                }
                (Some(Pending::Prompt), Err(e)) => {
                    st.asking.clear();
                    self.apply(&mut st, Event::TurnFailed(e.message));
                }
                (None, _) => {}
            },
            Incoming::Request { id, method, params } => match (method.as_str(), event) {
                ("session/request_permission", Some(asked)) => {
                    // One question at a time: a later one waits until this one is answered.
                    st.asking.push_back((id, asked));
                    if st.asking.len() == 1 {
                        self.ask_next(&mut st);
                    }
                }
                ("session/request_permission", None) => {
                    let _ = self.out.send(wire::error_response(&id, -32602, "Invalid params"));
                }
                ("fs/read_text_file", _) => {
                    // Read here, on the reader: the agent waits for it anyway.
                    drop(st);
                    let line = match read_text_file(&params, &self.cwd) {
                        Ok(content) => wire::response(&id, json!({ "content": content })),
                        Err(e) => wire::error_response(&id, -32603, &e),
                    };
                    let _ = self.out.send(line);
                }
                _ => {
                    let _ = self.out.send(wire::error_response(&id, -32601, "Method not found"));
                }
            },
            Incoming::Notification { .. } => {
                if let Some(e) = event {
                    self.apply(&mut st, e);
                }
            }
        }
    }
}

/// Stops the agent, if it still runs, off the caller's thread (taskkill on
/// Windows takes a while).
fn stop(st: &mut State) {
    if let Some(mut child) = st.child.take() {
        let _ = std::thread::Builder::new().name("yuzora-acp-stop".into()).spawn(move || {
            yuzora_core::remote::kill_tree(&mut child);
            let _ = child.wait();
        });
    }
}

fn spawn(argv: &[String], cwd: &str) -> Result<Child, String> {
    let (program, args) = argv.split_first().ok_or("There is nothing to start.")?;
    let mut cmd = Command::new(program);
    cmd.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // The app has no console on Windows: without this the agent opens a window.
    yuzora_core::spawn::no_window(&mut cmd);
    // Its own process group, so closing the view ends everything it started (npx's node too).
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    cmd.spawn().map_err(|e| format!("Couldn't start {program}: {e}"))
}

fn write_lines(lines: mpsc::Receiver<String>, mut stdin: ChildStdin) {
    for line in lines {
        if stdin.write_all(line.as_bytes()).and_then(|()| stdin.write_all(b"\n")).and_then(|()| stdin.flush()).is_err() {
            break;
        }
    }
}

/// `fs/read_text_file`: `line` is 1-based, `limit` counts lines.
fn read_text_file(params: &Value, cwd: &str) -> Result<String, String> {
    let path = params["path"].as_str().ok_or("no path")?;
    let path = Path::new(cwd).join(path);
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    // Only a file: a link in the repo can point at a device that never ends,
    // or at a FIFO that blocks whoever opens it (this runs on the reader).
    if !std::fs::metadata(&path).map_err(failed)?.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path).and_then(|f| f.take(READ_LIMIT + 1).read_to_end(&mut bytes)).map_err(failed)?;
    if bytes.len() as u64 > READ_LIMIT {
        return Err(format!("{} is larger than {} MiB", path.display(), READ_LIMIT >> 20));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{} is not UTF-8 text", path.display()))?;
    let (line, limit) = (params["line"].as_u64(), params["limit"].as_u64());
    if line.is_none() && limit.is_none() {
        return Ok(text);
    }
    let from = line.unwrap_or(1).saturating_sub(1) as usize;
    let lines = text.split_inclusive('\n').skip(from);
    Ok(match limit {
        Some(n) => lines.take(n as usize).collect(),
        None => lines.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_text_file_takes_a_line_range() {
        let dir = std::env::temp_dir().join(format!("yuzora-acp-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        let cwd = dir.to_str().unwrap();
        let read = |p: Value| read_text_file(&p, cwd);
        assert_eq!(read(json!({ "path": "a.txt" })).unwrap(), "one\ntwo\nthree\n");
        assert_eq!(read(json!({ "path": dir.join("a.txt"), "line": 2, "limit": 1 })).unwrap(), "two\n");
        assert_eq!(read(json!({ "path": "a.txt", "line": 3 })).unwrap(), "three\n");
        assert!(read(json!({ "path": "missing.txt" })).is_err());
        assert!(read(json!({})).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn read_text_file_stops_at_its_limit() {
        let dir = std::env::temp_dir().join(format!("yuzora-acp-limit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("full.txt"), "a".repeat(READ_LIMIT as usize)).unwrap();
        std::fs::write(dir.join("over.txt"), "a".repeat(READ_LIMIT as usize + 1)).unwrap();
        let cwd = dir.to_str().unwrap();
        assert_eq!(read_text_file(&json!({ "path": "full.txt" }), cwd).unwrap().len(), READ_LIMIT as usize);
        assert!(read_text_file(&json!({ "path": "over.txt" }), cwd).unwrap_err().contains("larger than 8 MiB"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A repo's file can be a link to a device that never ends, or a FIFO
    /// that blocks whoever opens it: the reader thread must not read either.
    #[cfg(unix)]
    #[test]
    fn read_text_file_refuses_what_is_not_a_file() {
        let dir = std::env::temp_dir().join(format!("yuzora-acp-odd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink("/dev/zero", dir.join("zero.md")).unwrap();
        assert!(Command::new("mkfifo").arg(dir.join("fifo.md")).status().unwrap().success());
        let (mut stuck, mut said) = (Vec::new(), Vec::new());
        // The FIFO first: a read of the link that never stops eats memory until the test ends.
        for name in ["fifo.md", "zero.md"] {
            let (tx, rx) = mpsc::channel();
            let cwd = dir.to_str().unwrap().to_owned();
            std::thread::spawn(move || tx.send(read_text_file(&json!({ "path": name }), &cwd)));
            match rx.recv_timeout(std::time::Duration::from_secs(1)) {
                Ok(got) => said.push((name, got)),
                Err(_) => stuck.push(name),
            }
        }
        assert!(stuck.is_empty(), "still reading {stuck:?}");
        for (name, got) in said {
            assert!(got.as_ref().is_err_and(|e| e.ends_with("is not a file")), "{name}: {got:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
