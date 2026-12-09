//! yuzora-chatd: the sidecar behind the yuzora-chat layout, run as a child of the
//! Yuzora executable (`<yuzora> --yuzora-chatd …`; main.rs hands it over before
//! anything else starts).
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
mod files;
mod hc;
mod hub;
mod mermaid;
mod pi;
mod screen;

use agent::Agent;
use chat::Log;
use hub::{Client, Hub};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PROTOCOL: &str = "yzc/1";
const MAX_LINE: u64 = 1 << 20;

struct Server {
    token: String,
    started: Instant,
    last_active_ms: AtomicU64,
    open: AtomicUsize,
    log: Mutex<fs::File>,
    state: PathBuf,
    hub: Arc<Hub>,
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
    PathBuf::from(var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_else(|| "/".into()))
}

fn serve(args: &[String]) {
    let state = PathBuf::from(arg_after(args, "--state").expect("--state <dir>"));
    let idle_exit = arg_after(args, "--idle-exit").map(|s| s.parse::<u64>().expect("--idle-exit <secs>"));
    fs::create_dir_all(&state).expect("state dir");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().expect("local addr").port();
    let token = random_hex(16);
    let log = fs::OpenOptions::new().create(true).append(true).open(state.join("chatd.log")).expect("log file");
    mermaid::prune(&state);
    let hub = Hub::new(arg_after(args, "--hc").map(PathBuf::from).unwrap_or_else(hc::find), home());
    let server = Arc::new(Server {
        token: token.clone(),
        started: Instant::now(),
        last_active_ms: AtomicU64::new(0),
        open: AtomicUsize::new(0),
        log: Mutex::new(log),
        state: state.clone(),
        hub: hub.clone(),
    });
    hub.start();
    let pid = std::process::id();
    let info = json!({"port": port, "token": token, "pid": pid, "version": env!("CARGO_PKG_VERSION")});
    write_private(&state.join("chatd.json"), &info.to_string());
    server.log(&format!("listening on 127.0.0.1:{port} pid {pid}, hc {}", hub.hc.display()));
    if let Some(secs) = idle_exit {
        let s = server.clone();
        std::thread::spawn(move || idle_watch(s, secs));
    }
    for conn in listener.incoming() {
        let Ok(stream) = conn else { continue };
        let s = server.clone();
        std::thread::spawn(move || {
            s.open.fetch_add(1, Ordering::SeqCst);
            s.touch();
            if let Err(e) = handle(&s, stream) {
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

fn handle(s: &Server, stream: TcpStream) -> Result<(), String> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
    let _ = stream.set_nodelay(true);
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let first = read_line(&mut reader)?.ok_or("closed before hello")?;
    let hello: Option<Value> = serde_json::from_str(&first).ok();
    let ok = hello
        .as_ref()
        .is_some_and(|h| h["hello"] == PROTOCOL && h["token"].as_str().is_some_and(|t| same(t, &s.token)));
    if !ok {
        return Err(format!("rejected hello ({} bytes)", first.len()));
    }
    stream.set_read_timeout(None).map_err(|e| e.to_string())?;
    let client = Client::new(stream);
    client.send(&json!({"hello": PROTOCOL, "version": env!("CARGO_PKG_VERSION")}));
    let result = serve_client(s, &client, &mut reader);
    s.hub.unwatch(&client);
    result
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
                    hub.watch(client, t, &id);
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
            "mermaid" => {
                // Drawn on its own thread: a first diagram loads the system fonts.
                let (client, id, state) = (client.clone(), id.clone(), s.state.clone());
                let src = req["src"].as_str().unwrap_or("").to_string();
                let colors = mermaid::Colors::from_json(&req["colors"]);
                std::thread::spawn(move || {
                    let mut v = match mermaid::draw(&src, &colors, &state) {
                        Ok(d) => json!({"file": d.file, "w": d.w, "h": d.h}),
                        Err(e) => json!({"error": e}),
                    };
                    v["id"] = id;
                    client.send(&v);
                });
            }
            "keys" => {
                let r = match hub.terminal_of(client) {
                    Some(t) => hub.rpc("terminal.keys", json!({"terminal": t, "keys": req["keys"]})),
                    None => Err("not watching a terminal".into()),
                };
                reply(match r {
                    Ok(_) => json!({"ok": true}),
                    Err(e) => json!({"error": e}),
                });
            }
            "send" => {
                // terminal.send waits for the program to be ready; on its own connection, so the
                // screen reader isn't held up behind it.
                let Some(t) = hub.terminal_of(client) else {
                    reply(json!({"error": "not watching a terminal"}));
                    continue;
                };
                let (hub, client, text, bin) = (hub.clone(), client.clone(), req["text"].clone(), hub.hc.clone());
                let id = id.clone();
                std::thread::spawn(move || {
                    let r = hc::Conn::open(&bin)
                        .and_then(|mut c| c.call("terminal.send", json!({"terminal": t, "text": text})));
                    if r.is_ok() {
                        hub.expect_turn(&t);
                    }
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

/// Constant-time comparison for the token.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(kani)]
mod proofs {
    /// same is equality, for every pair of tokens up to 8 bytes.
    #[kani::proof]
    #[kani::unwind(10)]
    fn same_is_equality() {
        let (a, b): ([u8; 8], [u8; 8]) = (kani::any(), kani::any());
        let (la, lb): (usize, usize) = (kani::any(), kani::any());
        kani::assume(la <= 8 && lb <= 8);
        let (Ok(a), Ok(b)) = (std::str::from_utf8(&a[..la]), std::str::from_utf8(&b[..lb])) else { return };
        assert_eq!(super::same(a, b), a == b);
    }
}

fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system's random source");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Written beside, then renamed over: a reader never sees half a file.
fn write_private(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp");
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(&tmp).expect("state file");
    f.write_all(text.as_bytes()).expect("state file");
    drop(f);
    fs::rename(&tmp, path).expect("state file");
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
