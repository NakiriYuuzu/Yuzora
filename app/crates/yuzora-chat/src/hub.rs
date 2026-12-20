//! Sessions: which agent a terminal runs, where its transcript is, who is watching.
//!
//! Nothing here wakes up on its own while agents are idle: the transcript is
//! followed by the OS file watcher, statuses by the core's event stream, and the
//! screen is read only while an agent works and a chat view is on screen. An agent
//! on another machine (or, on Windows, in WSL) is read through herdr-core (host.rs):
//! there is no watcher there, so its transcript is read every POLL_IDLE while a view
//! shows it, every POLL_BUSY while it works.

use crate::agent::{Agent, Proc};
use crate::chat::Log;
use crate::host::{Core, LOCAL, Look, same_dir, same_path, under};
use crate::{files, hc, screen};
use notify::{RecursiveMode, Watcher};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TICK: Duration = Duration::from_millis(125);
const TICK_WAITING: Duration = Duration::from_millis(600);
/// The screen of a terminal on another machine is read over the network: less often.
const TICK_ELSEWHERE: Duration = Duration::from_millis(400);
const POLL_BUSY: Duration = Duration::from_millis(700);
const POLL_IDLE: Duration = Duration::from_secs(2);
/// Without a status from the program, a turn counts as working while its
/// transcript grows or a spinner shows, and for this long after.
const SIGNAL: Duration = Duration::from_secs(6);
/// How long the screen is read, at TICK, after keys go to the agent from the chat view: what
/// they change (a panel's selection, a menu that closes) shows at once.
pub const LOOK_AFTER_KEYS: Duration = Duration::from_millis(2500);
/// While a message from the chat view goes in (terminal.send can wait seconds): a slash
/// command's panel shows as it opens, not once the send has answered.
pub const LOOK_WHILE_SENDING: Duration = Duration::from_secs(15);
const FIRST_PAGE: usize = 60;
const MAX_READ: u64 = 16 << 20;
const STALE_INDEX: Duration = Duration::from_secs(30);

pub struct Client {
    out: Mutex<TcpStream>,
    pub visible: AtomicBool,
    alive: AtomicBool,
    pub terminal: Mutex<Option<String>>,
}

impl Client {
    pub fn new(out: TcpStream) -> Arc<Client> {
        let _ = out.set_write_timeout(Some(Duration::from_secs(3)));
        Arc::new(Client {
            out: Mutex::new(out),
            visible: AtomicBool::new(true),
            alive: AtomicBool::new(true),
            terminal: Mutex::new(None),
        })
    }

    fn send_line(&self, line: &str) -> bool {
        if !self.alive.load(Ordering::Relaxed) {
            return false;
        }
        let ok = self.out.lock().map(|mut o| o.write_all(line.as_bytes()).is_ok()).unwrap_or(false);
        if !ok {
            self.alive.store(false, Ordering::Relaxed);
        }
        ok
    }

    pub fn send(&self, v: &Value) -> bool {
        let mut line = v.to_string();
        line.push('\n');
        self.send_line(&line)
    }
}

fn broadcast(subs: &mut Vec<Arc<Client>>, v: &Value) {
    let mut line = v.to_string();
    line.push('\n');
    subs.retain(|c| c.send_line(&line));
}

pub struct Session {
    pub terminal: String,
    /// The machine it is read through, when that isn't this computer's own files.
    core: Option<Arc<Core>>,
    st: Mutex<State>,
    /// One bind at a time: two at once would each watch a folder and keep one.
    binding: Mutex<()>,
    /// One read of the transcript at a time; the state isn't held while it reads.
    pumping: Mutex<()>,
}

impl Session {
    fn look(&self) -> &dyn Look {
        match &self.core {
            Some(c) => &**c,
            None => &LOCAL,
        }
    }
}

/// A path as watched: its real path, without Windows' `\\?\` (which canonicalize adds and
/// the events may not carry).
fn real(p: &Path) -> Option<PathBuf> {
    let r = std::fs::canonicalize(p).ok()?;
    Some(PathBuf::from(crate::host::plain(&r.to_string_lossy())))
}

/// What changed paths touch: (the transcript's folder, a file that names the conversation).
/// Paths compare as the OS does (Windows: any case, either slash, with or without `\\?\`).
fn hits<'a>(watching: Option<&Path>, side: impl IntoIterator<Item = &'a Path>, paths: &[PathBuf]) -> (bool, bool) {
    let binding = side.into_iter().any(|f| paths.iter().any(|p| same_path(p, f)));
    let transcript = watching.is_some_and(|d| paths.iter().any(|p| under(p, d) || under(d, p)));
    (transcript, binding)
}

/// A file beside the transcript, watched under key (the file itself, or its folder
/// where the OS loses a file that is replaced, or the file isn't made yet).
struct SideWatch {
    path: PathBuf,
    key: PathBuf,
    file: PathBuf,
}

#[derive(Default)]
struct State {
    agent: Option<Agent>,
    foreground: Option<(i64, bool)>,
    // Closing a sibling pi does not make its recent transcript ours.
    shared_pi: bool,
    /// The agent the view says the terminal runs (its program key), for where the
    /// foreground can't be told (Windows).
    hint: Option<Agent>,
    cwd: String,
    /// The home folder on the agent's machine.
    home: Option<PathBuf>,
    path: Option<PathBuf>,
    watching: Option<PathBuf>,
    side: Vec<SideWatch>,
    offset: u64,
    partial: Vec<u8>,
    log: Log,
    context_limit: Option<u64>,
    status: Value,
    status_version: u64,
    subs: Vec<Arc<Client>>,
    ticking: bool,
    /// The screen shows the line the agent animates while it works.
    spinning: bool,
    prompt: Value,
    /// A panel the agent opened (/usage, …) and how full its footer says the context is.
    panel: Value,
    screen: Value,
    /// Read the screen once even if nothing works: a chat view just opened.
    glance: bool,
    signal: Option<Instant>,
    /// A message was just sent from the chat view: a turn should start.
    expect: Option<Instant>,
    /// Read the screen often until then: keys or a message just went in from the chat view.
    look: Option<Instant>,
    /// Its last view left: it is on its way out of the map, and keeps no watch.
    closed: bool,
    /// Another machine's transcript is being read on a timer.
    polling: bool,
    /// Another machine's side files, and when each was last written.
    side_seen: Vec<(PathBuf, Option<SystemTime>)>,
}

impl State {
    fn usage(&self) -> Value {
        let mut usage = self.log.usage.json();
        if let Some(limit) = self.context_limit {
            usage["limit"] = json!(limit);
        }
        usage
    }

    // A delayed terminal.get can be the first to see a completed turn.
    // Notify the pane here too, even if its transcript hasn't changed.
    fn apply_status(&mut self, status: Value) -> bool {
        self.status_version += 1;
        if status == self.status {
            return false;
        }
        let was = self.activity();
        self.status = status;
        let now = self.activity();
        if now != was {
            broadcast(&mut self.subs, &json!({"ev": "state", "working": now.0, "blocked": now.1}));
        }
        now.0 && !was.0
    }

    /// (working, blocked): the program's own word when it gives one.
    fn activity(&self) -> (bool, bool) {
        match self.status["state"].as_str() {
            Some("working") => (true, false),
            Some("blocked") => (false, true),
            Some(_) => (false, false),
            None => {
                let recent = self.signal.is_some_and(|t| t.elapsed() < SIGNAL);
                let expecting = self.expect.is_some_and(|t| t.elapsed() < SIGNAL);
                ((self.log.turn_open && recent || expecting) && self.prompt.is_null(), !self.prompt.is_null())
            }
        }
    }

    /// Whether to keep reading the screen: something works or waits, a menu or a panel is
    /// open (an agent that reports its state may not call a menu blocked: /model), a message
    /// or keys were just sent (they may open or change one), or a view just opened.
    fn reading(&self) -> bool {
        let (w, b) = self.activity();
        w || b
            || self.glance
            || !self.panel.is_null()
            || !self.prompt.is_null()
            || self.expect.is_some_and(|t| t.elapsed() < SIGNAL)
            || self.looking_closely()
    }

    fn looking_closely(&self) -> bool {
        self.look.is_some_and(|t| Instant::now() < t)
    }

    fn session(&self) -> Option<String> {
        self.agent.zip(self.path.as_deref()).and_then(|(a, p)| a.session_id(p))
    }

    fn looking(&self) -> bool {
        self.subs.iter().any(|c| c.visible.load(Ordering::Relaxed))
    }
}

pub struct Hub {
    pub hc: hc::Bin,
    pub home: PathBuf,
    /// herdr-core runs its terminals somewhere this process can't read directly (WSL on Windows).
    core_elsewhere: bool,
    cores: Mutex<HashMap<Option<String>, Arc<Core>>>,
    rpc: Mutex<Option<hc::Conn>>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    statuses: Mutex<HashMap<String, Value>>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    watched: Mutex<HashMap<PathBuf, usize>>,
    indexes: Mutex<HashMap<String, Arc<files::Index>>>,
    me: Weak<Hub>,
}

impl Hub {
    #[cfg(test)]
    pub fn new(hc: PathBuf, home: PathBuf) -> Arc<Hub> {
        Hub::with(hc::Bin::at(hc), home, false)
    }

    pub fn with(hc: hc::Bin, home: PathBuf, core_elsewhere: bool) -> Arc<Hub> {
        Arc::new_cyclic(|me| Hub {
            hc,
            home,
            core_elsewhere,
            cores: Mutex::new(HashMap::new()),
            rpc: Mutex::new(None),
            sessions: Mutex::new(HashMap::new()),
            statuses: Mutex::new(HashMap::new()),
            watcher: Mutex::new(None),
            watched: Mutex::new(HashMap::new()),
            indexes: Mutex::new(HashMap::new()),
            me: me.clone(),
        })
    }

