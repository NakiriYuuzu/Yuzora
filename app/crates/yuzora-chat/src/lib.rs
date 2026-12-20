//! The built-in chat panes share one in-process server (`serve_here`) on all platforms.
//! The standalone entry point remains for diagnostics and drawing diagrams.
//!
//! Loopback TCP, newline-delimited JSON. The first line must be
//! {"hello":"yzc/1","token":"…"} with the token from <state>/chatd.json (mode 0600);
//! anything else (a wrong token, a web page's request) is closed without a reply.
//!
//!   --yuzora-chatd --state <dir> [--hc <hc>] [--idle-exit <secs>]   serve (--hc, else $HC_BIN, picks the hc)
//!   --yuzora-chatd --bench <transcript_full.jsonl>                parse cost (agy)
//!   --yuzora-chatd --dump <agy|claude|codex|pi> <transcript>      entry kinds and usage

mod agent;
mod agy;
mod chat;
mod claude;
mod codex;
#[cfg(test)]
mod content_tests;
mod context;
mod files;
mod hc;
mod host;
mod hub;
mod media;
mod mermaid;
mod parse;
mod pi;
mod screen;
mod token;

use agent::Agent;
use chat::Log;
pub use context::context_indicator;
use hub::{Client, Hub, LOOK_AFTER_KEYS, LOOK_WHILE_SENDING};
pub use media::image_bytes;
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use token::same;

const PROTOCOL: &str = "yzc/1";
const MAX_LINE: u64 = 1 << 20;
/// A message sent while the agent shows a panel would go into it (see "send").
const PANEL_OPEN: &str = "The agent shows a panel (/config): close it first (Esc), or what you send goes into it.";

struct Server {
    token: String,
    started: Instant,
    last_active_ms: AtomicU64,
    open: AtomicUsize,
    log: Mutex<fs::File>,
    state: PathBuf,
    hub: Arc<Hub>,
    /// Inside the app: how to start the sidecar apart from it, to draw diagrams in.
    apart: Option<fn() -> std::process::Command>,
}

impl Server {
    fn log(&self, msg: &str) {
        let t = self.started.elapsed().as_millis();
        if let Ok(mut f) = self.log.lock() {
            let _ = writeln!(f, "[{t:>8}ms] {msg}");
        }
    }
    fn touch(&self) {
        self.last_active_ms.store(self.started.elapsed().as_millis() as u64, Ordering::Relaxed);
    }
}

/// The argument that makes the Yuzora executable this sidecar.
pub const CHILD_ARG: &str = "--yuzora-chatd";

/// Runs the sidecar with this process's arguments (`CHILD_ARG` first); returns the exit code.
pub fn child_main() -> i32 {
    let mut args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(CHILD_ARG) {
        args.remove(1);
    }
    match args.get(1).map(String::as_str) {
        Some("--bench") => bench(&args),
        Some("--dump") => dump(&args),
        Some("--statusline") => context::print_status(),
        Some("--mermaid") => mermaid::child(Path::new(args.get(2).map_or("", String::as_str))),
        _ if args.iter().any(|a| a == "--state") => serve(&args),
        _ => {
            eprintln!(
                "usage: {CHILD_ARG} --state <dir> [--hc <hc>] [--idle-exit <secs>] | --bench <transcript> | --dump <agent> <transcript>"
            );
            return 2;
        }
    }
    0
}

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

fn home() -> PathBuf {
    let var = |k| std::env::var(k).ok().filter(|s: &String| !s.is_empty());
    // On Windows the agents keep their files in the profile folder whatever HOME says
    // (Node's os.homedir() reads USERPROFILE).
    let (first, then) = if cfg!(windows) { ("USERPROFILE", "HOME") } else { ("HOME", "USERPROFILE") };
    PathBuf::from(var(first).or_else(|| var(then)).unwrap_or_else(|| "/".into()))
}

