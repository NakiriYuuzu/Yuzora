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
mod ask;
mod chat;
mod claude;
mod codex;
#[cfg(test)]
mod content_tests;
mod context;
mod files;
mod hand;
mod hc;
mod host;
mod hub;
mod input;
mod media;
mod mermaid;
mod parse;
mod pi;
mod screen;
mod switch;
mod token;

use agent::Agent;
use chat::{Log, Waiting};
pub use context::context_indicator;
use hand::{Hand, Turn};
use hub::{Client, Hub, LOOK_AFTER_KEYS, LOOK_WHILE_SENDING, Session};
use input::{Act, LOOK, SHOWS, SILENT, Step};
pub use media::image_bytes;
use screen::dialog::{Dialog, Form};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, TryLockError, TryLockResult};
use std::time::{Duration, Instant};
use token::same;

const PROTOCOL: &str = "yzc/1";
const MAX_LINE: u64 = 1 << 20;
pub(crate) const GONE: &str = "The agent changed. Check the chat and try again.";
const NO_BOX: &str = "The agent's input box can't be read. Check the terminal, then send it again.";
/// How many of the texts sent from here are known again when the agent puts them back in its box.
const SENT_KEPT: usize = 20;
/// How long an agent may take to put them there once it is stopped.
const COMES_BACK: Duration = Duration::from_millis(2500);
const PANEL_OPEN: &str = "The agent is showing something else. Close it first (Esc).";
const ASKS: &str = "Answer the agent's question before sending a message.";
/// How long an agent that shows nothing of what went into it is waited for. Meanwhile the chat says that
/// it isn't known, and a stop ends it.
const PATIENCE: Duration = Duration::from_secs(30);
/// Between two looks into the transcript for a message that its box doesn't settle.
const ASKS_AGAIN: Duration = Duration::from_millis(250);
/// How long after its box let go of a message the transcript may take to show it.
const WRITES: Duration = Duration::from_secs(1);
/// What stands in the box for so long without being the text that was pasted is what became of it.
const STAYS: Duration = Duration::from_millis(300);
/// How long after its Enter a command may stand in the box, where a list of completions took that one.
const COMMAND_TAKEN: Duration = Duration::from_millis(600);
/// How long after a command its list may take to open: the next message waits to see it.
const COMMAND_OPENS: Duration = Duration::from_millis(250);
/// How long a message or an answer waits for a change of the model that is on its way.
const PICKER_CLOSES: Duration = Duration::from_secs(15);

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
        return Err(GONE.into());
    };
    Ok(t)
}

/// The dialog on the screen now, if it is still the one the person saw: a cursor or a tick that
/// moved doesn't change it, another question or other choices do.
fn same_dialog(req: &Value, shown: screen::Shown, prompted: Option<&Prompted>) -> Result<Box<Dialog>, String> {
    let same = |d: &Dialog| {
        let id = &req["prompt"]["id"];
        *id == *d.id() || prompted.is_some_and(|(sent, was)| *id == **sent && was.same(d))
    };
    match shown {
        screen::Shown::Asked(d) if same(&d) => Ok(d),
        _ => Err(input::GONE.into()),
    }
}

/// The dialog the views show, and the id they have it by.
type Prompted = (String, Box<Dialog>);

// Wheel events can arrive after the menu closed or changed. Navigation can
// only move a live model cursor, never confirm a choice or answer a prompt.
fn model_keys(req: &Value, shown: screen::Shown, prompted: Option<&Prompted>) -> Option<Vec<String>> {
    let d = same_dialog(req, shown, prompted).ok()?;
    if d.kind != "model" {
        return None;
    }
    if req["step"] == "scope" && d.picker.scope {
        return Some(vec!["tab".into()]);
    }
    let step = req["step"].as_i64()?;
    if step == 0 || !(-8..=8).contains(&step) {
        return None;
    }
    Some(vec![if step > 0 { "down" } else { "up" }.into(); step.unsigned_abs() as usize])
}

pub(crate) fn held<G>(lock: TryLockResult<G>) -> Option<G> {
    match lock {
        Ok(g) => Some(g),
        Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// The lock that keeps input and what drives the agent's own picker apart. A change of the model on
/// its way ends first, unless this input is given up meanwhile.
fn past_picker<G>(turn: &Turn, take: impl Fn() -> Option<G>, within: Duration) -> Result<G, String> {
    let end = Instant::now() + within;
    loop {
        if let Some(g) = take() {
            return Ok(g);
        }
        if turn.stopped() {
            return Err(hand::STOPPED.into());
        }
        if Instant::now() > end {
            return Err(switch::BUSY.into());
        }
        std::thread::sleep(LOOK);
    }
}

/// The terminal of an agent that asks.
struct Asking<'a> {
    hand: Hand,
    agent: Agent,
    waiting: &'a Waiting,
    turn: &'a Turn,
}

impl Asking<'_> {
    fn shown(&mut self) -> Result<screen::Shown, String> {
        Ok(screen::read(Some(self.agent), &self.hand.screen()?, self.waiting, false))
    }
}

impl input::Terminal for Asking<'_> {
    fn read(&mut self) -> Result<Option<Dialog>, String> {
        Ok(match self.shown()? {
            screen::Shown::Asked(d) => Some(*d),
            _ => None,
        })
    }
    fn keys(&mut self, keys: &[String]) -> Result<(), String> {
        self.hand.keys(keys)
    }
    fn paste(&mut self, text: &str) -> Result<(), String> {
        self.hand.paste(text)
    }
    fn stopped(&self) -> bool {
        self.turn.stopped()
    }
    fn whole(&mut self, on: bool) {
        self.hand.heed((!on).then_some(self.turn));
    }
    fn patience(&self) -> Duration {
        PATIENCE
    }
    /// Claude Code names the keys of its line under it.
    fn ends(&mut self, text: &str) -> Result<bool, String> {
        let shown = self.hand.screen()?;
        let rows: Vec<&str> = shown.lines().collect();
        let Some(hint) = rows.iter().rposition(|l| l.contains("ctrl+g")) else { return Ok(false) };
        let text = bare(text);
        let end = text.char_indices().rev().nth(60).map_or(0, |(i, _)| i);
        Ok(!text.is_empty() && bare(&rows[hint.saturating_sub(12)..hint].join("\n")).ends_with(&text[end..]))
    }
}