    pub fn start(self: &Arc<Self>) {
        self.start_watcher();
        let (a, b) = (Arc::downgrade(self), Arc::downgrade(self));
        let bin = self.hc.clone();
        std::thread::spawn(move || {
            hc::follow(
                bin,
                move |terms| {
                    if let Some(h) = a.upgrade() {
                        h.on_snapshot(terms)
                    }
                },
                move |t, ty, data| {
                    if let Some(h) = b.upgrade() {
                        h.on_event(t, ty, data)
                    }
                },
            )
        });
    }

    fn start_watcher(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        let w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let (Ok(ev), Some(hub)) = (res, me.upgrade()) {
                hub.on_files(&ev.paths);
            }
        });
        if let Ok(w) = w {
            *self.watcher.lock().unwrap() = Some(w);
        }
    }

    pub fn rpc(&self, method: &str, params: Value) -> Result<Value, String> {
        let mut g = self.rpc.lock().unwrap();
        for attempt in 0..2 {
            if g.is_none() {
                *g = Some(hc::Conn::open(&self.hc)?);
            }
            match g.as_mut().unwrap().call(method, params.clone()) {
                Ok(v) => return Ok(v),
                Err(e) if e.starts_with("hc connect") && attempt == 0 => *g = None,
                Err(e) => return Err(e),
            }
        }
        Err("hc connect closed".into())
    }

    fn session(&self, terminal: &str) -> Arc<Session> {
        let mut map = self.sessions.lock().unwrap();
        // A closed session is on its way out: a new view gets a new one.
        if let Some(s) = map.get(terminal).filter(|s| !s.st.lock().unwrap().closed) {
            return s.clone();
        }
        let s = Arc::new(Session {
            terminal: terminal.to_string(),
            core: self.core_of(terminal),
            st: Mutex::new(State::default()),
            binding: Mutex::new(()),
            pumping: Mutex::new(()),
        });
        map.insert(terminal.to_string(), s.clone());
        s
    }

    /// The machine a terminal is read through: another machine's ("box/t3"), or herdr-core's
    /// own where that isn't this computer (WSL); None for this computer's files.
    fn core_of(&self, terminal: &str) -> Option<Arc<Core>> {
        let on = match terminal.split_once('/') {
            Some((machine, _)) => Some(machine.to_string()),
            None if self.core_elsewhere => None,
            None => return None,
        };
        let mut cores = self.cores.lock().unwrap();
        Some(cores.entry(on.clone()).or_insert_with(|| Arc::new(Core::new(self.hc.clone(), on))).clone())
    }

    fn existing(&self, terminal: &str) -> Option<Arc<Session>> {
        self.sessions.lock().unwrap().get(terminal).cloned()
    }

    fn client_session(&self, client: &Client) -> Option<Arc<Session>> {
        let t = client.terminal.lock().unwrap().clone()?;
        self.existing(&t)
    }

    /// The client now follows terminal (which the view says runs hint); answers request
    /// id with its snapshot.
    pub fn watch(&self, client: &Arc<Client>, terminal: &str, hint: Option<Agent>, id: &Value) {
        self.unwatch(client);
        *client.terminal.lock().unwrap() = Some(terminal.to_string());
        loop {
            let s = self.session(terminal);
            if let Some(status) = self.statuses.lock().unwrap().get(terminal) {
                let mut st = s.st.lock().unwrap();
                if st.status_version == 0 {
                    st.apply_status(status.clone());
                }
            }
            s.st.lock().unwrap().hint = hint;
            self.bind(&s);
            let mut st = s.st.lock().unwrap();
            if st.closed {
                // Its last view left while this one came in.
                continue;
            }
            st.subs.push(client.clone());
            if st.log.turn_open {
                // A look at the screen tells whether the turn still runs.
                st.signal = Some(Instant::now());
            }
            st.glance = true;
            // Answered under the lock: no event about the session reaches the view before its snapshot.
            client.send(&json!({"id": id, "state": snapshot(&s.terminal, &st)}));
            drop(st);
            self.kick(&s);
            return;
        }
    }

    pub fn unwatch(&self, client: &Arc<Client>) {
        let Some(t) = client.terminal.lock().unwrap().take() else { return };
        let Some(s) = self.existing(&t) else { return };
        let (empty, dir, side) = {
            let mut st = s.st.lock().unwrap();
            st.subs.retain(|c| !Arc::ptr_eq(c, client));
            let empty = st.subs.is_empty();
            // Closed under the lock: a watch taken for it from now on is let go, not kept.
            st.closed |= empty;
            if empty { (true, st.watching.take(), std::mem::take(&mut st.side)) } else { (false, None, Vec::new()) }
        };
        if empty {
            let mut map = self.sessions.lock().unwrap();
            if map.get(&t).is_some_and(|e| Arc::ptr_eq(e, &s)) {
                map.remove(&t);
            }
            drop(map);
            if let Some(d) = dir {
                self.unwatch_dir(&d);
            }
            for w in side {
                self.unwatch_dir(&w.key);
            }
        }
    }

    pub fn set_visible(&self, client: &Arc<Client>, on: bool) {
        client.visible.store(on, Ordering::Relaxed);
        if let Some(s) = self.client_session(client)
            && on
        {
            {
                let mut st = s.st.lock().unwrap();
                if st.log.turn_open {
                    st.signal = Some(Instant::now());
                }
                st.glance = true;
            }
            self.kick(&s);
            if s.core.is_some() {
                // Read now, not on the next poll.
                let (Some(hub), s) = (self.me.upgrade(), s.clone()) else { return };
                std::thread::spawn(move || hub.pump(&s, false));
            }
        }
    }

    /// No session id is reported by the terminal. With multiple pis in a
    /// folder the transcript's timestamp alone can put it in the wrong pane.
    fn shared_pi_folder(&self, terminal: &str, cwd: &str) -> bool {
        let Ok(list) = self.rpc("terminal.list", json!({})) else { return true };
        list["terminals"].as_array().into_iter().flatten().any(|t| {
            if t["address"].as_str() == Some(terminal)
                || t["name"].as_str() == Some(terminal)
                || !t["exit_code"].is_null()
            {
                return false;
            }
            let hint = t["status"]["app"].as_str().and_then(Agent::from_program);
            let (agent, _, there) = runs(t, hint, cfg!(windows));
            agent == Some(Agent::Pi) && same_dir(&there, cwd)
        })
    }

    /// Which agent and conversation the terminal runs now; reloads when it changed.
    fn bind(&self, s: &Arc<Session>) {
        let _one = s.binding.lock().unwrap();
        if !self.existing(&s.terminal).is_some_and(|e| Arc::ptr_eq(&e, s)) {
            // Nobody watches it any more (a late rebind): nothing to load or watch.
            return;
        }
        let status_version = s.st.lock().unwrap().status_version;
        let info = self.rpc("terminal.get", json!({"terminal": s.terminal})).unwrap_or(Value::Null);
        let hint = s.st.lock().unwrap().hint;
        let (agent, pid, cwd) = runs(&info, hint, cfg!(windows));
        let born = info["created_ms"].as_u64().map(|ms| UNIX_EPOCH + Duration::from_millis(ms));
        let home = match &s.core {
            Some(c) => c.home(),
            None => Some(self.home.clone()),
        };
        let r = pid.map(|(pid, own)| Proc { pid, own, cwd: &cwd, born });
        let mut binding = crate::pi::Binding::default();
        let (screen, previous);
        if agent == Some(Agent::Pi) && s.core.is_none() {
            binding.requested =
                crate::pi::requested(&info["foreground"]["argv"]).or_else(|| crate::pi::requested(&info["argv"]));
            let shared = {
                let st = s.st.lock().unwrap();
                st.shared_pi && st.foreground == pid && same_dir(&st.cwd, &cwd)
            };
            if binding.requested.is_none() && (shared || self.shared_pi_folder(&s.terminal, &cwd)) {
                screen = self.rpc("terminal.read", json!({"terminal":s.terminal,"lines":120})).unwrap_or_default();
                binding.screen = Some(screen["text"].as_str().unwrap_or(""));
                let st = s.st.lock().unwrap();
                if st.agent == agent && st.foreground == pid {
                    previous = st.path.clone();
                    binding.previous = previous.as_deref();
                }
            }
        }
        let path = match (agent, &r, &home) {
            (Some(a), Some(r), Some(h)) => a.locate(r, s.look(), h, binding),
            _ => None,
        };
        let side = match (agent, &r, &home) {
            (Some(a), Some(r), Some(h)) => a.side_files(r, s.look(), h),
            _ => Vec::new(),
        };
        {
            let mut st = s.st.lock().unwrap();
            if home.is_some() {
                st.home = home.clone();
            }
            if !cwd.is_empty() {
                st.cwd = cwd;
            }
            // Don't roll back a newer status event while locating a transcript.
            if info["status"].is_object() && st.status_version == status_version {
                st.apply_status(info["status"].clone());
            }
            if agent.is_none() && st.agent.is_some() && !info.is_null() && info["exit_code"].is_null() {
                // The agent runs a command in the foreground for a moment: keep what was bound.
                return;
            }
        }
        self.set_side(s, side);
        let context_limit = if agent == Some(Agent::Claude) && s.core.is_none() {
            crate::context::claude_limit(&self.home)
        } else {
            None
        };
        let mut st = s.st.lock().unwrap();
        st.shared_pi = binding.screen.is_some();
        st.foreground = agent.and(pid);
        if st.agent == agent && st.path == path {
            drop(st);
            self.kick(s);
            return;
        }
        let old = st.watching.take();
        st.agent = agent;
        st.offset = 0;
        st.partial.clear();
        st.log = Log::default();
        st.context_limit = context_limit;
        st.spinning = false;
        st.prompt = Value::Null;
        st.panel = Value::Null;
        st.screen = Value::Null;
        st.glance = true;
        st.signal = path.as_deref().and_then(modified_at);
        st.path = path.clone();
        drop(st);
        if let Some(d) = old {
            self.unwatch_dir(&d);
        }
        if s.core.is_some() {
            self.poll_start(s);
        } else if let Some(p) = &path
            && let Some(d) = self.watch_dir(p)
        {
            self.keep_watch(s, p, d);
        }
        self.pump(s, true);
        let mut st = s.st.lock().unwrap();
        let snap = snapshot(&s.terminal, &st);
        broadcast(&mut st.subs, &json!({"ev": "snapshot", "state": snap}));
        drop(st);
        // pump starts the screen reader only when the transcript had something; the glance above needs it too.
        self.kick(s);
    }

    /// Keeps a watch taken on path's folder, or lets it go: the session closed, moved to
    /// another transcript, or got one from another thread first.
    fn keep_watch(&self, s: &Session, path: &Path, dir: PathBuf) {
        let mut st = s.st.lock().unwrap();
        if st.closed || st.watching.is_some() || st.path.as_deref() != Some(path) {
            drop(st);
            self.unwatch_dir(&dir);
        } else {
            st.watching = Some(dir);
        }
    }

    /// Watches the files beside the transcript the agent wants watched; a file that
    /// isn't there yet is tried again on the next bind.
    fn set_side(&self, s: &Arc<Session>, want: Vec<PathBuf>) {
        if s.core.is_some() {
            // Not watched there: the poll looks whether one was written (side_moved).
            if s.st.lock().unwrap().side_seen.iter().map(|(p, _)| p).eq(want.iter()) {
                return;
            }
            let seen: Vec<_> = want.into_iter().map(|p| (s.look().modified(&p), p)).map(|(m, p)| (p, m)).collect();
            s.st.lock().unwrap().side_seen = seen;
            return;
        }
        let old = {
            let mut st = s.st.lock().unwrap();
            if st.side.iter().map(|w| &w.path).eq(want.iter()) {
                return;
            }
            std::mem::take(&mut st.side)
        };
        for w in old {
            self.unwatch_dir(&w.key);
        }
        let mut side = Vec::new();
        for path in want {
            if let Some((key, file)) = self.watch_file(&path) {
                side.push(SideWatch { path, key, file });
            }
        }
        let mut st = s.st.lock().unwrap();
        if st.closed {
            drop(st);
            for w in side {
                self.unwatch_dir(&w.key);
            }
        } else {
            st.side = side;
        }
    }

    /// Reads what the transcript gained; sends the entries that changed.
    fn pump(&self, s: &Arc<Session>, quiet: bool) {
        let _one = s.pumping.lock().unwrap();
        // A read on another machine carries at most a few MiB: read on until it has it all.
        for _ in 0..64 {
            if !self.pump_once(s, quiet) {
                break;
            }
        }
    }

    /// One read, outside the state's lock; whether there is more to read.
    fn pump_once(&self, s: &Arc<Session>, quiet: bool) -> bool {
        let (path, agent, offset) = {
            let st = s.st.lock().unwrap();
            let (Some(path), Some(agent)) = (st.path.clone(), st.agent) else { return false };
            (path, agent, st.offset)
        };
        // A long transcript is read from its last MAX_READ bytes, from the first whole line;
        // after that, all it gained, however much: nothing else would read the rest.
        let Some(chunk) = s.look().read_from(&path, offset, MAX_READ) else { return false };
        let mut st = s.st.lock().unwrap();
        if st.path.as_ref() != Some(&path) || st.agent != Some(agent) || st.offset != offset {
            // Bound to another one, or read by another thread, meanwhile.
            return false;
        }
        let mut reset = false;
        if chunk.len < offset {
            st.offset = 0;
            st.partial.clear();
            st.log = Log::default();
            reset = true;
        }
        if chunk.bytes.is_empty() {
            return false;
        }
        let more = chunk.start + (chunk.bytes.len() as u64) < chunk.len;
        // A tail starts mid-line (nothing is held at offset 0).
        let tail = st.offset == 0 && chunk.start > 0;
        st.offset = chunk.start + chunk.bytes.len() as u64;
        // Read on from the unfinished line left last time; a first read (up to 16 MiB) isn't copied.
        let data = if st.partial.is_empty() {
            chunk.bytes
        } else {
            let mut d = std::mem::take(&mut st.partial);
            d.extend_from_slice(&chunk.bytes);
            d
        };
        let from = if tail { memchr::memchr(b'\n', &data).map_or(data.len(), |i| i + 1) } else { 0 };
        let before = (st.log.turn_open, st.log.model.clone(), st.log.effort.clone(), st.log.usage.clone());
        // agy: <conversation>/.system_generated/logs/transcript_full.jsonl.
        // A remote URI must never name a file on this computer.
        if agent == Agent::Agy && s.core.is_none() {
            st.log.uploads = path.ancestors().nth(3).map(|dir| dir.join(".user_uploaded"));
        }
        let home = st.home.as_deref().unwrap_or(&self.home).to_string_lossy().into_owned();
        if s.core.is_none() && !st.cwd.is_empty() && st.cwd != home {
            st.log.workspace = Some(PathBuf::from(&st.cwd));
        }
        let mut changed = Vec::new();
        let mut start = from;
        for end in memchr::memchr_iter(b'\n', &data[from..]).map(|i| from + i) {
            if let Ok(line) = std::str::from_utf8(&data[start..end]) {
                agent.feed(&mut st.log, line, &home, &mut changed);
            }
            start = end + 1;
        }
        st.partial = data[start..].to_vec();
        let moved = before != (st.log.turn_open, st.log.model.clone(), st.log.effort.clone(), st.log.usage.clone());
        if before.3 != st.log.usage
            && let Some(screen) = st.screen.as_object_mut()
        {
            screen.remove("remaining");
            screen.remove("statusLeft");
        }
        if changed.is_empty() && !reset && !moved {
            return more;
        }
        st.signal = Some(Instant::now());
        if !quiet {
            let msg = if reset {
                json!({"ev": "snapshot", "state": snapshot(&s.terminal, &st)})
            } else {
                changed.sort_unstable();
                changed.dedup();
                entries_msg(&st, &changed)
            };
            broadcast(&mut st.subs, &msg);
        }
        drop(st);
        self.kick(s);
        more
    }

    /// Starts the screen reader if the agent works (or waits on a menu) and a chat view is on screen.
    fn kick(&self, s: &Arc<Session>) {
        {
            let mut st = s.st.lock().unwrap();
            if st.ticking || !st.reading() || !st.looking() {
                return;
            }
            st.ticking = true;
        }
        let (Some(hub), s) = (self.me.upgrade(), s.clone()) else { return };
        std::thread::spawn(move || hub.tick(&s));
    }

    fn tick(&self, s: &Arc<Session>) {
        loop {
            let wait = {
                let mut st = s.st.lock().unwrap();
                let (w, b) = st.activity();
                if !st.reading() || !st.looking() {
                    st.ticking = false;
                    // A fast turn may never show a spinner. When the fallback
                    // activity window expires there may be no more file events.
                    let estimated = !st.status["state"].is_string() && (st.expect.is_some() || st.log.turn_open);
                    if st.spinning || estimated {
                        st.spinning = false;
                        broadcast(&mut st.subs, &json!({"ev": "live", "working": w, "blocked": b}));
                    }
                    return;
                }
                if st.glance {
                    // Taken now, not after the read: a view that opens during the read gets a
                    // read of its own, and a read that fails isn't tried again at once.
                    st.glance = false;
                    Duration::ZERO
                } else if w || st.looking_closely() {
                    if s.core.is_some() { TICK_ELSEWHERE } else { TICK }
                } else {
                    TICK_WAITING
                }
            };
            std::thread::sleep(wait);
            if s.core.is_none() {
                // Another machine's transcript is read by poll.
                self.retry_watch(s);
                self.pump(s, false);
            }
            // The screen only, no history: everything read here is at its bottom. History of a
            // full-screen app (Claude Code) is read by scrolling it: seconds a read, and a
            // scroll moves the selection of a panel it shows (/config).
            let Ok(r) = self.rpc("terminal.read", json!({"terminal": s.terminal, "lines": 0})) else { continue };
            let text = r["text"].as_str().unwrap_or("");
            let spinning = screen::working(text);
            let (prompt, panel) = screen::live(text);
            let usage = screen::footer(text);
            let mut st = s.st.lock().unwrap();
            if spinning {
                st.signal = Some(Instant::now());
            }
            // The footer goes when a panel covers it: keep what it said last.
            let usage = screen::keep_context(usage, &st.screen);
            if spinning != st.spinning || prompt != st.prompt || panel != st.panel || usage != st.screen {
                st.spinning = spinning;
                st.prompt = prompt;
                st.panel = panel;
                st.screen = usage;
                let (w, b) = st.activity();
                let msg = json!({"ev": "live", "prompt": st.prompt, "panel": st.panel, "screen": st.screen,
                                 "working": w, "blocked": b});
                broadcast(&mut st.subs, &msg);
            }
        }
    }

    /// Another machine's transcript has no file watcher here: poll reads it.
    fn poll_start(&self, s: &Arc<Session>) {
        {
            let mut st = s.st.lock().unwrap();
            if st.polling || st.closed {
                return;
            }
            st.polling = true;
        }
        let (Some(hub), s) = (self.me.upgrade(), s.clone()) else { return };
        std::thread::spawn(move || hub.poll(&s));
    }

    /// Reads the transcript while a view shows it, more often while the agent works; binds
    /// again when a side file was written (/clear, /resume) and, now and then, while the
    /// agent has no transcript yet. Ends with the session.
    fn poll(&self, s: &Arc<Session>) {
        let mut n: u32 = 0;
        loop {
            let wait = {
                let mut st = s.st.lock().unwrap();
                if st.closed {
                    st.polling = false;
                    return;
                }
                if st.reading() { POLL_BUSY } else { POLL_IDLE }
            };
            std::thread::sleep(wait);
            let (looking, unbound) = {
                let st = s.st.lock().unwrap();
                (st.looking() && !st.closed, st.agent.is_some() && st.path.is_none())
            };
            if !looking {
                continue;
            }
            n = n.wrapping_add(1);
            self.pump(s, false);
            if self.side_moved(s) || unbound && n.is_multiple_of(4) {
                self.rebind_later(&s.terminal, 0);
            }
        }
    }

    /// Whether a side file on another machine was written since it was last looked at.
    fn side_moved(&self, s: &Session) -> bool {
        let seen = s.st.lock().unwrap().side_seen.clone();
        if seen.is_empty() {
            return false;
        }
        let now: Vec<_> = seen.iter().map(|(p, _)| (p.clone(), s.look().modified(p))).collect();
        if now == seen {
            return false;
        }
        let mut st = s.st.lock().unwrap();
        if st.side_seen.iter().map(|(p, _)| p).eq(now.iter().map(|(p, _)| p)) {
            st.side_seen = now;
        }
        true
    }

    fn retry_watch(&self, s: &Arc<Session>) {
        let path = {
            let st = s.st.lock().unwrap();
            if st.watching.is_some() {
                return;
            }
            st.path.clone()
        };
        if let Some(p) = path
            && let Some(d) = self.watch_dir(&p)
        {
            self.keep_watch(s, &p, d);
        }
    }

    /// Watches the transcript's folder, by its real path: that is what the OS reports.
    fn watch_dir(&self, file: &Path) -> Option<PathBuf> {
        self.watch_key(&real(file.parent()?)?)
    }

    /// Watches one file: (the key it is watched under, its real path). FSEvents
    /// follows a path across rename-over and reports nothing else; inotify would
    /// lose a replaced file, so elsewhere its folder is watched. A file not made yet
    /// (a Claude starting writes its sessions file) is watched by its folder, to see it made.
    fn watch_file(&self, file: &Path) -> Option<(PathBuf, PathBuf)> {
        match real(file) {
            Some(f) => {
                let key = if cfg!(target_os = "macos") { f.clone() } else { f.parent()?.to_path_buf() };
                Some((self.watch_key(&key)?, f))
            }
            None => {
                let dir = real(file.parent()?)?;
                let f = dir.join(file.file_name()?);
                Some((self.watch_key(&dir)?, f))
            }
        }
    }

    fn watch_key(&self, key: &Path) -> Option<PathBuf> {
        let mut watched = self.watched.lock().unwrap();
        if let Some(n) = watched.get_mut(key) {
            *n += 1;
            return Some(key.to_path_buf());
        }
        let mut w = self.watcher.lock().unwrap();
        w.as_mut()?.watch(key, RecursiveMode::NonRecursive).ok()?;
        watched.insert(key.to_path_buf(), 1);
        Some(key.to_path_buf())
    }

    fn unwatch_dir(&self, dir: &Path) {
        let mut watched = self.watched.lock().unwrap();
        let Some(n) = watched.get_mut(dir) else { return };
        *n -= 1;
        if *n == 0 {
            watched.remove(dir);
            if let Some(w) = self.watcher.lock().unwrap().as_mut() {
                let _ = w.unwatch(dir);
            }
        }
    }

    fn on_files(&self, paths: &[PathBuf]) {
        let sessions: Vec<Arc<Session>> = self.sessions.lock().unwrap().values().cloned().collect();
        for s in sessions {
            let (transcript, binding) = {
                let st = s.st.lock().unwrap();
                hits(st.watching.as_deref(), st.side.iter().map(|w| w.file.as_path()), paths)
            };
            if binding {
                // /clear or /resume: a new conversation.
                self.rebind_later(&s.terminal, 0);
            }
            if transcript {
                self.pump(&s, false);
            }
        }
    }

    fn on_snapshot(&self, terms: &[Value]) {
        let all: HashMap<String, Value> =
            terms.iter().filter_map(|t| Some((t["address"].as_str()?.to_string(), t["status"].clone()))).collect();
        *self.statuses.lock().unwrap() = all.clone();
        for (t, status) in all {
            self.set_status(&t, status);
        }
    }

    fn on_event(&self, terminal: &str, ty: &str, data: &Value) {
        match ty {
            "status" => {
                let status = if data.get("status").is_some() { data["status"].clone() } else { data.clone() };
                self.statuses.lock().unwrap().insert(terminal.to_string(), status.clone());
                self.set_status(terminal, status);
            }
            "finished" | "removed" | "lost" | "restarted" => {
                self.statuses.lock().unwrap().remove(terminal);
                self.set_status(terminal, Value::Null);
                self.rebind_later(terminal, 0);
            }
            "turn" | "title" => self.rebind_later(terminal, 0),
            _ => {}
        }
    }

    fn set_status(&self, terminal: &str, status: Value) {
        let Some(s) = self.existing(terminal) else { return };
        let started = s.st.lock().unwrap().apply_status(status);
        if started {
            // A new turn may be in a new conversation (/clear, /resume).
            self.rebind_later(terminal, 0);
        }
        self.kick(&s);
    }

    /// A message went to the agent from the chat view: read the screen and the
    /// transcript until the turn shows, even before the program says it works.
    pub fn expect_turn(&self, terminal: &str) {
        let Some(s) = self.existing(terminal) else { return };
        s.st.lock().unwrap().expect = Some(Instant::now());
        self.kick(&s);
    }

    /// Keys or a message went to the agent from the chat view: read its screen often for a
    /// while, whatever it is doing, so what they open or change shows at once.
    pub fn look(&self, terminal: &str, how_long: Duration) {
        self.set_look(terminal, how_long, false);
    }

    /// As look(), and a longer look is cut short: a message that has gone in no longer needs
    /// LOOK_WHILE_SENDING, which was for while it waited.
    pub fn look_only(&self, terminal: &str, how_long: Duration) {
        self.set_look(terminal, how_long, true);
    }

    fn set_look(&self, terminal: &str, how_long: Duration, shorten: bool) {
        let Some(s) = self.existing(terminal) else { return };
        {
            let mut st = s.st.lock().unwrap();
            let until = Instant::now() + how_long;
            if shorten || st.look.is_none_or(|t| t < until) {
                st.look = Some(until);
            }
        }
        self.kick(&s);
    }

    pub fn rebind_later(&self, terminal: &str, ms: u64) {
        let (Some(hub), Some(s)) = (self.me.upgrade(), self.existing(terminal)) else { return };
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            hub.bind(&s);
        });
    }

    pub fn page(&self, client: &Client, before: usize, count: usize) -> Value {
        let Some(s) = self.client_session(client) else { return json!([]) };
        let st = s.st.lock().unwrap();
        let end = before.min(st.log.entries.len());
        let start = end.saturating_sub(count.min(500));
        Value::Array((start..end).map(|i| st.log.entries[i].json(i)).collect())
    }

    pub fn terminal_of(&self, client: &Client) -> Option<String> {
        client.terminal.lock().unwrap().clone()
    }

    /// A transcript may stay bound while the agent runs a child. A shell or
    /// a replacement process at the same address must not receive its input.
    pub fn verify_input(&self, terminal: &str) -> Result<(), String> {
        let info = self.rpc("terminal.get", json!({"terminal":terminal}))?;
        if let Some(s) = self.existing(terminal)
            && same_agent(&s.st.lock().unwrap(), &info)
        {
            Ok(())
        } else {
            Err("The foreground program changed. Check this terminal before sending.".into())
        }
    }

    /// Where the client's agent is: its session, its folder and the home folder on its machine.
    fn place(&self, client: &Client) -> (Option<Arc<Session>>, PathBuf, PathBuf) {
        let s = self.client_session(client);
        let (home, cwd) = s.as_ref().map_or((None, String::new()), |s| {
            let st = s.st.lock().unwrap();
            (st.home.clone(), st.cwd.clone())
        });
        let home = home.unwrap_or_else(|| self.home.clone());
        let cwd = if cwd.is_empty() { home.clone() } else { PathBuf::from(cwd) };
        (s, cwd, home)
    }

    pub fn files(&self, client: &Client, q: &str) -> Value {
        let (s, cwd, _) = self.place(client);
        let core = s.and_then(|s| s.core.clone());
        let key = match &core {
            Some(c) => format!("{}\u{0}{}", c.name(), cwd.display()),
            None => cwd.display().to_string(),
        };
        let cached = self.indexes.lock().unwrap().get(&key).cloned();
        let idx = match cached {
            Some(i) => {
                if i.built.elapsed() > STALE_INDEX {
                    self.reindex_later(&key, &cwd, core);
                }
                i
            }
            None => {
                let look: &dyn Look = match &core {
                    Some(c) => &**c,
                    None => &LOCAL,
                };
                let i = Arc::new(files::Index { paths: look.index(&cwd), built: Instant::now() });
                self.indexes.lock().unwrap().insert(key, i.clone());
                i
            }
        };
        json!(files::search(&idx.paths, q, 20))
    }

    fn reindex_later(&self, key: &str, cwd: &Path, core: Option<Arc<Core>>) {
        let (Some(hub), key, cwd) = (self.me.upgrade(), key.to_string(), cwd.to_path_buf()) else { return };
        // Mark it fresh first so only one rebuild runs.
        if let Some(i) = self.indexes.lock().unwrap().get_mut(&key) {
            *i = Arc::new(files::Index { paths: i.paths.clone(), built: Instant::now() });
        }
        std::thread::spawn(move || {
            let look: &dyn Look = match &core {
                Some(c) => &**c,
                None => &LOCAL,
            };
            let i = Arc::new(files::Index { paths: look.index(&cwd), built: Instant::now() });
            hub.indexes.lock().unwrap().insert(key, i);
        });
    }

    pub fn commands(&self, client: &Client) -> Value {
        let (s, cwd, home) = self.place(client);
        let Some(s) = s else { return Value::Array(files::commands(None, &cwd, &home, &LOCAL)) };
        let agent = s.st.lock().unwrap().agent;
        Value::Array(files::commands(agent, &cwd, &home, s.look()))
    }

    pub fn codex_skills(&self, client: &Client) -> Vec<Value> {
        let (Some(s), cwd, home) = self.place(client) else { return Vec::new() };
        {
            let st = s.st.lock().unwrap();
            if st.agent != Some(Agent::Codex) || st.closed {
                return Vec::new();
            }
            if let Some(items) = &st.log.codex_skills {
                return items.clone();
            }
        }
        files::codex_skills(&cwd, &home, s.look(), s.core.is_none())
    }
}