fn serve(args: &[String]) {
    let state = PathBuf::from(arg_after(args, "--state").expect("--state <dir>"));
    let idle_exit = arg_after(args, "--idle-exit").map(|s| s.parse::<u64>().expect("--idle-exit <secs>"));
    let hc = hc::Bin::at(arg_after(args, "--hc").map(PathBuf::from).unwrap_or_else(hc::find));
    let (server, listener, _) = start(&state, Hub::with(hc, home(), false), None).unwrap_or_else(|e| panic!("{e}"));
    if let Some(secs) = idle_exit {
        let s = server.clone();
        std::thread::spawn(move || idle_watch(s, secs));
    }
    accept(&server, &listener);
}

/// How the app runs the sidecar inside itself.
pub struct Inside {
    /// The app's own command for hc (the core in WSL or native; no console window).
    pub hc: fn() -> std::process::Command,
    /// The app's own executable as this sidecar (`CHILD_ARG` given), to draw diagrams in.
    pub child: fn() -> std::process::Command,
    /// herdr-core runs in WSL: its terminals' files are read through it.
    pub core_elsewhere: bool,
}

/// Where the sidecar listens, as chatd.json says.
#[derive(Clone, Debug, PartialEq)]
pub struct Served {
    pub port: u16,
    pub token: String,
    pub pid: u32,
    pub version: &'static str,
}

/// The sidecar serving inside this process. Held while it starts: a second call waits for
/// the first, and gets where it listens.
static SERVING: Mutex<Option<Served>> = Mutex::new(None);

/// Serves from inside this process, once; later calls find it running. Says where, as
/// <state>/chatd.json does (the child's too), for the app to connect without reading that.
/// It runs until the app quits.
pub fn serve_here(state: PathBuf, inside: Inside) -> Result<Served, String> {
    let mut serving = SERVING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = serving.as_ref() {
        return Ok(s.clone());
    }
    let hub = Hub::with(hc::Bin::app(inside.hc), home(), inside.core_elsewhere);
    let (server, listener, served) = start(&state, hub, Some(inside.child))?;
    std::thread::Builder::new()
        .name("yuzora-chatd".into())
        .spawn(move || accept(&server, &listener))
        .map_err(|e| e.to_string())?;
    *serving = Some(served.clone());
    Ok(served)
}

/// Listens on loopback and writes <state>/chatd.json.
fn start(
    state: &Path,
    hub: Arc<Hub>,
    apart: Option<fn() -> std::process::Command>,
) -> Result<(Arc<Server>, TcpListener, Served), String> {
    let err = |what: &'static str| move |e: std::io::Error| format!("{what}: {e}");
    fs::create_dir_all(state).map_err(err("state dir"))?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(err("bind loopback"))?;
    let port = listener.local_addr().map_err(err("local addr"))?.port();
    let token = random_hex(16);
    let log =
        fs::OpenOptions::new().create(true).append(true).open(state.join("chatd.log")).map_err(err("log file"))?;
    mermaid::prune(state);
    let server = Arc::new(Server {
        token: token.clone(),
        started: Instant::now(),
        last_active_ms: AtomicU64::new(0),
        open: AtomicUsize::new(0),
        log: Mutex::new(log),
        state: state.to_path_buf(),
        hub: hub.clone(),
        apart,
    });
    let pid = std::process::id();
    let version = env!("CARGO_PKG_VERSION");
    let info = json!({"port": port, "token": token, "pid": pid, "version": version});
    write_private(&state.join("chatd.json"), &info.to_string()).map_err(err("state file"))?;
    // Only now: a failed start leaves no thread or hc connection behind (inside the app it is tried again).
    hub.start();
    server.log(&format!("listening on 127.0.0.1:{port} pid {pid}, hc {}", hub.hc.display()));
    Ok((server, listener, Served { port, token, pid, version }))
}