/// What goes back to the person: what had to leave the agent's own line, and the text itself when it
/// didn't go in. One that may still go in is nobody's to send again.
fn handed(done: &Result<(), String>, text: Option<&str>, old: Option<String>) -> Option<String> {
    let text = text.filter(|t| !t.trim().is_empty() && done.as_ref().is_err_and(|e| e != SILENT));
    let parts: Vec<String> = old.into_iter().chain(text.map(str::to_owned)).collect();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

fn answer_in(turn: &Turn, hub: &Hub, t: &str, req: &Value, back: &mut Option<String>) -> Result<(), String> {
    let act = Act::of(&req["act"]).ok_or("That isn't an answer.")?;
    let mut old = None;
    let done = answered(turn, hub, t, req, &act, &mut old);
    let text = if let Act::Text(text) | Act::Note(_, text) = &act { Some(&**text) } else { None };
    *back = handed(&done, text, old);
    done
}

/// Answers the dialog the person saw. `back` is what they had typed in the CLI's own line that had
/// to leave it.
fn answered(turn: &Turn, hub: &Hub, t: &str, req: &Value, act: &Act, back: &mut Option<String>) -> Result<(), String> {
    let s = hub.existing(t).ok_or(GONE)?;
    if *act == Act::Cancel {
        hub.stop_picker(t);
    }
    turn.wait()?;
    // pi opens its line to write in as a page of its own: the chat keeps showing the question.
    let text = if let Act::Text(text) | Act::Note(_, text) = act { Some(text) } else { None };
    let written = text.is_some();
    let _alone = written.then(|| past_picker(turn, || held(s.menu.try_write()), PICKER_CLOSES)).transpose()?;
    let _mine = (!written).then(|| past_picker(turn, || held(s.menu.try_read()), SHOWS)).transpose()?;
    let (Some(agent), waiting) = hub.asked(t) else { return Err(GONE.into()) };
    let mut at = Asking { hand: Hand::in_turn(hub, t, turn)?, agent, waiting: &waiting, turn };
    // Between two of its lists pi's screen shows neither for a moment.
    let mut shown = at.shown()?;
    let end = Instant::now() + input::BETWEEN;
    while matches!(shown, screen::Shown::Nothing) && Instant::now() < end && !turn.stopped() {
        std::thread::sleep(LOOK);
        shown = at.shown()?;
    }
    let d = same_dialog(req, shown, hub.prompted(t).as_ref())?;
    let steps = input::plan(agent, &d, act)?;
    if let [Step::Message(text)] = &steps[..] {
        drop(at);
        return deliver(turn, hub, &s, text, 0, back);
    }
    let sent = {
        let mut sent = s.sent.lock().unwrap_or_else(|e| e.into_inner());
        let before = sent.clone();
        if let Some(text) = text {
            keep(&mut sent, text);
        }
        before
    };
    if *act == Act::Cancel && d.picker.selector.is_some() {
        hub.kept(t);
    }
    let mut left = None;
    let done = input::run(&d, steps, &mut at, &mut left);
    if let (Ok(()), Act::Toggle(i), Form::OneByOne) = (&done, act, d.form) {
        // What it took leaves pstack's list, and a low pane doesn't show which one that was.
        hub.ticked(t, &d, *i);
    }
    if let Act::Pick(i) = act
        && !d.multi
        && d.options[*i].role.is_none()
    {
        // The row it was written in, or the note beside another choice, isn't the answer any more.
        let own = d.options.iter().find(|o| o.role == Some("other")).map(|o| o.desc.clone());
        let note = d.options.iter().find_map(|o| input::note(o).map(str::to_owned));
        let took = input::note(&d.options[*i]).is_some();
        left = left.or(d.typing.clone().or(own).filter(|t| !t.is_empty()).or(note)).filter(|_| !took);
    }
    // What went there from here the chat has itself.
    let again = |old: &str| text.is_some_and(|new| new.contains(old));
    *back = left.filter(|old| ours(agent, old, &sent).is_none() && !again(old));
    done?;
    if written {
        return Ok(());
    }
    if let Act::Pick(i) = act
        && d.picker.selector.is_some()
    {
        // Its cursor goes to the row first: the choice is made once the list has closed.
        let page = |d: &Dialog| (d.form, d.kind, d.q.clone(), d.header.clone());
        let end = Instant::now() + SHOWS;
        while Instant::now() < end {
            match input::unless_stopped(at.shown())? {
                Some(screen::Shown::Asked(now)) if page(&now) == page(&d) => std::thread::sleep(LOOK),
                // Codex goes on to the levels.
                Some(screen::Shown::Asked(now)) if now.picker.selector.is_some() => return Ok(()),
                Some(_) => {
                    hub.chosen(t, &d, *i);
                    return Ok(());
                }
                None => return Ok(()),
            }
        }
        return Ok(());
    }
    // Until its effect shows: the next keys are counted from there. A tick is one once its row has it.
    let row = match act {
        Act::Pick(i) | Act::Toggle(i) if d.multi && d.options[*i].checked.is_some() => Some(*i),
        _ => None,
    };
    let same = |now: &Dialog| match row {
        Some(i) => now.id() == d.id() && now.options[i].checked == d.options[i].checked,
        None => *now == *d,
    };
    let end = Instant::now() + if row.is_some() { input::BETWEEN } else { Duration::from_millis(400) };
    while Instant::now() < end
        && matches!(input::unless_stopped(at.shown())?, Some(screen::Shown::Asked(now)) if same(&now))
    {
        std::thread::sleep(LOOK);
    }
    Ok(())
}

/// The commands whose list is the chat's own picker.
fn opens_picker(text: &str) -> bool {
    matches!(text, "/model" | "/effort" | "/thinking" | "/context")
}

/// What went to the agent from here, to know it again.
fn keep(sent: &mut Vec<String>, text: &str) {
    sent.push(text.to_owned());
    if sent.len() > SENT_KEPT {
        sent.remove(0);
    }
}

/// Keys from the chat view, or as many steps in the model list, for what the person saw: they name the
/// dialog ("prompt") or say that it is a panel. Only Esc, which stops a turn, goes in without a look.
fn press_in(turn: &Turn, hub: &Hub, t: &str, req: &Value) -> Result<Value, String> {
    let stop = stops(req);
    if stop {
        // A list read or a change of the model gives way.
        hub.stop_picker(t);
    }
    turn.wait()?;
    let s = hub.existing(t).ok_or(GONE)?;
    let within = if stop { SHOWS } else { Duration::ZERO };
    let _mine = past_picker(turn, || held(s.menu.try_read()), within)?;
    let mut hand = Hand::in_turn(hub, t, turn)?;
    let keys = req["keys"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned);
    let mut keys: Vec<String> = keys.collect();
    if !stop {
        let (agent, waiting) = hub.asked(t);
        let shown = screen::read(agent, &hand.screen()?, &waiting, false);
        let prompted = hub.prompted(t);
        let picks = matches!(&shown, screen::Shown::Asked(d) if d.picker.selector.is_some());
        let keys = if req["op"] == "navigate" {
            model_keys(req, shown, prompted.as_ref()).map(|k| keys = k)
        } else {
            meant(req, shown, prompted.as_ref()).then_some(())
        };
        if keys.is_none() {
            return Ok(json!({"stale": true}));
        }
        if picks && req["keys"] == json!(["esc"]) {
            hub.kept(t);
        }
    }
    // The screen reader's clock starts with the keys.
    hub.look(t, LOOK_AFTER_KEYS);
    hand.keys(&keys)?;
    // herdr-core answers in order: it has them.
    hand.screen()?;
    Ok(json!({"ok": true}))
}

/// Whether what shows is what these keys are for. Esc leaves whichever panel shows by now.
fn meant(req: &Value, shown: screen::Shown, prompted: Option<&Prompted>) -> bool {
    match (shown, &req["panel"]) {
        (screen::Shown::Panel(p), panel) => {
            let leaves = req["keys"] == json!(["esc"]);
            *panel == true || !panel.is_null() && (leaves || p["id"].is_null() || p["id"] == *panel)
        }
        (screen::Shown::Asked(d), Value::Null) if !d.in_conversation() => {
            same_dialog(req, screen::Shown::Asked(d), prompted).is_ok()
        }
        (_, panel) => panel.is_null() && req["prompt"].is_null(),
    }
}

/// Whether a request ends what the agent is at: it doesn't wait for what was sent before it.
fn stops(req: &Value) -> bool {
    match req["op"].as_str() {
        Some("keys") => req["keys"] == json!(["esc"]) && req["prompt"].is_null() && req["panel"].is_null(),
        Some("answer") => req["act"] == json!({"cancel": true}),
        _ => false,
    }
}

fn bare(s: &str) -> String {
    s.split_whitespace().collect()
}

/// The texts sent from here that `held`, what the agent's input box holds, is made of, "" for the rest
/// of a command the switch typed; None where some of it may be the person's.
fn ours(agent: Agent, held: &str, sent: &[String]) -> Option<String> {
    // The longest that fits: one may begin as another does.
    let starts = |left: &str| {
        let texts = sent.iter().map(|s| (s, bare(s))).filter(|(_, b)| !b.is_empty() && left.starts_with(b));
        texts.map(|(s, b)| (s, b.len())).max_by_key(|(_, n)| *n)
    };
    // A long one is folded: Claude Code's "[Pasted text #5 +66 lines]" counts the breaks, pi's
    // "[paste #5 +67 lines]" the rows; "[paste #5 4800 chars]", and Codex' "[Pasted Content 4800 chars]".
    let folded = |left: &str| {
        let (mark, rest) = left.strip_prefix('[')?.split_once(']')?;
        let mark = ["Pastedtext#", "PastedContent", "paste#"].iter().find_map(|head| mark.strip_prefix(head))?;
        let fits = |s: &&String| {
            let breaks = s.trim_end().matches('\n').count();
            match (mark.split_once('+'), mark.strip_suffix("chars")) {
                (Some((_, n)), _) => n
                    .strip_suffix("lines")
                    .and_then(|n| n.parse::<usize>().ok())
                    .is_some_and(|n| n == breaks || n == breaks + 1),
                (_, Some(n)) => n.ends_with(&s.chars().count().to_string()),
                _ => breaks == 0,
            }
        };
        Some((sent.iter().rev().find(fits)?, left.len() - rest.len()))
    };
    let whole = bare(held);
    if let Some(last) = sent.last().filter(|s| s.starts_with('/')) {
        let (held, last) = (held.trim(), last.trim());
        // agy completes a command, one it doesn't have to one it has, and leaves it there.
        let behind = held.strip_prefix(last).filter(|_| agent == Agent::Agy);
        if behind.is_some_and(|b| b.starts_with(' ') || !b.contains(char::is_whitespace)) {
            return Some(last.to_owned());
        }
        // Codex runs a command from its first letters, and has the others in the box after that.
        if opens_picker(last) && !held.is_empty() && held.len() < last.len() && last.ends_with(held) {
            return Some(String::new());
        }
    }
    let mut left = whole.as_str();
    let mut back: Vec<&str> = Vec::new();
    while !left.is_empty() {
        // agy puts its plan mode's command ahead of each message.
        let bared = left.strip_prefix("/plan").filter(|_| agent == Agent::Agy).unwrap_or(left);
        let plan = left.len() - bared.len();
        let found = starts(left).or_else(|| starts(bared).map(|(s, n)| (s, n + plan))).or_else(|| folded(left));
        let Some((text, n)) = found else {
            // A box too low for all of it shows a part, of one or of several that follow each other.
            return (whole.len() >= 80 || held.trim().lines().count() > 3).then(|| part(&whole, sent)).flatten();
        };
        left = &left[n..];
        back.push(text);
    }
    (!back.is_empty()).then(|| back.join("\n\n"))
}

/// The texts, one after the other, that `shown` is a part of; the last ones where it fits twice.
fn part(shown: &str, sent: &[String]) -> Option<String> {
    let bare: Vec<String> = sent.iter().map(|s| s.split_whitespace().collect()).collect();
    let from = bare.concat().rfind(shown)?;
    let (mut end, mut texts) = (0, Vec::new());
    for (text, bare) in sent.iter().zip(&bare) {
        let start = end;
        end += bare.len();
        if start < from + shown.len() && end > from {
            texts.push(text.as_str());
        }
    }
    Some(texts.join("\n\n"))
}

/// After Stop, or a question that was cancelled: what the agent put back in its input box of what
/// went there from here leaves it again, for the person to have in the composer.
fn take_back(hub: &Hub, t: &str) -> Result<Option<String>, String> {
    let s = hub.existing(t).ok_or(GONE)?;
    let of = |s: &Session| s.sent.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let before = of(&s);
    let (Some(agent), false) = (hub.asked(t).0, before.is_empty()) else { return Ok(None) };
    let mut hand = Hand::on(hub, t)?;
    let queue = hub.queue(t);
    let end = Instant::now() + COMES_BACK;
    let mut seen = None;
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(40));
        let Some(turn) = queue.free() else { continue };
        hand.heed(Some(&turn));
        let Some(_mine) = held(s.menu.try_read()) else { continue };
        let sent = of(&s);
        if sent != before {
            // Another message is on its way in: that one looks at the box itself.
            return Ok(None);
        }
        let Some(shown) = input::unless_stopped(hand.screen())? else { return Ok(None) };
        if hub.waits(t, &shown) {
            continue;
        }
        if let Some(held) = screen::typed(agent, &shown)
            && let Some(own) = ours(agent, &held, &sent)
        {
            // The one just sent may still be drawn there.
            if seen.replace(held.clone()).as_ref() != Some(&held) {
                continue;
            }
            // The person has it even when some of it stays there: the next message clears that.
            let _ = Asking { hand, agent, waiting: &Waiting::default(), turn: &turn }.empty(&held, &own);
            return Ok(Some(own).filter(|own| !own.is_empty()));
        }
    }
    Ok(None)
}