/// What a terminal runs, from terminal.get: the agent, the process to start from (and whether
/// it is the agent's own), and the folder. On Windows the core can't tell the foreground: it
/// says nothing, or names the terminal's own program (the shell). There the agent the view
/// names (`hint`) stands in, and it runs below that process.
fn runs(info: &Value, hint: Option<Agent>, windows: bool) -> (Option<Agent>, Option<(i64, bool)>, String) {
    let told = info["foreground"].is_object();
    let fg = if told { &info["foreground"] } else { info };
    let argv: Vec<&str> =
        fg["argv"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let running = !info.is_null() && info["exit_code"].is_null();
    let named = Agent::of(&argv, fg["name"].as_str().unwrap_or(""));
    let agent = named.or(hint.filter(|_| running && (!told || windows)));
    let cwd = fg["cwd"].as_str().or(info["cwd"].as_str()).unwrap_or("").to_string();
    (agent, fg["pid"].as_i64().map(|pid| (pid, told && named.is_some())), cwd)
}

fn same_agent(st: &State, info: &Value) -> bool {
    let (agent, foreground, _) = runs(info, st.hint, cfg!(windows));
    !st.closed && info["exit_code"].is_null() && agent.is_some() && agent == st.agent && foreground == st.foreground
}

fn snapshot(terminal: &str, st: &State) -> Value {
    let n = st.log.entries.len();
    let from = n.saturating_sub(FIRST_PAGE);
    let entries: Vec<Value> = (from..n).map(|i| st.log.entries[i].json(i)).collect();
    let (w, b) = st.activity();
    json!({
        "terminal": terminal, "agent": st.agent.map(Agent::key), "session": st.session(),
        "total": n, "entries": entries, "working": w, "blocked": b,
        "prompt": st.prompt, "panel": st.panel, "screen": st.screen, "model": st.log.model, "effort": st.log.effort,
        "usage": st.usage(),
    })
}

/// The entries that changed (possibly none, when only the turn, model or usage moved).
fn entries_msg(st: &State, changed: &[usize]) -> Value {
    let entries: Vec<Value> = changed.iter().map(|&i| st.log.entries[i].json(i)).collect();
    let (w, b) = st.activity();
    json!({"ev": "entries", "total": st.log.entries.len(), "entries": entries, "working": w, "blocked": b,
           "model": st.log.model, "effort": st.log.effort, "usage": st.usage(), "screen":st.screen,
           "agent": st.agent.map(Agent::key)})
}

fn modified_at(p: &Path) -> Option<Instant> {
    let age = std::fs::metadata(p).ok()?.modified().ok()?;
    let age = SystemTime::now().duration_since(age).unwrap_or_default();
    Instant::now().checked_sub(age)
}

#[cfg(test)]
mod bench;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_or_replaced_agents_do_not_receive_input() {
        let st = State { agent: Some(Agent::Codex), foreground: Some((42, true)), ..State::default() };
        let view = |name: &str, pid| json!({"foreground":{"name":name,"pid":pid,"argv":[name]}});
        assert!(same_agent(&st, &view("codex", 42)));
        assert!(!same_agent(&st, &view("codex", 43)));
        assert!(!same_agent(&st, &view("zsh", 42)));
        assert!(!same_agent(&st, &view("claude", 42)));
        let mut ended = view("codex", 42);
        ended["exit_code"] = json!(0);
        assert!(!same_agent(&st, &ended));
    }

    #[test]
    fn without_a_status_a_turn_works_only_while_something_shows_it() {
        let mut st = State::default();
        st.log.turn_open = true;
        assert_eq!(st.activity(), (false, false));
        st.signal = Some(Instant::now());
        assert_eq!(st.activity(), (true, false));
        st.signal = None;
        st.expect = Some(Instant::now());
        assert_eq!(st.activity(), (true, false), "a message was just sent");
        st.prompt = json!({"q": "Allow?", "options": ["Yes", "No"], "sel": 0});
        assert_eq!(st.activity(), (false, true));
        st.status = json!({"state": "idle"});
        assert_eq!(st.activity(), (false, false));
    }

    /// Bug: every message sent from the chat had its screen read at TICK for 15 s, as long as
    /// LOOK_WHILE_SENDING, however soon terminal.send answered.
    #[test]
    fn a_send_that_answered_cuts_its_close_look_short() {
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), std::env::temp_dir().join("yzc-look"));
        let s = hub.session("t1");
        let until = || s.st.lock().unwrap().look.unwrap();
        hub.look("t1", LOOK_WHILE_SENDING);
        hub.look("t1", LOOK_AFTER_KEYS);
        assert!(until() > Instant::now() + LOOK_AFTER_KEYS, "keys don't cut a send's look short");
        hub.look_only("t1", LOOK_AFTER_KEYS);
        assert!(until() <= Instant::now() + LOOK_AFTER_KEYS);
    }

    #[test]
    fn the_snapshot_and_entries_carry_the_agent_its_model_and_usage() {
        let mut st = State { agent: Some(Agent::Claude), ..Default::default() };
        st.path = Some(PathBuf::from("/h/.claude/projects/x/9f9786ab-91db-4339-a646-b0b8dada8d60.jsonl"));
        st.log.usage = crate::chat::Usage { ctx: Some(35_946), win: Some(200_000) };
        st.log.model = Some("claude-opus-5-5".into());
        let snap = snapshot("t1", &st);
        assert_eq!(snap["model"], "claude-opus-5-5");
        assert_eq!(snap["agent"], "claude");
        assert_eq!(snap["session"], "9f9786ab-91db-4339-a646-b0b8dada8d60");
        let usage = json!({"ctx": 35_946, "win": 200_000});
        assert_eq!(snap["usage"], usage);
        let ev = entries_msg(&st, &[]);
        assert_eq!((ev["ev"].as_str(), ev["agent"].as_str()), (Some("entries"), Some("claude")));
        assert_eq!(ev["usage"], usage);
        assert_eq!(ev["model"], "claude-opus-5-5");
        assert_eq!(ev["entries"], json!([]));
    }

    #[test]
    fn a_line_written_in_pieces_is_read_once_it_ends() {
        let dir = std::env::temp_dir().join(format!("yzc-pieces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("transcript_full.jsonl");
        let user = |t: &str| {
            json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{t}</USER_REQUEST>")})
                .to_string()
                + "\n"
        };
        let first = user("first");
        let second = user("second");
        let mut text = first.as_bytes().to_vec();
        // A line that isn't UTF-8 is passed over; the lines around it are still read.
        text.extend_from_slice(b"\xff\xfe\n");
        text.extend_from_slice(&second.as_bytes()[..10]);
        std::fs::write(&path, &text).unwrap();
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Agy);
            st.path = Some(path.clone());
        }
        hub.pump(&s, true);
        let texts = |s: &Session| s.st.lock().unwrap().log.entries.iter().map(|e| e.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&s), ["first"], "half a line waits");
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(&second.as_bytes()[10..]).unwrap();
        hub.pump(&s, true);
        assert_eq!(texts(&s), ["first", "second"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_transcript_is_read_from_its_last_whole_lines() {
        let dir = std::env::temp_dir().join(format!("yzc-tail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("transcript_full.jsonl");
        let filler = json!({"type": "CONVERSATION_HISTORY", "content": "x".repeat(1 << 20)}).to_string() + "\n";
        let mut text = filler.repeat((MAX_READ as usize >> 20) + 2);
        let user = |t: &str| {
            json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{t}</USER_REQUEST>")})
                .to_string()
                + "\n"
        };
        text.push_str(&user("late"));
        std::fs::write(&path, &text).unwrap();
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Agy);
            st.path = Some(path.clone());
        }
        hub.pump(&s, true);
        {
            let st = s.st.lock().unwrap();
            assert_eq!(st.offset, text.len() as u64);
            assert_eq!(st.log.entries.len(), 1);
            assert_eq!(st.log.entries[0].text, "late");
            assert!(st.partial.is_empty());
        }
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(user("next").as_bytes()).unwrap();
        hub.pump(&s, true);
        assert_eq!(s.st.lock().unwrap().log.entries.len(), 2, "then only what was appended");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yzc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A view on a loopback socket, and the socket's other end (kept open so sends succeed).
    fn view() -> (Arc<Client>, TcpStream) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let out = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        (Client::new(out), l.accept().unwrap().0)
    }

    #[cfg(unix)]
    /// A stand-in for hc in dir that counts the times it was started. With answers it
    /// replies to each request by method (null for others); without, it exits at once.
    fn fake_hc(dir: &Path, answers: &[(&str, Value)]) -> PathBuf {
        let path = dir.join("hc");
        let mut script = String::from("#!/bin/sh\necho >> \"$0.starts\"\n");
        if !answers.is_empty() {
            script.push_str("while IFS= read -r line; do\n  id=$(printf '%s' \"$line\" | sed 's/.*\"id\":\\([0-9]*\\).*/\\1/')\n  case $line in\n");
            for (method, result) in answers {
                script.push_str(&format!("    *'\"{method}\"'*) printf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":'\"$id\"',\"result\":{result}}}';;\n"));
            }
            script.push_str(
                "    *) printf '{\"jsonrpc\":\"2.0\",\"id\":%s,\"result\":null}\\n' \"$id\";;\n  esac\ndone\n",
            );
        }
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    fn starts(hc: &Path) -> usize {
        std::fs::read_to_string(hc.with_extension("starts")).map_or(0, |s| s.lines().count())
    }

    #[test]
    fn an_append_longer_than_one_read_is_read_to_its_end() {
        let dir = temp("long-append");
        let path = dir.join("transcript_full.jsonl");
        let user = |t: &str| {
            json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{t}</USER_REQUEST>")})
                .to_string()
                + "\n"
        };
        std::fs::write(&path, user("first")).unwrap();
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Agy);
            st.path = Some(path.clone());
        }
        hub.pump(&s, true);
        let filler =
            json!({"type": "CONVERSATION_HISTORY", "content": "x".repeat(MAX_READ as usize)}).to_string() + "\n";
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all((filler + &user("last")).as_bytes()).unwrap();
        // One write, one event: the one pump that follows reads all of it.
        hub.pump(&s, true);
        let st = s.st.lock().unwrap();
        let texts: Vec<&str> = st.log.entries.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["first", "last"]);
        drop(st);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_screen_read_that_fails_is_not_tried_again_at_once() {
        let dir = temp("read-fails");
        let hc = fake_hc(&dir, &[]);
        let hub = Hub::new(hc.clone(), dir.clone());
        let (client, _peer) = view();
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.subs.push(client);
            st.glance = true;
        }
        hub.kick(&s);
        let stopped = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            !s.st.lock().unwrap().ticking
        });
        // One look (hc connect, tried twice), and with nothing working, no more.
        assert!(stopped, "the screen reader is still going after {} tries", starts(&hc));
        assert_eq!(starts(&hc), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_menu_shows_after_the_terminal_moves_to_a_new_conversation() {
        let dir = temp("rebind");
        let menu = "Allow command?\n\n❯ 1. Allow once\n  2. Deny\n  Enter to confirm · Esc to cancel";
        let fg = json!({"foreground": {"argv": ["claude"], "name": "2.1.339", "pid": 4242, "cwd": "/tmp"}});
        let hc = fake_hc(&dir, &[("terminal.get", fg), ("terminal.read", json!({"text": menu}))]);
        let hub = Hub::new(hc, dir.clone());
        let (client, _peer) = view();
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Claude);
            st.path = Some(dir.join("before-clear.jsonl"));
            st.subs.push(client);
        }
        // /clear: the new conversation has no transcript yet.
        hub.bind(&s);
        let shown = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            !s.st.lock().unwrap().prompt.is_null()
        });
        assert!(shown, "the menu on the screen never reached the view");
        assert_eq!(s.st.lock().unwrap().prompt["options"], json!(["Allow once", "Deny"]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_watched_for_a_view_that_left_is_let_go() {
        let dir = temp("leak");
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        *hub.watcher.lock().unwrap() = notify::recommended_watcher(|_: notify::Result<notify::Event>| {}).ok();
        let (client, _peer) = view();
        hub.watch(&client, "t1", None, &Value::Null);
        let s = hub.existing("t1").unwrap();
        s.st.lock().unwrap().path = Some(dir.join("t.jsonl"));
        // The view leaves while the screen reader sleeps; awake, it looks for the folder again.
        hub.unwatch(&client);
        hub.retry_watch(&s);
        assert!(hub.watched.lock().unwrap().is_empty(), "a folder stays watched for nobody");
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// Bug: on Windows the watcher's paths and the watched ones differ in case and in
    /// `\\?\`, so a transcript's change was never seen.
    #[test]
    fn changed_paths_match_as_the_os_compares_them() {
        let side = [PathBuf::from(r"C:\Users\me\.claude\sessions\4242.json")];
        let files = || side.iter().map(PathBuf::as_path);
        let dir = PathBuf::from(r"C:\Users\me\proj");
        let event = |p: &str| vec![PathBuf::from(p)];
        assert_eq!(hits(Some(&dir), files(), &event(r"\\?\C:\users\ME\proj\t.jsonl")), (true, false));
        assert_eq!(hits(Some(Path::new(r"\\?\C:\Users\me\proj")), files(), &event(r"C:\users\me\proj\t.jsonl")), (true, false));
        assert_eq!(hits(Some(&dir), files(), &event("C:/Users/me/proj/t.jsonl")), (true, false));
        assert_eq!(hits(Some(&dir), files(), &event(r"C:\Users\me\project\t.jsonl")), (false, false), "a sibling folder");
        assert_eq!(hits(None, files(), &event(r"\\?\c:\users\me\.claude\sessions\4242.json")), (false, true));
        assert_eq!(hits(None, files(), &event(r"C:\Users\me\.claude\sessions\42.json")), (false, false));
        // Elsewhere a path's case is its own.
        assert_eq!(hits(Some(Path::new("/home/me/proj")), files(), &event("/home/me/Proj/t.jsonl")), (false, false));
        assert_eq!(hits(Some(Path::new("/home/me/proj")), files(), &event("/home/me/proj/t.jsonl")), (true, false));
        assert_eq!(hits(Some(Path::new("/home/me/proj/t.jsonl")), files(), &event("/home/me/proj")), (true, false), "the folder itself");
    }

    /// Bug: a sessions file that wasn't made yet (Claude starting) couldn't be watched, so
    /// nothing bound the chat once it was written.
    #[cfg(unix)]
    #[test]
    fn a_side_file_made_after_it_is_watched_binds_again() {
        let dir = temp("side-later");
        let sessions = dir.join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        let hc = fake_hc(&dir, &[]);
        let hub = Hub::new(hc.clone(), dir.clone());
        hub.start_watcher();
        let s = hub.session("t1");
        let file = sessions.join("4242.json");
        hub.set_side(&s, vec![file.clone()]);
        assert_eq!(s.st.lock().unwrap().side.len(), 1, "watched before it exists");
        // FSEvents can report what happened just before a watch began: let that pass.
        std::thread::sleep(Duration::from_millis(300));
        let before = starts(&hc);
        std::fs::write(&file, r#"{"sessionId":"x"}"#).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while starts(&hc) == before && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(starts(&hc) > before, "its making binds again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    mod props {
        use super::*;
        use crate::chat::Usage;
        use proptest::prelude::*;

        const SAY: [&str; 6] = ["hi", "你好，世界", "emoji 🙂👍", "a\nb", "全形ＡＢＣ", "e\u{301}"];

        /// A line of one of the kinds an agent writes, saying say; or one that isn't JSON or UTF-8.
        fn line(agent: Agent, kind: u8, say: &str, n: u8) -> Vec<u8> {
            let id = format!("c{}", n % 3);
            let v = match (agent, kind % 6) {
                (_, 5) => return if n.is_multiple_of(2) { b"not json".to_vec() } else { vec![0xff, b'{', 0xe4, 0xbd] },
                (Agent::Agy, 0) => {
                    json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{say}</USER_REQUEST>")})
                }
                (Agent::Agy, 1) => {
                    json!({"type": "PLANNER_RESPONSE", "thinking": say, "model": say, "input_tokens": n, "tool_calls": [{"name": "run_command", "args": {"CommandLine": say}}]})
                }
                (Agent::Agy, 2) => json!({"type": "RUN_COMMAND", "source": "MODEL", "status": "DONE", "content": say}),
                (Agent::Agy, 3) => json!({"type": "PLANNER_RESPONSE", "content": say}),
                (Agent::Agy, _) => {
                    json!({"type": "ERROR_MESSAGE", "error": format!("{say}\nRetries remaining: {}", n % 2)})
                }
                (Agent::Claude, 0) => {
                    json!({"type": "user", "message": {"role": "user", "content": say}, "timestamp": "t"})
                }
                (Agent::Claude, 1) => {
                    json!({"type": "assistant", "message": {"model": say, "content": [{"type": "thinking", "thinking": say}], "usage": {"input_tokens": n}}})
                }
                (Agent::Claude, 2) => {
                    json!({"type": "assistant", "message": {"model": "m", "content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": say}}]}})
                }
                (Agent::Claude, 3) => {
                    json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": say}]}})
                }
                (Agent::Claude, _) => {
                    json!({"type": "assistant", "message": {"model": "m", "content": [{"type": "text", "text": say}], "stop_reason": "end_turn"}})
                }
                (Agent::Codex, 0) => {
                    json!({"type": "event_msg", "payload": {"type": "task_started", "model_context_window": n}})
                }
                (Agent::Codex, 1) => {
                    json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": say}]}})
                }
                (Agent::Codex, 2) => {
                    json!({"type": "response_item", "payload": {"type": "function_call", "call_id": id, "name": "shell", "arguments": json!({"cmd": say}).to_string()}})
                }
                (Agent::Codex, 3) => {
                    json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": id, "output": say}})
                }
                (Agent::Codex, _) => {
                    json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": say}]}})
                }
                (Agent::Pi, 0) => json!({"type": "message", "message": {"role": "user", "content": say}}),
                (Agent::Pi, 1) => {
                    json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "thinking", "thinking": say}], "usage": {"input": n}}})
                }
                (Agent::Pi, 2) => {
                    json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "toolCall", "id": id, "name": "bash", "arguments": {"command": say}}], "stopReason": "toolUse"}})
                }
                (Agent::Pi, 3) => {
                    json!({"type": "message", "message": {"role": "toolResult", "toolCallId": id, "content": [{"type": "text", "text": say}]}})
                }
                (Agent::Pi, _) => json!({"type": "model_change", "modelId": say}),
            };
            v.to_string().into_bytes()
        }

        /// What a view gets from a log: every entry, the usage, whether a turn is open.
        fn seen(log: &Log) -> (Vec<Value>, Usage, bool) {
            let entries = log.entries.iter().enumerate().map(|(i, e)| e.json(i)).collect();
            (entries, log.usage.clone(), log.turn_open)
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(1024))]

            /// A transcript written in pieces cut anywhere (inside a line, inside a character),
            /// read after some of the pieces, reads as the whole of it read at once: no line
            /// lost, none read twice.
            #[test]
            fn a_transcript_read_in_pieces_reads_as_a_whole(
                agent in 0usize..4,
                lines in prop::collection::vec((any::<u8>(), 0usize..SAY.len(), any::<u8>()), 1..24),
                cuts in prop::collection::vec((any::<prop::sample::Index>(), any::<bool>()), 0..10),
            ) {
                let agent = [Agent::Agy, Agent::Claude, Agent::Codex, Agent::Pi][agent];
                let data: Vec<u8> = lines.iter().flat_map(|&(k, s, n)| [line(agent, k, SAY[s], n), vec![b'\n']].concat()).collect();
                let mut whole = Log::default();
                let mut ch = Vec::new();
                for l in data.split(|&b| b == b'\n').filter_map(|l| std::str::from_utf8(l).ok()) {
                    agent.feed(&mut whole, l, "/h", &mut ch);
                }

                let dir = temp("pieces");
                let path = dir.join("t.jsonl");
                std::fs::write(&path, "").unwrap();
                let hub = Hub::new(PathBuf::from("/nonexistent/hc"), PathBuf::from("/h"));
                let s = hub.session("t1");
                {
                    let mut st = s.st.lock().unwrap();
                    st.agent = Some(agent);
                    st.path = Some(path.clone());
                }
                let mut at: Vec<(usize, bool)> = cuts.iter().map(|(i, p)| (i.index(data.len() + 1), *p)).collect();
                at.sort_unstable();
                at.push((data.len(), true));
                let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                let mut from = 0;
                for (to, read) in at {
                    f.write_all(&data[from..to]).unwrap();
                    from = to;
                    if read {
                        hub.pump(&s, true);
                    }
                }
                let st = s.st.lock().unwrap();
                prop_assert_eq!(seen(&st.log), seen(&whole));
                prop_assert!(st.partial.is_empty());
                drop(st);
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }
}