fn accept(server: &Arc<Server>, listener: &TcpListener) {
    for conn in listener.incoming() {
        let Ok(stream) = conn else { continue };
        let s = server.clone();
        std::thread::spawn(move || {
            s.open.fetch_add(1, Ordering::SeqCst);
            s.touch();
            if let Err(e) = handle(&s, stream, HELLO_WITHIN) {
                s.log(&e);
            }
            s.open.fetch_sub(1, Ordering::SeqCst);
            s.touch();
        });
    }
}

fn idle_watch(s: Arc<Server>, secs: u64) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let now = s.started.elapsed().as_millis() as u64;
        let idle = now.saturating_sub(s.last_active_ms.load(Ordering::Relaxed));
        if s.open.load(Ordering::SeqCst) == 0 && idle > secs * 1000 {
            s.log("idle, exiting");
            let _ = fs::remove_file(s.state.join("chatd.json"));
            std::process::exit(0);
        }
    }
}

/// How long a connection has to say hello.
const HELLO_WITHIN: Duration = Duration::from_secs(5);

fn handle(s: &Server, stream: TcpStream, hello_within: Duration) -> Result<(), String> {
    let _ = stream.set_nodelay(true);
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    // The time limit goes on the handle that reads, and comes off it: on Windows a clone is a
    // socket handle of its own (WSADuplicateSocketW), whose limit the other's doesn't change.
    // Left on, it ended every connection idle for that long after hello (os error 10060).
    reader.get_ref().set_read_timeout(Some(hello_within)).map_err(|e| e.to_string())?;
    let first = read_line(&mut reader)?.ok_or("closed before hello")?;
    let hello: Option<Value> = serde_json::from_str(&first).ok();
    let ok = hello
        .as_ref()
        .is_some_and(|h| h["hello"] == PROTOCOL && h["token"].as_str().is_some_and(|t| same(t, &s.token)));
    if !ok {
        return Err(format!("rejected hello ({} bytes)", first.len()));
    }
    reader.get_ref().set_read_timeout(None).map_err(|e| e.to_string())?;
    let client = Client::new(stream);
    client.send(&json!({"hello": PROTOCOL, "version": env!("CARGO_PKG_VERSION")}));
    let result = serve_client(s, &client, &mut reader);
    s.hub.unwatch(&client);
    result
}

// Never infer the destination of an input event from a socket's last watch.
// A watch can be queued behind another request while the UI already shows a new pane.
fn input_target(req: &Value, watching: Option<String>) -> Result<String, String> {
    let Some(t) = watching.filter(|t| !t.is_empty() && req["terminal"] == *t) else {
        return Err("The agent changed. Check the chat and try again.".into());
    };
    Ok(t)
}

// A click must answer precisely the question that was on screen when it
// was drawn. Even moving the cursor externally invalidates the arrow count.
fn answer_keys(req: &Value, screen: &str) -> Result<Value, String> {
    let (prompt, _) = screen::live(screen);
    let index = req["answer"].as_u64();
    let options = prompt["options"].as_array();
    let Some((index, sel)) = index.zip(prompt["sel"].as_u64()).filter(|(i, sel)| {
        prompt == req["prompt"] && options.is_some_and(|o| *i < o.len() as u64 && *sel < o.len() as u64)
    }) else {
        return Err("The choices have changed. Check the terminal and choose again.".into());
    };
    let (prev, next) = if prompt["track"] == true { ("left", "right") } else { ("up", "down") };
    let mut keys = vec![if index > sel { next } else { prev }; index.abs_diff(sel) as usize];
    let session = prompt["sessionOnly"] == true && prompt["disclosure"] != index;
    keys.push(if session { "s" } else { "enter" });
    Ok(json!(keys))
}