/// A message, or the pictures already in the input box, sent as the person would. `back` is what
/// left the box for it, sent before and put back there by the agent, and the text itself if it didn't go.
fn send_in(
    turn: &Turn,
    hub: &Hub,
    t: &str,
    text: &Value,
    images: u64,
    back: &mut Option<String>,
) -> Result<(), String> {
    let text = text.as_str().unwrap_or("");
    let mut old = None;
    let done = sent(turn, hub, t, text, images, &mut old);
    *back = handed(&done, Some(text), old);
    done
}

fn sent(turn: &Turn, hub: &Hub, t: &str, text: &str, images: u64, old: &mut Option<String>) -> Result<(), String> {
    turn.wait()?;
    let s = hub.existing(t).ok_or(GONE)?;
    let _mine = past_picker(turn, || held(s.menu.try_read()), PICKER_CLOSES)?;
    deliver(turn, hub, &s, text, images, old)
}

/// How far a message got.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Out,
    Pasted,
    Entered,
}

/// A message, until the agent has it or it is out of the agent's box again. A stop goes ahead of that,
/// and what became of the message is looked at behind it.
fn deliver(
    turn: &Turn,
    hub: &Hub,
    s: &Session,
    text: &str,
    images: u64,
    old: &mut Option<String>,
) -> Result<(), String> {
    let t = &*s.terminal;
    let (Some(agent), waiting) = hub.asked(t) else { return Err(GONE.into()) };
    let mark = hub.mark(t);
    let said = || hub.said(t, text, &mark);
    let mut stage = Stage::Out;
    let mut done = Asking { hand: Hand::in_turn(hub, t, turn)?, agent, waiting: &waiting, turn }
        .say(s, text, images, &said, old, &mut stage);
    let mut place = None;
    while let Err(why) = &done
        && stage != Stage::Out
        && why != SILENT
    {
        let stopped = why == hand::STOPPED;
        if stopped && stage == Stage::Entered {
            // The Enter went in ahead of the stop. What the agent leaves in its box, or puts back there
            // whenever it gets to it, is taken from there like any message that was stopped.
            return Ok(());
        }
        if stopped {
            let next = place.as_ref().unwrap_or(turn).behind();
            let wait = next.wait();
            place = Some(next);
            if wait.is_err() {
                continue;
            }
        }
        let turn = place.as_ref().unwrap_or(turn);
        let has = Hand::in_turn(hub, t, turn).and_then(|hand| {
            let mut at = Asking { hand, agent, waiting: &waiting, turn };
            at.withdraw(s, text, &said, stage == Stage::Entered)
        });
        match has {
            Ok(true) => done = Ok(()),
            Ok(false) => break,
            Err(e) if e == hand::STOPPED => done = Err(e),
            // With the agent its box has gone.
            Err(_) if hub.verify_input(t).is_err() => break,
            Err(_) => done = Err(SILENT.into()),
        }
    }
    if done.is_ok() {
        hub.sent(t, text);
        // A command may only print: one that starts a turn shows it.
        if !text.starts_with('/') || images > 0 {
            hub.expect_turn(t);
        }
    }
    done
}

fn name(agent: Agent) -> &'static str {
    match agent {
        Agent::Agy => "Antigravity",
        Agent::Claude => "Claude Code",
        Agent::Codex => "Codex",
        Agent::Pi => "pi",
    }
}