/// Property tests: each guards a bug the hub once had. A chat view is a loopback
/// connection whose far end the test reads; herdr-core is a script that answers
/// terminal.get with what the test says the terminal runs.
#[cfg(all(test, unix))]
mod props {
    use super::*;
    use proptest::prelude::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicUsize;

    static CASE: AtomicUsize = AtomicUsize::new(0);

    /// A folder for one case, removed when the case ends.
    pub(super) struct Scratch(pub(super) PathBuf);

    impl Scratch {
        pub(super) fn new(what: &str) -> Scratch {
            let n = CASE.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("yzc-{what}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A chat view: the hub's end of a loopback connection, and ours. It is not on
    /// screen, so nothing starts reading the (absent) terminal.
    pub(super) fn viewer() -> (Arc<Client>, BufReader<TcpStream>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let ours = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let theirs = l.accept().unwrap().0;
        // As the server's own connections are: a mark right after a snapshot isn't held for an ACK.
        theirs.set_nodelay(true).unwrap();
        let client = Client::new(theirs);
        client.visible.store(false, Ordering::Relaxed);
        (client, BufReader::new(ours))
    }

    /// What the view was sent since it last looked.
    pub(super) fn received(s: &Session, from: &mut BufReader<TcpStream>) -> Vec<Value> {
        broadcast(&mut s.st.lock().unwrap().subs, &json!({"ev": "mark"}));
        let mut got = Vec::new();
        loop {
            let mut line = String::new();
            from.read_line(&mut line).unwrap();
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["ev"] == "mark" {
                return got;
            }
            got.push(v);
        }
    }

    /// An "hc" that answers every request with the JSON in answer beside it.
    pub(super) fn fake_hc(dir: &Path) -> PathBuf {
        let script = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$(cat 'ANSWER')"
done
"#;
        let bin = dir.join("hc");
        std::fs::write(&bin, script.replace("ANSWER", &dir.join("answer").to_string_lossy())).unwrap();
        std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        bin
    }

    #[test]
    fn finishing_a_turn_during_a_rebind_notifies_the_original_pane_once() {
        let dir = Scratch::new("rebind-done");
        let hub = Hub::new(fake_hc(&dir.0), dir.0.clone());
        let s = hub.session("t2");
        let (client, mut from) = viewer();
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Codex);
            st.status = json!({"state":"working"});
            st.subs.push(client);
        }
        let info = json!({"status":{"state":"done"}, "cwd":dir.0,
            "foreground":{"name":"codex","argv":["codex"],"pid":4_000_003,"cwd":dir.0}});
        std::fs::write(dir.0.join("answer"), info.to_string()).unwrap();
        hub.bind(&s);
        hub.on_event("t2", "status", &info["status"]);
        assert_eq!(received(&s, &mut from), [json!({"ev":"state","working":false,"blocked":false})]);
    }