// Wheel events can arrive after the menu closed or changed. Navigation can
// only move a live model cursor, never confirm a choice or answer a prompt.
fn model_keys(req: &Value, screen: &str) -> Option<Value> {
    let (prompt, _) = screen::live(screen);
    if prompt["selector"] != "model" || prompt != req["prompt"] {
        return None;
    }
    if req["step"] == "scope" && prompt["scope"] == true {
        return Some(json!(["tab"]));
    }
    let step = req["step"].as_i64()?;
    if step == 0 || !(-8..=8).contains(&step) {
        return None;
    }
    Some(json!(vec![if step > 0 { "down" } else { "up" }; step.unsigned_abs() as usize]))
}

// A picker isn't a turn. terminal.send waits for one and can retry Enter,
// which would select the highlighted model without waiting for the user.
fn selector_keys(text: &str) -> Option<Value> {
    if !matches!(text, "/model" | "/effort" | "/thinking" | "/context") {
        return None;
    }
    let mut keys: Vec<_> = text.chars().map(|c| c.to_string()).collect();
    keys.push("enter".into());
    Some(json!(keys))
}

fn serve_client(s: &Server, client: &Arc<Client>, reader: &mut BufReader<TcpStream>) -> Result<(), String> {
    let hub = &s.hub;
    while let Some(line) = read_line(reader)? {
        s.touch();
        let req: Value = serde_json::from_str(&line).map_err(|e| format!("bad request: {e}"))?;
        let id = req["id"].clone();
        let reply = |v: Value| {
            let mut v = v;
            v["id"] = id.clone();
            client.send(&v);
        };
        match req["op"].as_str().unwrap_or("") {
            "watch" => {
                let t = req["terminal"].as_str().unwrap_or("");
                if t.is_empty() {
                    hub.unwatch(client);
                    reply(json!({"state": null}));
                } else {
                    let hint = req["program"].as_str().and_then(Agent::from_program);
                    hub.watch(client, t, hint, &id);
                }
            }
            "visible" => {
                hub.set_visible(client, req["on"].as_bool().unwrap_or(true));
                reply(json!({"ok": true}));
            }
            "page" => {
                let before = req["before"].as_u64().unwrap_or(0) as usize;
                let count = req["count"].as_u64().unwrap_or(60) as usize;
                reply(json!({"entries": hub.page(client, before, count)}));
            }
            "files" => reply(json!({"items": hub.files(client, req["q"].as_str().unwrap_or(""))})),
            "commands" => reply(json!({"items": hub.commands(client)})),
            "skills" => {
                let items = match input_target(&req, hub.terminal_of(client)) {
                    Ok(_) => hub.codex_skills(client),
                    Err(_) => Vec::new(),
                };
                reply(json!({"items": items}));
            }
            "mermaid" => {
                // Drawn on its own thread: a first diagram loads the system fonts.
                let (client, id, state, apart) = (client.clone(), id.clone(), s.state.clone(), s.apart);
                let src = req["src"].as_str().unwrap_or("").to_string();
                let colors = req["colors"].clone();
                std::thread::spawn(move || {
                    let drawn = match apart {
                        Some(child) => mermaid::draw_apart(child(), &src, &colors, &state),
                        None => mermaid::draw(&src, &mermaid::Colors::from_json(&colors), &state),
                    };
                    let mut v = match drawn {
                        Ok(d) => json!({"file": d.file, "w": d.w, "h": d.h}),
                        Err(e) => json!({"error": e}),
                    };
                    v["id"] = id;
                    client.send(&v);
                });
            }
            "attachments" => {
                let r = input_target(&req, hub.terminal_of(client)).and_then(|t| {
                    hub.verify_input(&t)?;
                    let view = hub.rpc("terminal.read", json!({"terminal":t,"lines":0}))?;
                    let text = view["text"].as_str().unwrap_or("");
                    let (prompt, panel) = screen::live(text);
                    if !prompt.is_null() || !panel.is_null() || screen::working(text) {
                        return Err("Wait for the agent's input box before attaching an image.".into());
                    }
                    Ok(screen::images(text))
                });
                reply(match r {
                    Ok(count) => json!({"count":count}),
                    Err(e) => json!({"error":e}),
                });
            }
            "keys" | "answer" | "navigate" => {
                let r = input_target(&req, hub.terminal_of(client)).and_then(|t| {
                    hub.verify_input(&t)?;
                    hub.look(&t, LOOK_AFTER_KEYS);
                    let keys = if req["op"] == "keys" {
                        req["keys"].clone()
                    } else {
                        let shown = hub.rpc("terminal.read", json!({"terminal": t, "lines": 0}))?;
                        let screen = shown["text"].as_str().unwrap_or("");
                        if req["op"] == "answer" {
                            answer_keys(&req, screen)?
                        } else if let Some(keys) = model_keys(&req, screen) {
                            keys
                        } else {
                            return Ok(json!({"stale": true}));
                        }
                    };
                    hub.rpc("terminal.keys", json!({"terminal": t, "keys": keys}))?;
                    Ok(json!({"ok": true}))
                });
                reply(r.unwrap_or_else(|e| json!({"error": e})));
            }
            "send" => {
                // terminal.send waits for the program to be ready; on its own connection, so the
                // screen reader isn't held up behind it.
                let t = match input_target(&req, hub.terminal_of(client)) {
                    Ok(t) => t,
                    Err(e) => {
                        reply(json!({"error": e}));
                        continue;
                    }
                };
                let (hub, client, text, bin) = (hub.clone(), client.clone(), req["text"].clone(), hub.hc.clone());
                let images = req["images"].as_u64().unwrap_or(0);
                let picker = text.as_str().and_then(selector_keys).filter(|_| images == 0);
                let id = id.clone();
                // terminal.send answers seconds after the text went in (it waits to see a turn
                // start, which a slash command's panel never does): read the screen meanwhile.
                hub.look(&t, LOOK_WHILE_SENDING);
                std::thread::spawn(move || {
                    let r = hc::Conn::open(&bin).and_then(|mut c| {
                        hub.verify_input(&t)?;
                        // A panel (/config) takes what is typed as its keys: the Enter after the
                        // text would change the setting it has selected.
                        let shown = c.call("terminal.read", json!({"terminal": t, "lines": 0}))?;
                        let (prompt, panel) = screen::live(shown["text"].as_str().unwrap_or(""));
                        if !panel.is_null() {
                            return Err(PANEL_OPEN.to_owned());
                        }
                        if !prompt.is_null() {
                            return Err("Answer the agent's question before sending a message.".to_owned());
                        }
                        if images > 0
                            && (screen::images(shown["text"].as_str().unwrap_or("")) as u64 != images
                                || screen::working(shown["text"].as_str().unwrap_or("")))
                        {
                            return Err("The attached images changed. Check the terminal before sending.".into());
                        }
                        if images > 0 && text == "" {
                            c.call("terminal.keys", json!({"terminal": t, "keys": ["enter"]}))
                        } else if let Some(keys) = &picker {
                            if screen::working(shown["text"].as_str().unwrap_or("")) {
                                return Err("Wait for the current turn to finish before changing models.".into());
                            }
                            c.call("terminal.keys", json!({"terminal": t, "keys": keys}))
                        } else {
                            c.call("terminal.send", json!({"terminal": t, "text": text}))
                        }
                    });
                    if r.is_ok() && picker.is_none() {
                        hub.expect_turn(&t);
                    }
                    // It answered: the close look it had while it waited ends as one after keys.
                    hub.look_only(&t, LOOK_AFTER_KEYS);
                    let mut v = match r {
                        Ok(_) => json!({"ok": true}),
                        Err(e) => json!({"error": e}),
                    };
                    v["id"] = id;
                    client.send(&v);
                    hub.rebind_later(&t, 1200);
                });
            }
            other => reply(json!({"error": format!("unknown op {other:?}")})),
        }
    }
    Ok(())
}