impl Asking<'_> {
    /// What the input box holds, None while it doesn't show. None of a message goes into a dialog or a
    /// panel: there the Enter after the text would choose what it has selected.
    fn typed(&mut self) -> Result<(Option<String>, String), String> {
        let shown = self.hand.screen()?;
        match screen::read(Some(self.agent), &shown, self.waiting, false) {
            // Half of a redraw may read as a screen nothing knows.
            screen::Shown::Panel(p) if p["raw"] == true => Ok((None, shown)),
            screen::Shown::Panel(_) => Err(PANEL_OPEN.into()),
            screen::Shown::Asked(d) if !d.in_conversation() => Err(ASKS.into()),
            _ if self.turn.stopped() => Err(hand::STOPPED.into()),
            _ => Ok((screen::typed(self.agent, &shown), shown)),
        }
    }

    /// The same, None too while something stands in front of the box.
    fn look(&mut self) -> Result<Option<String>, String> {
        match self.typed() {
            Err(e) if e == PANEL_OPEN || e == ASKS => Ok(None),
            held => held.map(|(held, _)| held),
        }
    }

    /// Reads the input box until what it holds is `ok`.
    fn held_until(&mut self, ok: impl Fn(&str) -> bool) -> Result<Option<String>, String> {
        let end = Instant::now() + Duration::from_millis(1200);
        while Instant::now() < end {
            if let Some(now) = self.look()?.filter(|t| ok(t)) {
                return Ok(Some(now));
            }
            std::thread::sleep(LOOK);
        }
        Ok(None)
    }

    /// What the input box, which held `was`, holds once the agent has taken all that was typed before
    /// now. What the CLI suggests in an empty one goes with the "x" that finds out, and is none of it.
    /// `enough` ends the wait: the text is known to have left. None: it takes nothing.
    fn settled(&mut self, was: &str, enough: &dyn Fn() -> bool) -> Result<Option<String>, String> {
        let plain = bare(was);
        let alone = |now: &str| now == "x" && plain != "x";
        let mut other: Option<(String, Instant)> = None;
        let mut asked = Instant::now();
        let seen = input::probe(
            self,
            |at| at,
            |at| {
                if asked.elapsed() > ASKS_AGAIN {
                    asked = Instant::now();
                    if enough() {
                        return Ok(Some("x".to_owned()));
                    }
                }
                let Some(now) = at.look()? else { return Ok(None) };
                let with = bare(&now);
                if alone(&now) || with == format!("{plain}x") || with == format!("x{plain}") {
                    return Ok(Some(now));
                }
                // Another text than what was drawn there when this began, or a part of a long one.
                other = other.take().filter(|(old, _)| *old == now).or(Some((now, Instant::now())));
                let new = |(now, at): &&(String, Instant)| now != was && now.contains('x') && at.elapsed() > STAYS;
                Ok(other.as_ref().filter(new).map(|(now, _)| now.clone()))
            },
        )?;
        let Some(seen) = seen else { return Ok(None) };
        if alone(&seen) {
            return Ok(Some(String::new()));
        }
        self.held_until(|now| now != seen).map(|now| now.or(Some(seen)))
    }

    /// Empties the input box of `own`, which went there from here and is all it holds.
    fn empty(&mut self, held: &str, own: &str) -> Result<(), String> {
        let mut now = held.to_owned();
        // More than once: a box too low for all of it shows the rest as it empties.
        for _ in 0..8 {
            // Codex leaves a command it doesn't know with the cursor before it. Two a line, its text
            // and its break.
            let mut keys = vec!["ctrl+e"];
            keys.extend(vec!["ctrl+u"; 2 * now.lines().count().max(1)]);
            self.hand.keys(&keys)?;
            let next = match self.held_until(|t| t != now)? {
                Some(next) => next,
                None => self.settled(&now, &|| false)?.ok_or(SILENT)?,
            };
            // Claude Code writes a hint in an empty one.
            if next.is_empty() || !own.contains(next.lines().next().unwrap_or("")) {
                return Ok(());
            }
            now = next;
        }
        Err(switch::DRAFT.into())
    }

    /// Leaves the input box empty: a message pasted behind what is there would go out with it. What went
    /// from here and came back (a turn stopped before it began) leaves it, into `back`; what the person
    /// typed there stays, and the message doesn't go.
    fn make_room(&mut self, s: &Session, back: &mut Option<String>) -> Result<(), String> {
        let end = Instant::now() + Duration::from_millis(1200);
        let text = loop {
            if let (Some(text), _) = self.typed()? {
                break text;
            }
            if Instant::now() > end {
                return Err(NO_BOX.into());
            }
            std::thread::sleep(LOOK);
        };
        if text.is_empty() {
            return Ok(());
        }
        // A suggestion goes with the first key, and so has the message before this one, still drawn there.
        let held = self.settled(&text, &|| false)?.ok_or("The agent doesn't answer. Check the terminal.")?;
        if held.is_empty() {
            return Ok(());
        }
        let sent = s.sent.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let own = ours(self.agent, &held, &sent).ok_or(switch::DRAFT)?;
        self.empty(&held, &own)?;
        *back = Some(own).filter(|own| !own.is_empty());
        Ok(())
    }

    /// Whether the text stands in the box, alone or behind something else.
    fn holds(&self, held: &str, text: &str) -> bool {
        let (held_, text_) = (bare(held), bare(text));
        !text_.is_empty() && (held_.ends_with(&text_) || ours(self.agent, held, &[text.to_owned()]).is_some())
    }

    /// `said`: whether the transcript has the message by now.
    fn say(
        &mut self,
        s: &Session,
        text: &str,
        images: u64,
        said: &dyn Fn() -> bool,
        back: &mut Option<String>,
        stage: &mut Stage,
    ) -> Result<(), String> {
        let (_, shown) = self.typed()?;
        if images > 0 && (screen::images(&shown) as u64 != images || screen::working(&shown)) {
            return Err("The attached images changed. Check the terminal before sending.".into());
        }
        if images == 0 {
            self.make_room(s, back)?;
            back.take_if(|b| b.trim() == text.trim());
            keep(&mut s.sent.lock().unwrap_or_else(|e| e.into_inner()), text);
        }
        if !text.is_empty() {
            let before = self.typed()?.0.unwrap_or_default();
            *stage = Stage::Pasted;
            self.hand.paste(text)?;
            let sent = s.sent.lock().unwrap_or_else(|e| e.into_inner()).clone();
            self.pasted(text, images, &before, &sent)?;
        }
        *stage = Stage::Entered;
        self.hand.keys(&["enter"])?;
        self.entered(text, images, &shown, said, stage)
    }

    /// Until the text stands in the box, which held `before`. `sent`: all that went there from here.
    fn pasted(&mut self, text: &str, images: u64, before: &str, sent: &[String]) -> Result<(), String> {
        let own = [text.to_owned()];
        let end = Instant::now() + SHOWS;
        let mut other: Option<(String, Instant)> = None;
        // What the CLI suggests may be this very text.
        let suggested = ours(self.agent, before, &own).is_some();
        loop {
            let mut now = self.typed()?.0.unwrap_or_default();
            let late = suggested || Instant::now() > end;
            if late {
                now = self.settled(&now, &|| false)?.ok_or(SILENT)?;
                if now.is_empty() {
                    return Err("The agent didn't take the message. Check the terminal.".into());
                }
            }
            if ours(self.agent, &now, &own).is_some() {
                return Ok(());
            }
            other = other.take().filter(|(old, _)| *old == now).or(Some((now, Instant::now())));
            // An agent that writes it another way ("[Image #1]" for its path), if it stays so.
            if let Some((now, at)) = &other
                && (late || now != before && !now.is_empty() && at.elapsed() > STAYS)
            {
                // A draft that was drawn late, in front of it, or a stopped message put back over it.
                let joined = images == 0 && (self.holds(now, text) || ours(self.agent, now, sent).is_some());
                return if joined { Err(switch::DRAFT.into()) } else { Ok(()) };
            }
            std::thread::sleep(LOOK);
        }
    }

    /// Until the text has left the box, for the agent.
    fn entered(
        &mut self,
        text: &str,
        images: u64,
        before: &str,
        said: &dyn Fn() -> bool,
        stage: &mut Stage,
    ) -> Result<(), String> {
        let command = text.starts_with('/') && images == 0;
        let word = text.split_whitespace().next().unwrap_or("");
        let refused = |shown: &str| shown.lines().filter(|l| l.contains("nknown command") && l.contains(word)).count();
        let unknown = format!("{} doesn't know {word}.", name(self.agent));
        let sent = [text.to_owned()];
        let (mut gone, mut again) = (false, command);
        let mut end = Instant::now() + if command { COMMAND_TAKEN } else { SHOWS };
        loop {
            let shown = self.hand.screen()?;
            let mut free = matches!(self.reads(&shown), screen::Shown::Nothing);
            free |= !self.waiting.asks.is_empty();
            let held = screen::typed(self.agent, &shown).unwrap_or_default();
            let still = ours(self.agent, &held, &sent).is_some();
            if command && refused(&shown) > refused(before) {
                *stage = Stage::Pasted;
                return Err(unknown);
            }
            if !free || !still && !command {
                return Ok(());
            }
            if !still && !gone {
                (gone, end) = (true, Instant::now() + COMMAND_OPENS);
            }
            if Instant::now() > end {
                if gone || text.is_empty() {
                    return Ok(());
                }
                // agy's list of completions takes the first one.
                if std::mem::take(&mut again) && held.trim() == text.trim() {
                    self.hand.keys(&["enter"])?;
                    end = Instant::now() + COMMAND_TAKEN;
                    continue;
                }
                let held = self.settled(&held, said)?.ok_or(SILENT)?;
                if ours(self.agent, &held, &sent).is_none() {
                    return Ok(());
                }
                if command {
                    *stage = Stage::Pasted;
                    return Err(unknown);
                }
                return Err("The agent left the message in its input box. Check the terminal.".into());
            }
            std::thread::sleep(LOOK);
        }
    }

    fn reads(&self, shown: &str) -> screen::Shown {
        screen::read(Some(self.agent), shown, self.waiting, false)
    }

    /// Whether the agent has a message that was given up. If it hasn't, the text leaves its box, and the
    /// ones known here: it must neither go in later nor come back once more.
    fn withdraw(&mut self, s: &Session, text: &str, said: &dyn Fn() -> bool, entered: bool) -> Result<bool, String> {
        let Some(mut held) = self.held_until(|_| true)? else {
            // Something else has taken the place of the box, by the Enter or before it.
            return if entered { Ok(true) } else { Err(SILENT.into()) };
        };
        if !entered {
            held = self.settled(&held, &|| false)?.ok_or(SILENT)?;
        }
        if !self.holds(&held, text) {
            return Ok(entered);
        }
        if ours(self.agent, &held, &[text.to_owned()]).is_some() {
            self.empty(&held, text)?;
        } else {
            // The draft in front of it stays.
            self.hand.erase(text.chars().count())?;
            self.held_until(|now| now != held)?.ok_or(SILENT)?;
        }
        let end = Instant::now() + WRITES;
        while entered && Instant::now() < end {
            if said() {
                return Ok(true);
            }
            std::thread::sleep(ASKS_AGAIN);
        }
        let mut sent = s.sent.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = sent.iter().rposition(|t| t == text) {
            sent.remove(i);
        }
        Ok(false)
    }
}

/// Tells a view how its message or answer ended, within `SHOWS`: by then either that is known, or that it
/// isn't yet, and an event says it later. `work` gives the reply.
fn settles(client: &Client, terminal: &str, id: &Value, work: impl FnOnce() -> Value + Send + 'static) {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let (done, end) = channel();
    std::thread::spawn(move || done.send(work()));
    let failed = || json!({"error": SILENT});
    let mut v = match end.recv_timeout(SHOWS) {
        Ok(v) => v,
        Err(RecvTimeoutError::Disconnected) => failed(),
        Err(RecvTimeoutError::Timeout) => {
            let n = COUNT.fetch_add(1, Ordering::Relaxed);
            client.send(&json!({"id": id, "unknown": n}));
            let mut v = end.recv().unwrap_or_else(|_| failed());
            let sent = v.as_object_mut().and_then(|v| v.remove("ok")).is_some();
            (v["ev"], v["terminal"], v["unknown"], v["sent"]) =
                (json!("settled"), json!(terminal), json!(n), json!(sent));
            client.send(&v);
            return;
        }
    };
    v["id"] = id.clone();
    client.send(&v);
}

/// What a request that failed is answered with. One that something on the screen is in the way of says
/// what, and the views show that at once.
fn failed(hub: &Hub, t: &str, e: String) -> Value {
    let mut v = json!({"error": e});
    if e == ASKS {
        v["open"] = json!("question");
    } else if [PANEL_OPEN, NO_BOX, switch::DRAFT].contains(&&*e) {
        hub.show_screen(t);
        if e != switch::DRAFT {
            v["open"] = json!("panel");
        }
    }
    v
}

type Job = Box<dyn FnOnce() + Send>;

/// What reads folders, or another machine, for one connection: one at a time and in order, off the
/// thread that takes Stop, answers and messages.
struct Aside {
    jobs: std::sync::mpsc::Sender<Job>,
    left: Arc<AtomicBool>,
    worker: std::thread::JoinHandle<()>,
}

impl Aside {
    fn new() -> Aside {
        let (jobs, work) = channel::<Job>();
        let left = Arc::new(AtomicBool::new(false));
        let gone = left.clone();
        let worker =
            std::thread::spawn(move || work.iter().take_while(|_| !gone.load(Ordering::Relaxed)).for_each(|job| job()));
        Aside { jobs, left, worker }
    }

    fn give(&self, job: impl FnOnce() + Send + 'static) -> Result<(), String> {
        self.jobs.send(Box::new(job)).map_err(|_| "the connection's reader ended".into())
    }

    /// The one it is at ends first.
    fn end(self) {
        self.left.store(true, Ordering::Relaxed);
        drop(self.jobs);
        let _ = self.worker.join();
    }
}

fn serve_client(s: &Server, client: &Arc<Client>, reader: &mut BufReader<TcpStream>) -> Result<(), String> {
    let aside = Aside::new();
    let done = requests(s, client, reader, &aside);
    aside.end();
    done
}