    #[test]
    fn a_quick_reply_without_a_status_or_spinner_still_clears_thinking() {
        let dir = Scratch::new("no-spinner");
        let hub = Hub::new(dir.0.join("missing"), dir.0.clone());
        let s = hub.session("t1");
        let (client, mut from) = viewer();
        client.visible.store(true, Ordering::Relaxed);
        {
            let mut st = s.st.lock().unwrap();
            st.subs.push(client);
            st.ticking = true;
            st.expect = Some(Instant::now() - SIGNAL - Duration::from_millis(1));
        }
        hub.tick(&s);
        let events = received(&s, &mut from);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["working"], false);
    }

    /// What a terminal can run in the foreground.
    #[derive(Clone, Copy, Debug)]
    enum Runs {
        /// Claude Code in one of two conversations (/clear, /resume switch them).
        Claude(usize),
        Pi,
        /// A command the agent started, for a moment.
        Command,
        /// The agent quit; the shell is back.
        Exited,
    }

    const CONVERSATIONS: [&str; 2] = ["0f6c1e7a-1111-4111-8111-000000000001", "0f6c1e7a-2222-4222-8222-000000000002"];
    const PI_SESSION: &str = "0f6c1e7a-3333-4333-8333-000000000003";
    const CLAUDE_PID: i64 = 4_000_001;