fn read_line(r: &mut BufReader<TcpStream>) -> Result<Option<String>, String> {
    let mut buf = Vec::new();
    let n = r.by_ref().take(MAX_LINE).read_until(b'\n', &mut buf).map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(None);
    }
    if buf.last() != Some(&b'\n') {
        return Err(if n as u64 >= MAX_LINE { "line too long".into() } else { "closed mid-line".into() });
    }
    buf.pop();
    String::from_utf8(buf).map(Some).map_err(|_| "not utf-8".into())
}

fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system's random source");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Written beside, then renamed over: a reader never sees half a file.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(&tmp)?;
    f.write_all(text.as_bytes())?;
    drop(f);
    fs::rename(&tmp, path)
}

/// What a transcript costs: a full parse, and one appended step after it.
fn bench(args: &[String]) {
    let path = arg_after(args, "--bench").expect("--bench <transcript>");
    let data = fs::read(&path).expect("transcript");
    let text = String::from_utf8_lossy(&data);
    let lines: Vec<&str> = text.lines().collect();
    let home = home().to_string_lossy().into_owned();
    let runs = 50;
    let t = Instant::now();
    let mut entries = 0;
    for _ in 0..runs {
        let mut p = Log::default();
        let mut ch = Vec::new();
        for l in &lines {
            Agent::Agy.feed(&mut p, l, &home, &mut ch);
        }
        entries = p.entries.len();
    }
    let full = t.elapsed().as_secs_f64() * 1000.0 / runs as f64;
    // One step appended: parse it and serialize what changed, as pump does.
    let mut p = Log::default();
    let mut ch = Vec::new();
    for l in &lines[..lines.len().saturating_sub(1)] {
        Agent::Agy.feed(&mut p, l, &home, &mut ch);
    }
    let last = lines.last().copied().unwrap_or("");
    let mut spent = Duration::ZERO;
    let mut bytes = 0;
    for _ in 0..runs {
        let mut q = Log::default();
        q.entries = p.entries.clone();
        let mut ch = Vec::new();
        let t0 = Instant::now();
        Agent::Agy.feed(&mut q, last, &home, &mut ch);
        bytes = ch.iter().map(|&i| q.entries[i].json(i).to_string().len()).sum::<usize>();
        spent += t0.elapsed();
    }
    let step = spent.as_secs_f64() * 1000.0 / runs as f64;
    println!(
        "{}",
        json!({"file": path, "bytes": data.len(), "lines": lines.len(), "entries": entries,
               "full_parse_ms": full, "append_step_ms": step, "append_step_bytes_sent": bytes})
    );
}