fn requests(s: &Server, client: &Arc<Client>, reader: &mut BufReader<TcpStream>, aside: &Aside) -> Result<(), String> {
    let hub = &s.hub;
    let newest = Arc::new(AtomicU64::new(0));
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
            "watch" | "files" | "commands" | "skills" | "attachments" => {
                let (hub, client, newest) = (hub.clone(), client.clone(), newest.clone());
                let n = if req["op"] == "files" { newest.fetch_add(1, Ordering::Relaxed) + 1 } else { 0 };
                aside.give(move || {
                    let mut v = match req["op"].as_str().unwrap_or("") {
                        "watch" => {
                            let t = req["terminal"].as_str().unwrap_or("");
                            if !t.is_empty() {
                                let hint = req["program"].as_str().and_then(Agent::from_program);
                                return hub.watch(&client, t, hint, &id);
                            }
                            hub.unwatch(&client);
                            json!({"state": null})
                        }
                        "files" if newest.load(Ordering::Relaxed) > n => json!({"stale": true}),
                        "files" => match hub.files(&client, req["q"].as_str().unwrap_or("")) {
                            loading if loading.is_object() => loading,
                            items => json!({"items": items}),
                        },
                        "commands" => json!({"items": hub.commands(&client)}),
                        "skills" => {
                            let items = match input_target(&req, hub.terminal_of(&client)) {
                                Ok(_) => hub.codex_skills(&client),
                                Err(_) => Vec::new(),
                            };
                            json!({"items": items})
                        }
                        _ => {
                            let count = input_target(&req, hub.terminal_of(&client)).and_then(|t| attached(&hub, &t));
                            count.map_or_else(|e| json!({"error": e}), |n| json!({"count": n}))
                        }
                    };
                    v["id"] = id;
                    client.send(&v);
                })?;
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
            "keys" | "navigate" | "answer" | "send" | "choices" | "switch" | "back" => {
                let t = match input_target(&req, hub.terminal_of(client)) {
                    Ok(t) => t,
                    Err(e) => {
                        // A message, or an answer in one's own words, isn't lost with it.
                        let text = req["text"].as_str().or(req["act"]["text"].as_str());
                        let mut v = json!({"error": e});
                        if let Some(text) = text {
                            v["back"] = json!(text);
                        }
                        reply(v);
                        continue;
                    }
                };
                let says = matches!(req["op"].as_str(), Some("answer" | "send"));
                // In the order they were read here; the model's have the picker to themselves.
                let turn = (says || matches!(req["op"].as_str(), Some("keys" | "navigate")))
                    .then(|| hub.queue(&t).join(stops(&req)));
                if says {
                    hub.look(&t, LOOK_WHILE_SENDING);
                }
                let (hub, client, id) = (hub.clone(), client.clone(), id.clone());
                std::thread::spawn(move || {
                    let sent = req["op"] == "send";
                    let work = {
                        let (hub, t) = (hub.clone(), t.clone());
                        move || typed_in(&hub, &t, &req, turn)
                    };
                    if says {
                        settles(&client, &t, &id, work);
                        // It answered: the close look it had while it waited ends as one after keys.
                        hub.look_only(&t, LOOK_AFTER_KEYS);
                    } else {
                        let mut v = work();
                        v["id"] = id;
                        client.send(&v);
                    }
                    if sent {
                        hub.rebind_later(&t, 1200);
                    }
                });
            }
            "tool" => {
                let at = |key: &str| req[key].as_u64().map_or(usize::MAX, |n| n as usize);
                let whole = input_target(&req, hub.terminal_of(client)).and_then(|t| {
                    hub.tool(&t, at("i"), at("n"))
                        .ok_or_else(|| "That call isn't in this conversation any more.".into())
                });
                reply(whole.unwrap_or_else(|e| json!({"error": e})));
            }
            other => reply(json!({"error": format!("unknown op {other:?}")})),
        }
    }
    Ok(())
}

/// How many pictures the input box holds.
fn attached(hub: &Hub, t: &str) -> Result<usize, String> {
    hub.verify_input(t)?;
    let view = hub.rpc("terminal.read", json!({"terminal": t, "lines": 0}))?;
    let text = view["text"].as_str().unwrap_or("");
    if hub.waits(t, text) || screen::working(text) {
        return Err("Wait for the agent's input box before attaching an image.".into());
    }
    Ok(screen::images(text))
}