    fn runs() -> impl Strategy<Value = Runs> {
        prop_oneof![(0..2usize).prop_map(Runs::Claude), Just(Runs::Pi), Just(Runs::Command), Just(Runs::Exited)]
    }

    /// An age, kept clear of SIGNAL so the clock can't tip a case.
    fn age() -> impl Strategy<Value = Option<Duration>> {
        prop::option::of(prop_oneof![0..5_000u64, 7_000..60_000u64].prop_map(Duration::from_millis))
    }

    proptest! {
        // Each case starts a stand-in hc and binds up to eight times.
        #![proptest_config(ProptestConfig::with_cases(24))]

        /// Bugs: after /clear, /resume or another agent, the view kept the old conversation's
        /// status, menu, panel and footer; and binding the same conversation again sent the
        /// whole snapshot again. A new conversation comes with none of the old screen; the
        /// same one sends nothing.
        #[test]
        fn a_new_conversation_starts_clean_and_the_same_one_sends_nothing(steps in prop::collection::vec(runs(), 1..8)) {
            let dir = Scratch::new("bind");
            let home = &dir.0;
            let cwd = home.join("proj");
            std::fs::create_dir_all(&cwd).unwrap();
            let cwd = cwd.to_string_lossy().into_owned();
            for (c, id) in CONVERSATIONS.iter().enumerate() {
                let p = home.join(".claude/projects/p");
                std::fs::create_dir_all(&p).unwrap();
                let line = json!({"type": "user", "timestamp": "2026-12-08T10:00:00Z", "message": {"content": format!("conversation {c}")}});
                std::fs::write(p.join(format!("{id}.jsonl")), line.to_string() + "\n").unwrap();
            }
            let pi = home.join(".pi/agent/sessions").join(crate::pi::folder(&cwd));
            std::fs::create_dir_all(&pi).unwrap();
            std::fs::write(pi.join(format!("2026-01-01T00-00-00-000Z_{PI_SESSION}.jsonl")), json!({"type": "session", "cwd": cwd}).to_string() + "\n").unwrap();
            std::fs::create_dir_all(home.join(".claude/sessions")).unwrap();

            let hub = Hub::new(fake_hc(home), home.clone());
            let s = hub.session("t1");
            let (client, mut from) = viewer();
            s.st.lock().unwrap().subs.push(client);
            let mut bound: Option<(&str, &str)> = None;
            for r in steps {
                {
                    // What the screen showed for whatever ran before.
                    let mut st = s.st.lock().unwrap();
                    st.spinning = true;
                    st.prompt = json!({"q": "Allow?", "options": ["Yes", "No"], "sel": 0});
                    st.panel = json!({"lines": ["Usage"], "hint": "esc close"});
                    st.screen = json!({"ctxPct": 12.0});
                }
                let fg = |argv: &[&str], name: &str, pid: i64| json!({"argv": argv, "name": name, "cwd": cwd, "pid": pid});
                let answer = match r {
                    Runs::Claude(c) => {
                        std::fs::write(crate::claude::session_file(CLAUDE_PID, home), json!({"sessionId": CONVERSATIONS[c]}).to_string()).unwrap();
                        json!({"cwd": cwd, "foreground": fg(&["claude"], "2.1.0", CLAUDE_PID)})
                    }
                    Runs::Pi => json!({"cwd": cwd, "foreground": fg(&["pi"], "node", std::process::id() as i64)}),
                    Runs::Command => json!({"cwd": cwd, "foreground": fg(&["git", "status"], "git", 4_000_002)}),
                    Runs::Exited => json!({"cwd": cwd, "foreground": fg(&["-zsh"], "zsh", 4_000_003), "exit_code": 0}),
                };
                std::fs::write(home.join("answer"), answer.to_string()).unwrap();
                hub.bind(&s);
                let want = match r {
                    Runs::Claude(c) => Some(("claude", CONVERSATIONS[c])),
                    Runs::Pi => Some(("pi", PI_SESSION)),
                    Runs::Command => bound,
                    Runs::Exited => None,
                };
                let got = received(&s, &mut from);
                if want == bound {
                    prop_assert!(got.is_empty(), "{:?} on {:?} sent {:?}", r, bound, got);
                } else {
                    prop_assert_eq!(got.len(), 1, "{:?} on {:?} sent {:?}", r, bound, got);
                    prop_assert_eq!(&got[0]["ev"], "snapshot");
                    let state = &got[0]["state"];
                    prop_assert_eq!(state["agent"].as_str(), want.map(|w| w.0));
                    prop_assert_eq!(state["session"].as_str(), want.map(|w| w.1));
                    for k in ["prompt", "panel", "screen"] {
                        prop_assert_eq!(&state[k], &Value::Null, "{} after {:?} on {:?}", k, r, bound);
                    }
                    prop_assert!(!s.st.lock().unwrap().spinning, "spinning after {:?} on {:?}", r, bound);
                    let texts: Vec<&str> = state["entries"].as_array().unwrap().iter().filter_map(|e| e["t"].as_str()).collect();
                    let said = match r { Runs::Claude(c) => vec![format!("conversation {c}")], _ => vec![] };
                    prop_assert_eq!(texts, said);
                }
                bound = want;
            }
        }
    }