/// What a transcript reads as: each entry's kind (tool names and states, text
/// length; not the text), whether the turn is open, and the usage.
fn dump(args: &[String]) {
    let (Some(key), Some(path)) = (args.get(2), args.get(3)) else {
        eprintln!("usage: yuzora-chatd --dump <agy|claude|codex|pi> <transcript>");
        std::process::exit(2);
    };
    let Some(agent) = [Agent::Agy, Agent::Claude, Agent::Codex, Agent::Pi].into_iter().find(|a| a.key() == key) else {
        eprintln!("unknown agent {key:?}");
        std::process::exit(2);
    };
    let data = fs::read(path).expect("transcript");
    let text = String::from_utf8_lossy(&data);
    let home = home().to_string_lossy().into_owned();
    let mut log = Log::default();
    let mut ch = Vec::new();
    let t = Instant::now();
    for l in text.lines() {
        agent.feed(&mut log, l, &home, &mut ch);
    }
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    for (i, e) in log.entries.iter().enumerate() {
        let tools: Vec<String> = e.tools.iter().map(|t| format!("{}:{:?}", t.name, t.state)).collect();
        println!("{i:>4} {:<10} {:>6} chars {}", e.kind.word(), e.text.chars().count(), tools.join(" "));
    }
    println!(
        "{}",
        json!({"agent": key, "entries": log.entries.len(), "model": log.model, "turn_open": log.turn_open,
               "usage": log.usage.json(), "parse_ms": ms})
    );
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::Command;

    fn no_hc() -> Command {
        Command::new("/nonexistent/hc")
    }

    /// Stands in for the app's executable as the sidecar: answers a drawing.
    fn child() -> Command {
        let mut c = Command::new("sh");
        c.args(["-c", r#"cat >/dev/null; printf '%s' '{"file":"mmd/x.png","w":3,"h":4}'"#, "sh"]);
        c
    }

    /// Windows: the sidecar runs inside the app, once, says where in chatd.json as the
    /// child does, and draws diagrams in a child.
    #[test]
    fn inside_the_app_it_serves_once_and_draws_apart() {
        let dir = std::env::temp_dir().join(format!("yzc-inside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let inside = || Inside { hc: no_hc, child, core_elsewhere: true };
        let served = serve_here(dir.join("a"), inside()).unwrap();
        assert_eq!(serve_here(dir.join("b"), inside()).unwrap(), served, "where the one serving listens");
        assert!(!dir.join("b/chatd.json").exists(), "served once");
        let info: Value = serde_json::from_str(&fs::read_to_string(dir.join("a/chatd.json")).unwrap()).unwrap();
        assert_eq!(info["pid"], std::process::id());
        assert_eq!(
            (info["port"].as_u64(), info["token"].as_str(), served.version),
            (Some(u64::from(served.port)), Some(served.token.as_str()), env!("CARGO_PKG_VERSION"))
        );
        let stream = TcpStream::connect(("127.0.0.1", info["port"].as_u64().unwrap() as u16)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut w = stream;
        let mut ask = |v: Value| {
            writeln!(w, "{v}").unwrap();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        };
        assert_eq!(ask(json!({"hello": PROTOCOL, "token": info["token"]}))["hello"], PROTOCOL);
        let drawn = ask(json!({"id": 1, "op": "mermaid", "src": "graph TD\n A-->B", "colors": {}}));
        assert_eq!(
            (drawn["file"].as_str(), drawn["w"].as_f64(), drawn["h"].as_f64()),
            (Some("mmd/x.png"), Some(3.0), Some(4.0))
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

/// The connection itself, on every platform (Windows' sockets differ).
#[cfg(test)]
mod connection {
    use super::*;

    #[test]
    fn pickers_open_with_one_enter_and_no_implicit_choice() {
        assert_eq!(selector_keys("/model"), Some(json!(["/", "m", "o", "d", "e", "l", "enter"])));
        assert!(selector_keys("/model\n").is_none());
        assert!(selector_keys("/effort high").is_none());
        assert!(selector_keys("/thinking").is_some());
    }

    #[test]
    fn input_requires_an_explicit_target_matching_the_whole_watched_address() {
        for op in ["send", "keys", "answer", "navigate", "attachments"] {
            let req = json!({"op": op, "terminal": "build/t1"});
            for target in [None, Some("t1"), Some("other/t1"), Some("build/t2")] {
                assert!(input_target(&req, target.map(str::to_owned)).is_err());
            }
            assert!(input_target(&json!({"op": op}), Some("t1".into())).is_err());
            assert_eq!(input_target(&req, Some("build/t1".into())).unwrap(), "build/t1");
        }
    }

    #[test]
    fn model_navigation_never_confirms_or_spills_into_another_dialog() {
        let s = "Scope: all | scoped\ntab scope (all/scoped)\n\n>\n\n→ ✓ Alpha\n    Beta\n\n  Enter to select · Escape to cancel";
        let req = |step: Value| json!({"prompt":screen::live(s).0, "step":step});
        assert_eq!(model_keys(&req(json!(1)), s), Some(json!(["down"])));
        assert_eq!(model_keys(&req(json!("scope")), s), Some(json!(["tab"])));
        for invalid in [json!(0), json!(-9), json!("enter"), json!("s")] {
            assert_eq!(model_keys(&req(invalid), s), None);
        }
        let other = "Allow editing?\n❯ 1. Yes\n  2. No\nEnter to confirm · Esc to cancel";
        assert_eq!(model_keys(&req(json!(1)), &s.replace("Beta", "Gamma")), None);
        assert_eq!(model_keys(&json!({"prompt":screen::live(other).0,"step":1}), other), None);
        assert_eq!(model_keys(&req(json!(1)), ""), None);
    }

    #[test]
    fn answers_cannot_land_on_a_new_question_or_different_selection() {
        let screen = "Allow editing report.md?\n❯ 1. Allow once\n  2. Deny\nEnter to confirm · Esc to cancel";
        let req = json!({"prompt": screen::prompt(screen), "answer": 1});
        assert_eq!(answer_keys(&req, screen).unwrap(), json!(["down", "enter"]));
        assert!(answer_keys(&req, &screen.replace("report", "other")).is_err());
        assert!(answer_keys(&req, &screen.replace("❯ 1", "  1").replace("  2", "❯ 2")).is_err());
        assert!(answer_keys(&req, "done").is_err());
        assert!(answer_keys(&json!({"prompt": req["prompt"], "answer": 3}), screen).is_err());
    }

    fn server(what: &str) -> (PathBuf, Arc<Server>, TcpListener) {
        let dir = std::env::temp_dir().join(format!("yzc-conn-{what}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        let (server, listener, _) = start(&dir.join("state"), hub, None).unwrap();
        (dir, server, listener)
    }

    /// Says hello, waits idle, then asks for a page: the answer, or why there was none.
    fn idle_then_ask(port: u16, token: &str, idle: Duration) -> Result<Value, String> {
        let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(Duration::from_secs(20))).map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        let mut w = stream;
        let mut ask = |v: Value| -> Result<Value, String> {
            writeln!(w, "{v}").map_err(|e| e.to_string())?;
            let mut line = String::new();
            let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("closed".into());
            }
            serde_json::from_str(&line).map_err(|e| e.to_string())
        };
        let hello = ask(json!({"hello": PROTOCOL, "token": token}))?;
        assert_eq!(hello["hello"], PROTOCOL);
        std::thread::sleep(idle);
        ask(json!({"id": 7, "op": "page", "before": 0, "count": 1}))
    }

    /// Bug: on Windows the hello's time limit stayed on the socket handle that reads, so a
    /// connection idle that long after hello was closed (os error 10060), and the chat kept
    /// "Starting the chat service…".
    #[test]
    fn a_connection_stays_open_past_the_hello_time_limit() {
        let (dir, server, listener) = server("idle");
        let port = listener.local_addr().unwrap().port();
        let s = server.clone();
        let served = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle(&s, stream, Duration::from_millis(200))
        });
        let r = idle_then_ask(port, &server.token, Duration::from_millis(800));
        assert_eq!(r.map(|v| (v["id"].clone(), v["entries"].clone())), Ok((json!(7), json!([]))));
        drop(served);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same through the server as it runs, with its own time limit.
    #[test]
    fn a_served_connection_stays_open_past_the_hello_time_limit() {
        let (dir, server, listener) = server("served");
        let port = listener.local_addr().unwrap().port();
        let token = server.token.clone();
        std::thread::spawn(move || accept(&server, &listener));
        let r = idle_then_ask(port, &token, HELLO_WITHIN + Duration::from_millis(1500));
        assert_eq!(r.map(|v| v["id"].clone()), Ok(json!(7)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_connection_that_says_nothing_is_closed_after_the_hello_time_limit() {
        let (dir, server, listener) = server("silent");
        let port = listener.local_addr().unwrap().port();
        let s = server.clone();
        let served = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle(&s, stream, Duration::from_millis(200))
        });
        let _quiet = TcpStream::connect(("127.0.0.1", port)).unwrap();
        assert!(served.join().unwrap().is_err(), "no hello in time");
        let _ = fs::remove_dir_all(&dir);
    }
}