/// Does what a view wants typed into an agent, and says how that went.
fn typed_in(hub: &Hub, t: &str, req: &Value, turn: Option<Turn>) -> Value {
    let ok = |()| json!({"ok": true});
    let mut back = None;
    let done = match (req["op"].as_str(), &turn) {
        (Some("keys" | "navigate"), Some(turn)) => press_in(turn, hub, t, req),
        (Some("answer"), Some(turn)) => answer_in(turn, hub, t, req, &mut back).map(ok),
        (Some("send"), Some(turn)) => {
            let images = req["images"].as_u64().unwrap_or(0);
            match req["text"].as_str().filter(|s| images == 0 && opens_picker(s)) {
                Some(command) => {
                    let done = turn.wait().and_then(|()| switch::command(hub, t, command));
                    back = handed(&done, Some(command), None);
                    done.map(ok)
                }
                None => send_in(turn, hub, t, &req["text"], images, &mut back).map(ok),
            }
        }
        (Some("choices"), _) => switch::choices(hub, t),
        (Some("switch"), _) => switch::switch(hub, t, req),
        _ => take_back(hub, t).map(|text| json!({"text": text})),
    };
    drop(turn);
    let mut v = done.unwrap_or_else(|e| failed(hub, t, e));
    if let Some(back) = back {
        v["back"] = json!(back);
    }
    v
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

#[cfg(test)]
pub(crate) fn answer(hub: &Hub, t: &str, req: &Value, back: &mut Option<String>) -> Result<(), String> {
    answer_in(&hub.queue(t).join(false), hub, t, req, back)
}

#[cfg(test)]
pub(crate) fn press(hub: &Hub, t: &str, req: &Value) -> Result<Value, String> {
    press_in(&hub.queue(t).join(false), hub, t, req)
}

#[cfg(test)]
pub(crate) fn send(hub: &Hub, t: &str, text: &Value, images: u64, back: &mut Option<String>) -> Result<(), String> {
    send_in(&hub.queue(t).join(false), hub, t, text, images, back)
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
        assert!(opens_picker("/model") && opens_picker("/thinking"));
        assert!(!opens_picker("/model\n") && !opens_picker("/effort high"));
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
        let rule = "────────────────";
        let s = "\nScope: all | scoped\ntab scope (all/scoped)\n\n>\n\n→ ✓ Alpha\n    Beta\n\n  Enter to select · Ctrl+S to set as default · Escape to cancel\n";
        let s = &format!("{rule}{s}{rule}\n~/proj");
        let live = |s: &str| screen::live(Some(Agent::Pi), s, &chat::Waiting::default(), false).0;
        let req = |step: Value| json!({"prompt": live(s), "step": step});
        let model_keys = |req: &Value, s: &str| {
            model_keys(req, screen::read(Some(Agent::Pi), s, &chat::Waiting::default(), false), None)
        };
        assert_eq!(model_keys(&req(json!(1)), s), Some(vec!["down".to_owned()]));
        assert_eq!(model_keys(&req(json!("scope")), s), Some(vec!["tab".to_owned()]));
        for invalid in [json!(0), json!(-9), json!("enter"), json!("s")] {
            assert_eq!(model_keys(&req(invalid), s), None);
        }
        let other = "Allow editing?\n❯ 1. Yes\n  2. No\nEnter to confirm · Esc to cancel";
        assert_eq!(model_keys(&req(json!(1)), &s.replace("Beta", "Gamma")), None);
        assert_eq!(model_keys(&json!({"prompt": live(other), "step": 1}), other), None);
        assert_eq!(model_keys(&req(json!(1)), ""), None);
    }

    #[test]
    fn answers_cannot_land_on_a_new_question_or_other_choices() {
        let screen =
            "  Allow editing report.md?\n\n› 1. Allow once\n  2. Deny\n\n  Press enter to confirm or esc to cancel";
        let read = |s: &str| screen::read(Some(Agent::Codex), s, &chat::Waiting::default(), false);
        let req = json!({"prompt": screen::live(Some(Agent::Codex), screen, &chat::Waiting::default(), false).0});
        // The cursor may have moved: the keys are for where it is now.
        let moved = screen.replace("› 1", "  1").replace("  2", "› 2");
        for (s, at) in [(screen, 0), (&*moved, 1)] {
            assert_eq!(same_dialog(&req, read(s), None).unwrap().sel, Some(at));
        }
        for other in [screen.replace("report", "other"), screen.replace("Deny", "Allow always"), "done".into()] {
            assert!(same_dialog(&req, read(&other), None).is_err());
        }
    }

    /// Bug: opening the line of a long question cut a row more of it, and the answer was refused.
    #[test]
    fn a_question_cut_otherwise_is_the_one_that_was_asked() {
        let cut = |q: &str| Dialog {
            kind: "question",
            q: q.into(),
            options: vec![screen::dialog::Opt { label: "A".into(), ..Default::default() }],
            cut: Some(screen::dialog::Cut::Unknown),
            ..Dialog::default()
        };
        let sent = (cut("in the end which one?").id(), Box::new(cut("in the end which one?")));
        let req = json!({"prompt": {"id": sent.0}});
        let now = |q: &str| screen::Shown::Asked(Box::new(cut(q)));
        assert!(same_dialog(&req, now("which one?"), None).is_err());
        assert!(same_dialog(&req, now("which one?"), Some(&sent)).is_ok());
        assert!(same_dialog(&req, now("another?"), Some(&sent)).is_err());
        assert!(same_dialog(&json!({"prompt": {"id": "older"}}), now("which one?"), Some(&sent)).is_err());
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

    /// Bug: Stop waited for as long as "@" read a large folder.
    #[cfg(unix)]
    #[test]
    fn what_reads_a_folder_holds_up_nothing_else() {
        let (dir, server, listener) = server("aside");
        // The walk opens it, and waits there until somebody writes.
        let fifo = dir.join(".gitignore");
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        let port = listener.local_addr().unwrap().port();
        let token = server.token.clone();
        std::thread::spawn(move || accept(&server, &listener));
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        for v in [
            json!({"hello": PROTOCOL, "token": token}),
            json!({"id": 1, "op": "files", "q": "a"}),
            json!({"id": 2, "op": "files", "q": "ab"}),
            json!({"id": 3, "op": "files", "q": "abc"}),
            json!({"id": 4, "op": "keys", "terminal": "t1", "keys": ["esc"]}),
        ] {
            writeln!(stream, "{v}").unwrap();
        }
        let mut said = || {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        };
        assert_eq!(said()["hello"], PROTOCOL);
        let writes = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            // Neither end waits for the other once both are open.
            fs::OpenOptions::new().read(true).write(true).open(fifo).map(drop)
        });
        let mut order = Vec::new();
        let mut stale = Vec::new();
        for _ in 0..4 {
            let v = said();
            stale.extend((v["stale"] == true).then(|| v["id"].clone()));
            order.push(v["id"].clone());
        }
        let _ = writes.join();
        let at = |id: u64| order.iter().position(|v| *v == id).unwrap();
        assert!(at(4) < at(3), "{order:?}");
        assert!(stale.contains(&json!(2)) && !stale.contains(&json!(3)), "{stale:?}");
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

/// What is typed into an agent: tests/ask.pl stands in for it.
#[cfg(all(test, unix))]
mod typing {
    use super::*;
    use crate::hub::props::{Scratch, tui};

    macro_rules! shot {
        ($name:literal) => {
            include_str!(concat!("../tests/screens/claude/", $name, "-100.txt"))
        };
    }
    const RED: &str = shot!("single-short");
    const APPROVAL: &str = shot!("approval-shell");
    const DOWN: &str = "\u{1b}[B";

    /// The question of single-short with its cursor on a row; the fourth is the line for one's own words.
    fn color(row: usize) -> String {
        let s = RED.replace("❯ 1.", "  1.");
        let s = s.replace("    4. Type something else", "    4. {line}");
        let hint = if row == 4 { "enter to submit · ctrl+g to edit in Vim" } else { "enter to select" };
        s.replace(&format!("  {row}. "), &format!("❯ {row}. ")).replace("enter to select", hint)
    }

    /// Down to that line; Enter there ends the question.
    fn question() -> Value {
        let mut screens = json!({
            "approval": {"text": APPROVAL, "keys": {"\r": "done", "1": "done"}},
            "done": {"text": box_of("{line}"), "line": 1},
        });
        for row in 1..=4 {
            let next =
                if row < 4 { json!({DOWN: format!("{}", row + 1), "\r": "done"}) } else { json!({"\r": "done"}) };
            screens[row.to_string()] =
                json!({"text": color(row), "empty": "Type something else", "line": i32::from(row == 4), "keys": next});
        }
        screens
    }

    fn box_of(line: &str) -> String {
        shot!("box-start").replace("Try \"how do I log an error?\"", line)
    }

    fn agent(
        what: &str,
        at: &str,
        typed: &str,
        screens: &Value,
    ) -> (Scratch, Arc<Hub>, impl Fn() -> Vec<Value> + use<>) {
        agent_of("claude", what, at, typed, screens)
    }

    fn agent_of(
        which: &str,
        what: &str,
        at: &str,
        typed: &str,
        screens: &Value,
    ) -> (Scratch, Arc<Hub>, impl Fn() -> Vec<Value> + use<>) {
        let dir = Scratch::new(what);
        let hub = tui(&dir.0, &format!("agent={which}"));
        let hc = dir.0.join("hc");
        fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ask.pl"), &hc).unwrap();
        fs::set_permissions(&hc, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let set = json!({"agent": which, "at": at, "typed": typed, "screens": screens});
        fs::write(dir.0.join("hc.set"), set.to_string()).unwrap();
        let log = dir.0.join("hc.log");
        let lines = move || fs::read_to_string(&log).unwrap_or_default();
        (dir, hub, move || lines().lines().map(|l| serde_json::from_str(l).unwrap()).collect())
    }

    fn setting(dir: &Scratch, key: &str, value: Value) {
        let path = dir.0.join("hc.set");
        let mut set: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        set[key] = value;
        fs::write(path, set.to_string()).unwrap();
    }

    /// What the agent's line holds, once it has taken what was typed.
    fn line_of(dir: &Scratch) -> String {
        std::thread::sleep(Duration::from_millis(100));
        let state = fs::read_to_string(dir.0.join("hc.state")).unwrap();
        serde_json::from_str::<Value>(&state).unwrap()["line"].as_str().unwrap().to_owned()
    }

    /// The lines that went in with an Enter.
    fn entered(log: &[Value]) -> Vec<&str> {
        log.iter().filter(|l| l[1] == "\r").map(|l| l[2].as_str().unwrap()).collect()
    }

    fn free_box() -> Value {
        json!({"box": {"text": box_of("{line}"), "line": 1, "keys": {"\r": "box"}}})
    }

    /// Bug: Codex leaves a command it doesn't know in its box, its cursor before it. ctrl+u cleared
    /// nothing there, and no message went in any more.
    #[test]
    fn a_command_the_agent_does_not_know_leaves_its_box() {
        let bar = "• Unrecognized\n\n› {line}\n\n  gpt-6 medium · /tmp";
        let kept = json!({
            "box": {"text": bar, "line": 1, "keys": {"\r": "kept"}},
            "kept": {"text": bar, "line": 1, "keeps": 1, "front": 1, "keys": {"\r": "kept"}},
        });
        let (dir, hub, log) = agent_of("codex", "unknown", "box", "", &kept);
        for command in ["/approvals", "/bogus x"] {
            let mut back = None;
            let e = send(&hub, "t1", &json!(command), 0, &mut back).unwrap_err();
            assert!(e.starts_with("Codex doesn't know /"), "{e}");
            assert_eq!((back.as_deref(), &*line_of(&dir)), (Some(command), ""));
        }
        let mut back = None;
        setting(&dir, "screens", json!({"box": kept["box"], "kept": {"text": bar, "line": 1, "keys": {"\r": "box"}}}));
        send(&hub, "t1", &json!("hello"), 0, &mut back).unwrap();
        assert_eq!((back, *entered(&log()).last().unwrap()), (None, "hello"));
    }

    /// Bug: Claude Code suggests an earlier message in its empty box. It was taken for that message, and
    /// no other went in any more.
    #[test]
    fn a_suggestion_is_no_draft_whatever_it_says() {
        let mut screens = free_box();
        screens["box"]["empty"] = json!("ask vlong");
        let (_dir, hub, log) = agent("suggests", "box", "", &screens);
        hub.existing("t1").unwrap().sent.lock().unwrap().push("ask vlong".into());
        for text in ["hello", "ask vlong", "again"] {
            let mut back = None;
            assert_eq!((send(&hub, "t1", &json!(text), 0, &mut back), back), (Ok(()), None), "{text}");
        }
        assert_eq!(entered(&log()), ["hello", "ask vlong", "again"]);
    }

    /// Bug: a message the agent took after more than 2 s was said to have failed. It was offered again,
    /// and went in twice or together with the next.
    #[test]
    fn a_message_taken_late_is_sent_and_only_once() {
        for (name, late) in [("late-enter", json!({"\r": 2300})), ("late-paste", json!({"paste": 2300}))] {
            let (dir, hub, log) = agent(name, "box", "", &free_box());
            setting(&dir, "late", late);
            let mut back = None;
            assert_eq!((send(&hub, "t1", &json!("first"), 0, &mut back), back), (Ok(()), None), "{name}");
            setting(&dir, "late", json!({}));
            send(&hub, "t1", &json!("second"), 0, &mut None).unwrap();
            assert_eq!(entered(&log()), ["first", "second"], "{name}");
        }
    }

    /// Bug: a draft drawn late, as the agent starts, had the message behind it.
    #[test]
    fn a_message_never_joins_a_draft_that_shows_late() {
        let mut screens = free_box();
        screens["box"]["pasted"] = json!("draft");
        screens["draft"] = json!({"text": box_of("my own draft{line}"), "line": 1});
        let (dir, hub, log) = agent("joins", "box", "", &screens);
        let mut back = None;
        assert_eq!(send(&hub, "t1", &json!("hello"), 0, &mut back), Err(switch::DRAFT.into()));
        assert_eq!((back.as_deref(), &*line_of(&dir), entered(&log()).len()), (Some("hello"), "", 0));
    }

    /// Bug: Stop right after a message left an "x" in the box, or gave the text back twice.
    #[test]
    fn stop_leaves_the_box_as_it_was_and_the_text_comes_back_once() {
        for (n, held) in ["", "my own draft"].iter().enumerate() {
            for ms in [0, 15, 40, 80, 130, 200, 300] {
                let (dir, hub, log) = agent(&format!("stop-{n}-{ms}"), "box", held, &free_box());
                setting(&dir, "late", json!({"x": 40, "paste": 40}));
                let queue = hub.queue("t1");
                let message = queue.join(false);
                let mut back = None;
                let done = std::thread::scope(|s| {
                    let back = &mut back;
                    let sent = s.spawn(|| {
                        let message = message;
                        send_in(&message, &hub, "t1", &json!("hello"), 0, back)
                    });
                    std::thread::sleep(Duration::from_millis(ms));
                    press_in(&queue.join(true), &hub, "t1", &json!({"op": "keys", "keys": ["esc"]})).unwrap();
                    sent.join().unwrap()
                });
                let again = take_back(&hub, "t1").unwrap();
                let went = entered(&log()).len();
                assert_eq!(done.is_ok(), went == 1, "{ms}: {done:?}");
                assert_eq!((back.as_deref(), again), (done.is_err().then_some("hello"), None), "{ms}: {done:?}");
                assert_eq!(line_of(&dir), *held, "{ms}: {done:?}");
            }
        }
    }

    /// Bug: Claude Code puts a stopped message back in its box when it gets to it, over what is typed there
    /// by then. The chat waited 30 s for its "x", said the message wasn't sent, and took a letter off it.
    #[test]
    fn a_stopped_message_is_put_back_over_whatever_stands_in_the_box() {
        let screens = |ms: u64| {
            let mut screens = free_box();
            screens["box"]["keys"]["\r"] = json!("turn");
            screens["turn"] = json!({"text": box_of("{line}"), "line": 1, "restores": ms, "keys": {"\r": "turn"}});
            screens
        };
        for ms in [1, 60, 400] {
            let (dir, hub, log) = agent(&format!("restores-{ms}"), "box", "", &screens(ms));
            setting(&dir, "late", json!({"\r": 100}));
            let queue = hub.queue("t1");
            let message = queue.join(false);
            let at = Instant::now();
            let (done, back) = std::thread::scope(|s| {
                let sent = s.spawn(|| {
                    let (message, mut back) = (message, None);
                    (send_in(&message, &hub, "t1", &json!("Reply with no"), 0, &mut back), back)
                });
                while !fs::read_to_string(dir.0.join("hc.state")).unwrap_or_default().contains("\\r") {
                    std::thread::sleep(LOOK);
                }
                press_in(&queue.join(true), &hub, "t1", &json!({"op": "keys", "keys": ["esc"]})).unwrap();
                sent.join().unwrap()
            });
            assert!(at.elapsed() < SHOWS, "{:?}", at.elapsed());
            assert_eq!((done, back), (Ok(()), None), "{ms}");
            assert_eq!(take_back(&hub, "t1").unwrap().as_deref(), Some("Reply with no"), "{ms}");
            assert_eq!((entered(&log()).len(), &*line_of(&dir)), (1, ""), "{ms}");
        }
        // Over the next one: that one must not go out as the old one again.
        let (dir, hub, log) = agent("restores-late", "box", "", &screens(150));
        setting(&dir, "late", json!({"paste": 100}));
        send(&hub, "t1", &json!("old one"), 0, &mut None).unwrap();
        press(&hub, "t1", &json!({"op": "keys", "keys": ["esc"]})).unwrap();
        let mut back = None;
        let done = send(&hub, "t1", &json!("new one"), 0, &mut back);
        let went = entered(&log()).iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(done.is_ok(), went == ["old one", "new one"], "{done:?} {went:?}");
        assert!(done.is_ok() || went == ["old one"] && back.as_deref() == Some("new one"), "{done:?} {went:?}");
    }

    /// Bug: an answer longer than the terminal pushed its question off the screen, and was given up.
    #[test]
    fn an_answer_longer_than_the_terminal_goes_in() {
        let text = (1..=45).map(|i| format!("line {i} of my own words")).collect::<Vec<_>>().join("\n");
        let mut screens = question();
        screens["4"]["pasted"] = json!("long");
        let shown = text.lines().skip(20).map(|l| format!("     {l}\n")).collect::<String>();
        screens["long"] = json!({"text": format!("{shown}\n  enter to submit · ctrl+g to edit in Vim"), "line": 1, "keys": {"\r": "done"}});
        let (_dir, hub, log) = agent("own-long", "1", "", &screens);
        let mut back = None;
        assert_eq!(answer(&hub, "t1", &act(RED, json!({"text": text})), &mut back), Ok(()));
        assert_eq!((back, entered(&log())), (None, vec![&*text]));
    }

    /// Bug: agy's list of completions took the Enter, and the command stayed in the box for good.
    #[test]
    fn a_command_goes_in_past_the_list_that_completes_it() {
        let screens = json!({
            "box": {"text": box_of("{line}"), "line": 1, "keys": {"\r": "listed"}},
            "listed": {"text": box_of("{line}"), "line": 1, "keeps": 1, "keys": {"\r": "done"}},
            "done": {"text": box_of("{line}"), "line": 1},
        });
        let (dir, hub, log) = agent("completes", "box", "", &screens);
        send(&hub, "t1", &json!("/help"), 0, &mut None).unwrap();
        assert_eq!((entered(&log()), &*line_of(&dir)), (vec!["/help", "/help"], ""));
    }

    /// Within 2 s a view hears how it ended, or that it isn't known yet and later how it did.
    #[test]
    fn a_view_hears_that_an_end_is_not_known_yet_and_then_the_end() {
        let (client, mut from) = crate::hub::props::viewer();
        let mut next = || {
            let mut line = String::new();
            from.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        };
        settles(&client, "t1", &json!(7), || json!({"ok": true, "back": "old"}));
        assert_eq!(next(), json!({"id": 7, "ok": true, "back": "old"}));
        let work = || {
            std::thread::sleep(SHOWS + Duration::from_millis(200));
            json!({"error": "no", "back": "hello"})
        };
        let at = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| settles(&client, "t1", &json!(8), work));
            let first = next();
            assert!(at.elapsed() < SHOWS + Duration::from_millis(150), "{:?}", at.elapsed());
            assert_eq!(first["id"], 8);
            let end = json!({"ev": "settled", "terminal": "t1", "unknown": first["unknown"], "sent": false,
                             "error": "no", "back": "hello"});
            assert!(first["unknown"].is_u64());
            assert_eq!(next(), end);
        });
    }

    fn act(text: &str, act: Value) -> Value {
        let prompt = screen::live(Some(Agent::Claude), text, &Waiting::default(), false).0;
        assert!(prompt["id"].is_string(), "{text}");
        json!({"op": "answer", "prompt": prompt, "act": act})
    }

    fn pasted(text: &str) -> String {
        format!("\u{1b}[200~{text}\u{1b}[201~")
    }

    /// herdr-core holds what terminal.keys and terminal.send are given while the person types, and
    /// types it into whatever shows seconds later, with no way to call it back: neither is used.
    #[test]
    fn an_answer_in_one_s_own_words_goes_into_its_question() {
        let (_dir, hub, log) = agent("own", "1", "", &question());
        let mut back = None;
        answer(&hub, "t1", &act(RED, json!({"text": "Teal"})), &mut back).unwrap();
        let expected = json!([
            ["1", DOWN, ""],
            ["2", DOWN, ""],
            ["3", DOWN, ""],
            ["4", pasted("Teal"), "Teal"],
            ["4", "\r", "Teal"]
        ]);
        assert_eq!((json!(log()), back), (expected, None));
    }

    /// Bug: the text and its Enter went into the approval that had come up, and approved a command.
    #[test]
    fn an_answer_never_reaches_what_came_up_after_its_question() {
        let mut screens = question();
        screens["4"]["pasted"] = json!("approval");
        let (_dir, hub, log) = agent("own-late", "1", "", &screens);
        let req = act(RED, json!({"text": "Teal"}));
        assert_eq!(answer(&hub, "t1", &req, &mut None), Err(input::GONE.into()));
        assert_eq!(log().last(), Some(&json!(["approval", pasted("Teal"), ""])), "and no Enter");
        // Asked again for the question that has gone, not one byte is typed.
        assert_eq!(answer(&hub, "t1", &req, &mut None), Err(input::GONE.into()));
        assert_eq!(log().len(), 4);
        // Nor does what was sent as a message.
        assert_eq!(send(&hub, "t1", &json!("Teal"), 0, &mut None), Err(ASKS.into()));
        assert_eq!(log().len(), 4);
    }

    /// Bug: text typed in the terminal for the same question was overwritten without a word.
    #[test]
    fn what_stood_in_the_line_comes_back_unless_it_was_sent_from_here() {
        let own = act(RED, json!({"text": "Teal"}));
        let given = |what: &str, held: &str, req: &Value, sent: Option<&str>| {
            let (_dir, hub, _) = agent(what, "4", held, &question());
            hub.existing("t1").unwrap().sent.lock().unwrap().extend(sent.map(str::to_owned));
            let mut back = None;
            answer(&hub, "t1", req, &mut back).unwrap();
            back
        };
        assert_eq!(given("held", "Olive", &own, None).as_deref(), Some("Olive"));
        assert_eq!(given("held-sent", "Olive", &own, Some("Olive")), None);
        assert_eq!(given("held-same", "Te", &act(RED, json!({"text": "Teal"})), None), None);
    }

    #[test]
    fn answers_are_typed_in_the_order_they_were_given() {
        let before = shot!("multi-before");
        let first = before.replace("1. [ ]", "1. [✔]");
        // The first tick shows late: the second waits for it.
        let screens = json!({
            "a": {"text": before, "keys": {"1": "b", "2": "wrong"}},
            "b": {"text": before, "reads": [5, "c"]},
            "c": {"text": first, "keys": {"2": "d"}},
            "d": {"text": first.replace("2. [ ]", "2. [✔]")},
            "wrong": {"text": before},
        });
        let (_dir, hub, log) = agent("order", "a", "", &screens);
        let queue = hub.queue("t1");
        let (first, second) = (queue.join(false), queue.join(false));
        let tick = |turn: &Turn, i: usize| {
            answer_in(turn, &hub, "t1", &act(before, json!({"toggle": i})), &mut None).unwrap();
        };
        std::thread::scope(|s| {
            s.spawn(|| {
                let second = second;
                tick(&second, 1);
            });
            std::thread::sleep(Duration::from_millis(50));
            tick(&first, 0);
            drop(first);
        });
        assert_eq!(json!(log()), json!([["a", "1", ""], ["c", "2", ""]]));
    }

    /// Bug: a message sent right after "/theme" was lost in the menu, or chose something there.
    #[test]
    fn a_message_after_a_command_sees_what_the_command_opened() {
        let screens = json!({
            "box": {"text": box_of("{line}"), "line": 1, "keys": {"\r": "opens"}},
            "opens": {"text": box_of(""), "reads": [4, "menu"]},
            "menu": {"text": shot!("menu-theme")},
        });
        let (_dir, hub, log) = agent("command", "box", "", &screens);
        send(&hub, "t1", &json!("/theme"), 0, &mut None).unwrap();
        assert_eq!(send(&hub, "t1", &json!("hello"), 0, &mut None), Err(ASKS.into()));
        assert_eq!(log().last(), Some(&json!(["box", "\r", "/theme"])));
    }

    #[test]
    fn a_message_the_agent_keeps_in_its_box_is_not_said_to_be_sent() {
        let screens = json!({"box": {"text": box_of("{line}"), "line": 1}});
        let (dir, hub, _) = agent("kept", "box", "", &screens);
        let mut back = None;
        let e = send(&hub, "t1", &json!("hello"), 0, &mut back).unwrap_err();
        assert!(e.contains("left the message"), "{e}");
        assert_eq!((back.as_deref(), &*line_of(&dir)), (Some("hello"), ""), "it must not go in later");
    }

    /// What the box already holds of pictures goes out with the text, and with no others.
    #[test]
    fn a_message_goes_out_with_the_pictures_it_was_written_for() {
        let screens = json!({
            "box": {"text": box_of("[Image #1] {line}"), "line": 1, "keys": {"\r": "sent"}},
            "sent": {"text": box_of("")},
        });
        let (_dir, hub, log) = agent("images", "box", "", &screens);
        assert!(send(&hub, "t1", &json!("look"), 2, &mut None).is_err());
        assert!(log().is_empty());
        send(&hub, "t1", &json!("look"), 1, &mut None).unwrap();
        assert_eq!(json!(log()), json!([["box", pasted("look"), "look"], ["box", "\r", "look"]]));
    }

    /// Bug: Stop waited behind an answer or a message that didn't go in.
    #[test]
    fn stop_ends_a_message_on_its_way() {
        let (dir, hub, log) = agent("stop", "box", "", &free_box());
        setting(&dir, "late", json!({"paste": 1500}));
        let queue = hub.queue("t1");
        let message = queue.join(false);
        std::thread::scope(|s| {
            let sent = s.spawn(|| {
                let message = message;
                send_in(&message, &hub, "t1", &json!("hello"), 0, &mut None)
            });
            while !fs::read_to_string(dir.0.join("hc.state")).unwrap_or_default().contains("200~hello") {
                std::thread::sleep(LOOK);
            }
            let at = Instant::now();
            let esc = json!({"op": "keys", "keys": ["esc"]});
            assert!(stops(&esc));
            assert_eq!(press_in(&queue.join(true), &hub, "t1", &esc), Ok(json!({"ok": true})));
            assert!(at.elapsed() < SHOWS, "{:?}", at.elapsed());
            assert_eq!(sent.join().unwrap(), Err(hand::STOPPED.into()));
        });
        let typed: Vec<Value> = log().iter().map(|l| l[1].clone()).collect();
        assert_eq!(typed[..2], [json!(pasted("hello")), json!("\u{1b}")], "nothing before it");
        assert_eq!((entered(&log()).len(), &*line_of(&dir)), (0, ""));
    }

    /// Bug: Stop waited for as long as a connection to herdr-core that did nothing any more, for ever
    /// when a text was longer than what goes into a pipe nobody reads.
    #[test]
    fn stop_waits_for_no_connection_that_hangs() {
        let long = "a row of a long text\n".repeat(20_000);
        for (hangs, text) in [(json!([1, false]), "hello"), (json!([3, false]), "hello"), (json!([2, true]), &*long)] {
            let mut screens = json!({"box": {"text": box_of("{line}"), "line": 1}});
            screens["box"]["empty"] = json!("");
            let (dir, hub, log) = agent("hangs", "box", "", &screens);
            let mut set: Value = serde_json::from_str(&fs::read_to_string(dir.0.join("hc.set")).unwrap()).unwrap();
            set["hangs"] = hangs.clone();
            fs::write(dir.0.join("hc.set"), set.to_string()).unwrap();
            let queue = hub.queue("t1");
            let message = queue.join(false);
            std::thread::scope(|s| {
                let sent = s.spawn(|| {
                    let message = message;
                    send_in(&message, &hub, "t1", &json!(text), 0, &mut None)
                });
                while !dir.0.join("hc.hung").exists() && !sent.is_finished() {
                    std::thread::sleep(LOOK);
                }
                let at = Instant::now();
                let esc = json!({"op": "keys", "keys": ["esc"]});
                assert_eq!(press_in(&queue.join(true), &hub, "t1", &esc), Ok(json!({"ok": true})), "{hangs}");
                assert!(at.elapsed() < SHOWS, "{hangs}: {:?}", at.elapsed());
                assert_eq!(sent.join().unwrap(), Err(hand::STOPPED.into()), "{hangs}");
            });
            let typed: Vec<Value> = log().iter().map(|l| l[1].clone()).filter(|k| k != &pasted(text)).collect();
            assert_eq!(typed[0], "\u{1b}", "{hangs}");
            assert_eq!((entered(&log()).len(), &*line_of(&dir)), (0, ""), "{hangs}");
        }
    }

    /// Keys pressed in the chat are for the dialog or the panel that shows there.
    #[test]
    fn keys_are_for_what_the_person_saw() {
        let read = |s: &str| screen::read(Some(Agent::Claude), s, &Waiting::default(), false);
        let meant = |req: &Value, shown| meant(req, shown, None);
        let id = act(RED, json!({"pick": 0}))["prompt"]["id"].clone();
        let (seen, bare) = (json!({"keys": ["1"], "prompt": {"id": id}}), json!({"keys": ["1"]}));
        assert!(meant(&seen, read(RED)) && !meant(&bare, read(RED)));
        assert!(!meant(&seen, read(APPROVAL)) && !meant(&bare, read(APPROVAL)));
        assert!(!meant(&seen, read(&box_of(""))) && meant(&bare, read(&box_of(""))));
        let panel = |id: &str| screen::Shown::Panel(json!({"id": id, "lines": [], "hint": ""}));
        for (named, fits) in [(json!("a"), true), (json!(true), true), (json!("b"), false), (Value::Null, false)] {
            assert_eq!(meant(&json!({"keys": ["tab"], "panel": named}), panel("a")), fits, "{named}");
        }
        assert!(!meant(&json!({"keys": ["tab"], "panel": true}), read(APPROVAL)));
        // The way out works whatever the panel shows by now.
        assert!(meant(&json!({"keys": ["esc"], "panel": "b"}), panel("a")));
        assert!(!meant(&json!({"keys": ["esc"], "panel": "b"}), read(APPROVAL)));
    }

    /// Bug: a long message that came back folded or cut wasn't known again, and locked the chat.
    #[test]
    fn a_long_text_is_known_again_folded_or_in_part() {
        let rows =
            |name: &str, n: usize| (1..=n).map(|i| format!("{name} row {i} of it")).collect::<Vec<_>>().join("\n");
        let sent = [rows("a", 5), rows("b", 67), "short".into(), rows("c", 6)];
        let of = |agent, held: &str| ours(agent, held, &sent);
        assert_eq!(of(Agent::Claude, "[Pasted text #5 +66 lines]").as_ref(), Some(&sent[1]));
        let both = of(Agent::Claude, "[Pasted text #5 +66 lines]\nshort");
        assert_eq!(both, Some(format!("{}\n\nshort", sent[1])));
        assert_eq!(of(Agent::Claude, "[Pasted text #6 +9 lines]"), None);
        // pi shows the last rows of all that were queued.
        let queued = format!("{}\n\nshort\n\n{}", sent[1], sent[3]);
        let low = queued.lines().rev().take(11).collect::<Vec<_>>();
        let low = low.into_iter().rev().collect::<Vec<_>>().join("\n");
        assert_eq!(of(Agent::Pi, &low), Some(queued));
        assert_eq!(of(Agent::Pi, &format!("{low} and more")), None, "the person's own words are in it");
        // So do the others.
        let of = |agent, held: &str| ours(agent, held, &[rows("a", 5), "x".repeat(4800)]);
        assert_eq!(of(Agent::Codex, "[Pasted Content 4800 chars]").map(|s| s.len()), Some(4800));
        assert_eq!(of(Agent::Pi, "[paste #1 4800 chars]").map(|s| s.len()), Some(4800));
        assert_eq!(of(Agent::Pi, "[paste #2 +5 lines]"), Some(rows("a", 5)));
        assert_eq!(of(Agent::Codex, "[Pasted Content 1200 chars]"), None);
        // What is left of a command that Codex ran from its first letters.
        assert_eq!(ours(Agent::Codex, "del", &["/model".into()]).as_deref(), Some(""));
        assert_eq!(ours(Agent::Codex, "model it", &["/model".into()]), None);
        assert_eq!(ours(Agent::Codex, "r", &["/clear".into()]), None);
        // agy completes a command.
        assert_eq!(ours(Agent::Agy, "/skills reload", &["/skills".into()]).as_deref(), Some("/skills"));
        assert_eq!(ours(Agent::Agy, "/modle", &["/mod".into()]).as_deref(), Some("/mod"));
        assert_eq!(ours(Agent::Agy, "/modle now", &["/mod".into()]), None);
    }
}