    proptest! {
        // Each case watches a folder for real, which takes the OS most of a second.
        #![proptest_config(ProptestConfig::with_cases(4))]

        /// Bug: the OS reports a transcript by its real path (/private/tmp/…); its folder was
        /// watched by the path it was reached through (/tmp/…), so nothing written was read.
        #[test]
        fn a_transcript_reached_through_links_is_followed(depth in 1..4usize, name in "[a-z]{1,8}", text in "[a-z]{1,12}") {
            let dir = Scratch::new("link");
            let mut via = dir.0.join("real").join(&name);
            std::fs::create_dir_all(&via).unwrap();
            for i in 0..depth {
                let link = dir.0.join(format!("link{i}"));
                std::os::unix::fs::symlink(&via, &link).unwrap();
                via = link;
            }
            let transcript = via.join("t.jsonl");
            std::fs::write(&transcript, "").unwrap();
            let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.0.clone());
            *hub.watcher.lock().unwrap() = Some(notify::recommended_watcher(|_: notify::Result<notify::Event>| {}).unwrap());
            let s = hub.session("t1");
            let (client, mut from) = viewer();
            let watching = hub.watch_dir(&transcript);
            {
                let mut st = s.st.lock().unwrap();
                st.agent = Some(Agent::Claude);
                st.path = Some(transcript.clone());
                st.watching = watching;
                st.subs.push(client);
            }
            let line = json!({"type": "user", "timestamp": "2026-12-08T10:00:00Z", "message": {"content": text}});
            std::fs::OpenOptions::new().append(true).open(&transcript).unwrap().write_all(format!("{line}\n").as_bytes()).unwrap();
            hub.on_files(&[std::fs::canonicalize(&transcript).unwrap()]);
            let got = received(&s, &mut from);
            let texts: Vec<&str> =
                got.iter().flat_map(|m| m["entries"].as_array().into_iter().flatten()).filter_map(|e| e["t"].as_str()).collect();
            prop_assert_eq!(texts, vec![text.as_str()]);
        }
    }

    proptest! {
        /// Bug: with no status from the program, an open turn counted as working until the
        /// transcript closed it, which some never do. It works while the screen or the
        /// transcript shows it, or just after a message was sent; a menu means it waits on
        /// you. The program's own word, when it gives one, decides.
        #[test]
        fn without_a_status_a_turn_works_only_while_something_shows_it(
            open in any::<bool>(),
            signal in age(),
            expect in age(),
            menu in any::<bool>(),
            word in prop::option::of(prop::sample::select(&["working", "blocked", "idle", "done"][..])),
        ) {
            let now = Instant::now();
            let mut st = State::default();
            st.log.turn_open = open;
            st.signal = signal.map(|a| now.checked_sub(a).unwrap());
            st.expect = expect.map(|a| now.checked_sub(a).unwrap());
            if menu {
                st.prompt = json!({"q": "Allow?", "options": ["Yes", "No"], "sel": 0});
            }
            if let Some(w) = word {
                st.status = json!({"state": w});
            }
            let recent = |a: Option<Duration>| a.is_some_and(|a| a < SIGNAL);
            let want = match word {
                Some(w) => (w == "working", w == "blocked"),
                None => (!menu && (open && recent(signal) || recent(expect)), menu),
            };
            let snap = snapshot("t1", &st);
            prop_assert_eq!((snap["working"].as_bool(), snap["blocked"].as_bool()), (Some(want.0), Some(want.1)));
        }
    }
}

/// Agents this computer's files don't have: on another machine, or where herdr-core
/// can't tell what a terminal runs (Windows).
#[cfg(all(test, unix))]
mod elsewhere {
    use super::props::{Scratch, fake_hc, received, viewer};
    use super::*;

    fn put(path: &Path, lines: &[Value]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
    }

    fn said(text: &str) -> Value {
        json!({"type": "user", "timestamp": "2026-12-08T10:00:00Z", "message": {"content": text}})
    }

    /// The texts of the entries in what a view was sent.
    fn texts(got: &[Value]) -> Vec<String> {
        got.iter()
            .flat_map(|m| m["entries"].as_array().or(m["state"]["entries"].as_array()).into_iter().flatten())
            .filter_map(|e| e["t"].as_str().map(str::to_string))
            .collect()
    }

    /// Bug: an agent in a Space on another machine (terminal "box/t1") was looked for in
    /// this computer's files, so its chat stayed empty. It is found and read on its machine.
    #[test]
    fn an_agent_on_another_machine_is_read_there() {
        let dir = Scratch::new("there");
        let (here, there) = (dir.0.join("here"), dir.0.join("there"));
        let cwd = there.join("proj");
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        let sid = "0f6c1e7a-4444-4444-8444-000000000004";
        let transcript = there.join(".claude/projects/p").join(format!("{sid}.jsonl"));
        put(&transcript, &[said("hello there")]);
        let pid = 4_000_010;
        std::fs::create_dir_all(there.join(".claude/sessions")).unwrap();
        std::fs::write(crate::claude::session_file(pid, &there), json!({"sessionId": sid}).to_string()).unwrap();
        let fg = json!({"argv": ["claude"], "name": "2.1.0", "cwd": cwd, "pid": pid});
        std::fs::write(dir.0.join("answer"), json!({"cwd": cwd, "foreground": fg}).to_string()).unwrap();

        let hub = Hub::new(fake_hc(&dir.0), here);
        hub.cores.lock().unwrap().insert(Some("box".into()), Arc::new(crate::host::tests::machine_here("box", &there)));
        assert!(hub.session("t1").core.is_none(), "this computer's own terminal");
        let wsl = Hub::with(hc::Bin::at(PathBuf::from("/nonexistent/hc")), dir.0.clone(), true);
        assert!(wsl.session("t1").core.as_ref().is_some_and(|c| c.name().is_empty()), "herdr-core's own machine (WSL)");
        let s = hub.session("box/t1");
        assert!(s.core.is_some());
        let (client, mut from) = viewer();
        s.st.lock().unwrap().subs.push(client);
        hub.bind(&s);
        let got = received(&s, &mut from);
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0]["state"]["agent"], "claude");
        assert_eq!(texts(&got), ["hello there"]);
        // It gains a line there; the next read sends it.
        put(&transcript, &[said("and more")]);
        hub.pump(&s, false);
        assert_eq!(texts(&received(&s, &mut from)), ["and more"]);
        // /clear there: the sessions file names another conversation, and the poll binds again.
        let next = "0f6c1e7a-5555-4555-8555-000000000005";
        put(&there.join(".claude/projects/p").join(format!("{next}.jsonl")), &[said("a new one")]);
        std::thread::sleep(Duration::from_millis(1100));
        std::fs::write(crate::claude::session_file(pid, &there), json!({"sessionId": next}).to_string()).unwrap();
        assert!(hub.side_moved(&s));
        hub.bind(&s);
        assert_eq!(texts(&received(&s, &mut from)), ["a new one"]);
        s.st.lock().unwrap().closed = true;
    }

    /// Bug: on Windows herdr-core can't tell what runs in a terminal's foreground, so no
    /// agent was ever found. The program the view names stands in while the terminal
    /// runs; without a sessions file, Claude's newest transcript for the folder since the
    /// terminal was made is the one.
    #[test]
    fn the_program_the_view_names_stands_in_for_an_unknown_foreground() {
        let dir = Scratch::new("hint");
        let home = dir.0.clone();
        let transcript = home.join(".claude/projects/C--work-proj/abc.jsonl");
        put(&transcript, &[said("from windows")]);
        let made = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64 - 60_000;
        let info = |exited: bool| {
            let mut v = json!({"cwd": r"C:\work\proj", "argv": [r"C:\Program Files\PowerShell\7\pwsh.exe"],
                               "pid": 2_000_000_043, "created_ms": made, "foreground": null});
            if exited {
                v["exit_code"] = json!(0);
            }
            std::fs::write(home.join("answer"), v.to_string()).unwrap();
        };
        info(false);
        let hub = Hub::new(fake_hc(&home), home.clone());
        let s = hub.session("t1");
        hub.bind(&s);
        assert_eq!(s.st.lock().unwrap().path, None, "nothing names an agent");
        s.st.lock().unwrap().hint = Some(Agent::Claude);
        hub.bind(&s);
        assert_eq!(s.st.lock().unwrap().path, Some(transcript));
        info(true);
        hub.bind(&s);
        assert_eq!(s.st.lock().unwrap().path, None, "the terminal's program ended");
    }

    /// Bug: herdr-core on Windows names the terminal's own shell as its foreground. That
    /// counted as the agent's own process, so a Claude started from the shell had no
    /// sessions file under that pid, read as "starting", and the view stayed empty.
    #[test]
    fn on_windows_a_shell_named_as_the_foreground_is_what_the_agent_runs_below() {
        let shell = json!({"argv": [r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\pwsh.exe", "-NoExit"],
                           "name": "pwsh.exe", "pid": 38672, "cwd": r"F:\Games"});
        let info = json!({"pid": 38672, "cwd": r"F:\Games", "argv": shell["argv"], "foreground": shell});
        let cwd = r"F:\Games".to_string();
        assert_eq!(runs(&info, Some(Agent::Claude), true), (Some(Agent::Claude), Some((38672, false)), cwd.clone()));
        assert_eq!(runs(&info, Some(Agent::Claude), false).0, None, "elsewhere the foreground the core names is what runs");
        let older = json!({"pid": 38672, "cwd": r"F:\Games", "argv": shell["argv"], "foreground": null});
        assert_eq!(runs(&older, Some(Agent::Claude), false), (Some(Agent::Claude), Some((38672, false)), cwd.clone()));
        let claude = json!({"pid": 38672, "cwd": r"F:\Games",
                            "foreground": {"argv": [r"C:\Users\me\.local\bin\claude.exe"], "name": "claude.exe", "pid": 31932}});
        assert_eq!(runs(&claude, None, true), (Some(Agent::Claude), Some((31932, true)), cwd));
        let mut ended = info.clone();
        ended["exit_code"] = json!(0);
        assert_eq!(runs(&ended, Some(Agent::Claude), true).0, None, "the terminal's program ended");
    }
}
