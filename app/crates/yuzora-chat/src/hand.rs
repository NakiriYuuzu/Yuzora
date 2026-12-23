//! What the chat types into an agent's terminal, and in which order.
//!
//! herdr-core's own terminal.send and terminal.keys wait while the person types in that terminal, a
//! send for up to a minute, keys for 3 s, and then type into whatever shows by then: words meant for a
//! question would approve a command. Held keys can't even be called back. A viewer's input is written
//! at once, so nothing here is still on its way when the look at the screen that allowed it is over.

use crate::hc::{Bin, LATE};
use crate::hub::Hub;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long herdr-core may take to start talking, and to answer.
const OPENS: Duration = Duration::from_secs(5);
const ANSWERS: Duration = Duration::from_secs(2);
/// Between two keys, as herdr-core's own: Esc and a key right behind it are Alt with that key.
const APART: Duration = Duration::from_millis(32);
/// Claude Code takes any key within 50 ms of an Esc for one with Alt, whoever types it.
const ALONE: Duration = Duration::from_millis(100);
/// How soon a wait sees that it was given up.
const HEEDS: Duration = Duration::from_millis(10);
const KEPT: usize = 2;
const CLOSED: &str = "hc connect closed";

const DATA: u8 = 0;
const CLOSE: u8 = 2;
/// Input that isn't the person's typing: it holds up nobody's messages.
const AUTOMATIC_INPUT: u8 = 6;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// (channel, kind, payload)
type Frame = (u32, u8, Vec<u8>);

/// `hc connect`, framed: requests on channel 0, each terminal's bytes on a channel of its own.
struct Wire {
    child: Child,
    /// Written on a thread: a pipe nobody reads any more holds up whoever fills it.
    input: Sender<Vec<u8>>,
    frames: Receiver<Frame>,
    next: u64,
    /// Whose turn it is used in: nothing is waited for once that is given up.
    turn: Option<Heed>,
}

impl Wire {
    fn open(bin: &Bin, turn: Option<Heed>) -> Result<Wire, String> {
        let mut child = bin
            .command()
            .arg("connect")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("can't start {}: {e}", bin.display()))?;
        let mut pipe = child.stdin.take().ok_or("no stdin")?;
        let output = child.stdout.take().ok_or("no stdout")?;
        let (tx, frames) = channel();
        std::thread::spawn(move || {
            let _ = read_frames(BufReader::new(output), &tx);
        });
        let (input, typed) = channel::<Vec<u8>>();
        std::thread::spawn(move || {
            while typed.recv().is_ok_and(|out| pipe.write_all(&out).and_then(|()| pipe.flush()).is_ok()) {}
        });
        let mut wire = Wire { child, input, frames, next: 0, turn };
        let hello = json!({"jsonrpc": "2.0", "id": 0, "method": "hello", "params": {"framed": true}});
        wire.send(format!("{hello}\n").into_bytes())?;
        let (_, _, said) = wire.frame(Instant::now() + OPENS)?;
        let said: Value = serde_json::from_slice(&said).map_err(|e| format!("hc connect sent {e}"))?;
        if said["result"]["framed"] != true {
            return Err("herdr-core is too old for answers from the chat. Update it.".into());
        }
        Ok(wire)
    }

    fn frame(&mut self, by: Instant) -> Result<Frame, String> {
        loop {
            if self.turn.as_ref().is_some_and(Heed::stopped) {
                return Err(STOPPED.into());
            }
            let left = by.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("{LATE}. Check the terminal."));
            }
            match self.frames.recv_timeout(left.min(HEEDS)) {
                Ok(frame) => return Ok(frame),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(CLOSED.into()),
            }
        }
    }

    fn send(&self, out: Vec<u8>) -> Result<(), String> {
        self.input.send(out).map_err(|_| CLOSED.into())
    }

    fn write(&mut self, channel: u32, kind: u8, payload: &[u8]) -> Result<(), String> {
        let mut out = channel.to_le_bytes().to_vec();
        out.push(kind);
        out.extend((payload.len() as u32).to_le_bytes());
        out.extend(payload);
        self.send(out)
    }

    /// One request and its answer; `other` gets the frames of the terminal in between.
    fn call(&mut self, method: &str, params: &Value, mut other: impl FnMut(Frame)) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        let ask = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.write(0, DATA, ask.to_string().as_bytes())?;
        let by = Instant::now() + ANSWERS;
        loop {
            let frame = self.frame(by)?;
            if frame.0 != 0 {
                other(frame);
                continue;
            }
            let mut said: Value = serde_json::from_slice(&frame.2).map_err(|e| format!("hc connect sent {e}"))?;
            if said["id"] != id {
                continue;
            }
            return match said.get("error") {
                Some(e) => Err(e["message"].as_str().unwrap_or("hc error").to_owned()),
                None => Ok(said["result"].take()),
            };
        }
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The answer to hello is a line, and what follows is frames. Ends with the connection.
fn read_frames(mut from: impl BufRead, to: &Sender<Frame>) -> Option<()> {
    let mut hello = Vec::new();
    from.read_until(b'\n', &mut hello).ok()?;
    to.send((0, DATA, hello)).ok()?;
    loop {
        let mut head = [0; 9];
        from.read_exact(&mut head).ok()?;
        let [a, b, c, d, kind, e, f, g, h] = head;
        let mut payload = Vec::new();
        let len = u32::from_le_bytes([e, f, g, h]);
        from.by_ref().take(len.into()).read_to_end(&mut payload).ok().filter(|&n| n == len as usize)?;
        to.send((u32::from_le_bytes([a, b, c, d]), kind, payload)).ok()?;
    }
}

/// Connections that wait for the next input: starting one takes longer than what goes over it.
static KEEP: Mutex<Vec<(String, Wire)>> = Mutex::new(Vec::new());

/// Types into one terminal, and reads its screen.
pub struct Hand {
    bin: String,
    wire: Option<Wire>,
    terminal: String,
    channel: u32,
    kind: u8,
    /// The program takes a paste as one (bracketed paste), as far as it has said.
    pastes: Option<bool>,
}

impl Hand {
    /// On the terminal, whose agent is still the one the chat shows.
    pub fn on(hub: &Hub, terminal: &str) -> Result<Hand, String> {
        Hand::with(hub, terminal, None)
    }

    /// The same, but whatever it waits for ends with an error as soon as the turn is given up.
    pub fn in_turn(hub: &Hub, terminal: &str, turn: &Turn) -> Result<Hand, String> {
        Hand::with(hub, terminal, Some(turn.0.clone()))
    }

    /// None: it goes on when the turn is given up.
    pub fn heed(&mut self, turn: Option<&Turn>) {
        if let Some(wire) = &mut self.wire {
            wire.turn = turn.map(|t| t.0.clone());
        }
    }

    fn with(hub: &Hub, terminal: &str, turn: Option<Heed>) -> Result<Hand, String> {
        let bin = hub.hc.display().to_string();
        let hand = |wire| Hand {
            bin: bin.clone(),
            wire: Some(wire),
            terminal: terminal.to_owned(),
            channel: 0,
            kind: DATA,
            pastes: None,
        };
        let kept = {
            let mut kept = lock(&KEEP);
            kept.iter().position(|(b, _)| *b == bin).map(|i| kept.swap_remove(i).1)
        };
        if let Some(mut wire) = kept {
            wire.turn.clone_from(&turn);
            let mut hand = hand(wire);
            match hand.attach(hub) {
                // Its hc has gone since.
                Err(e) if e == CLOSED => {}
                r => return r.map(|()| hand),
            }
        }
        let mut hand = hand(Wire::open(&hub.hc, turn)?);
        hand.attach(hub)?;
        Ok(hand)
    }

    /// At the size it has, and as one that is back: the program isn't resized for it.
    fn attach(&mut self, hub: &Hub) -> Result<(), String> {
        let info = self.call("terminal.get", json!({}))?;
        hub.verify(&self.terminal, &info)?;
        let to = self.call("terminal.attach", json!({"cols": info["cols"], "rows": info["rows"], "resumed": true}))?;
        self.channel = to["channel"].as_u64().ok_or("The terminal can't be typed in from here.")? as u32;
        // Older cores know one kind of input.
        self.kind = if to["automatic_input"] == true { AUTOMATIC_INPUT } else { DATA };
        Ok(())
    }

    fn wire(&mut self) -> Result<&mut Wire, String> {
        self.wire.as_mut().ok_or_else(|| CLOSED.into())
    }

    pub fn call(&mut self, method: &str, mut params: Value) -> Result<Value, String> {
        params["terminal"] = json!(self.terminal);
        let mut pastes = self.pastes;
        let r = self.wire()?.call(method, &params, |(_, kind, bytes)| {
            if kind == DATA {
                pastes = says(&bytes).or(pastes);
            }
        });
        self.pastes = pastes;
        if r.as_ref().is_err_and(|e| e.starts_with("hc connect") || e == STOPPED) {
            self.wire = None;
        }
        r
    }

    pub fn screen(&mut self) -> Result<String, String> {
        let mut shown = self.call("terminal.read", json!({"lines": 0}))?;
        Ok(match shown["text"].take() {
            Value::String(text) => text,
            _ => String::new(),
        })
    }

    fn put(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (channel, kind) = (self.channel, self.kind);
        self.wire()?.write(channel, kind, bytes)
    }

    pub fn keys<S: AsRef<str>>(&mut self, keys: &[S]) -> Result<(), String> {
        let bytes = |k: &S| encode(k.as_ref()).ok_or_else(|| format!("No such key: {}", k.as_ref()));
        for (i, bytes) in keys.iter().map(bytes).collect::<Result<Vec<_>, _>>()?.iter().enumerate() {
            if i > 0 {
                std::thread::sleep(APART);
            }
            self.put(bytes)?;
            if bytes == b"\x1b" {
                std::thread::sleep(ALONE);
            }
        }
        Ok(())
    }

    /// Takes the last `n` characters back.
    pub fn erase(&mut self, n: usize) -> Result<(), String> {
        self.put(&vec![0x7f; n])
    }

    /// Text, whole, without the Enter.
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        let by = Instant::now() + ANSWERS;
        while self.pastes.is_none() && Instant::now() < by {
            // The first thing a viewer is sent is the state of the terminal.
            self.screen()?;
        }
        let text: String = text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
        let text = if self.pastes == Some(true) { format!("\x1b[200~{text}\x1b[201~") } else { text };
        self.put(text.as_bytes())
    }
}

/// Lets go of the terminal and keeps the connection, once what was typed has gone through it.
impl Drop for Hand {
    fn drop(&mut self) {
        let done = self.put_away().is_ok();
        let Some(mut wire) = self.wire.take().filter(|_| done) else { return };
        wire.turn = None;
        let mut kept = lock(&KEEP);
        if kept.len() < KEPT {
            kept.push((std::mem::take(&mut self.bin), wire));
        }
    }
}

impl Hand {
    fn put_away(&mut self) -> Result<(), String> {
        let channel = self.channel;
        self.wire()?.write(channel, CLOSE, &[])?;
        self.call("terminal.get", json!({})).map(drop)
    }
}

/// Whether what a terminal was sent turns bracketed paste on or off, at last.
fn says(bytes: &[u8]) -> Option<bool> {
    let at = |s: &[u8]| bytes.windows(s.len()).rposition(|w| w == s);
    let (on, off) = (at(b"\x1b[?2004h"), at(b"\x1b[?2004l"));
    (on.is_some() || off.is_some()).then_some(on > off)
}

/// A key by herdr-core's name for it, or one character as it is, as a terminal without any of the
/// newer keyboard modes sends it: the agents take that in every mode.
fn encode(key: &str) -> Option<Vec<u8>> {
    let mut one = key.chars();
    if let (Some(c), None) = (one.next(), one.next()) {
        return (!c.is_control()).then(|| c.to_string().into_bytes());
    }
    let key = key.to_lowercase();
    let (mut name, mut shift, mut alt, mut ctrl) = (&*key, false, false, false);
    while let Some((head, rest)) = name.split_once('+').filter(|(_, rest)| !rest.is_empty()) {
        match head {
            "shift" => shift = true,
            "alt" => alt = true,
            "ctrl" => ctrl = true,
            _ => return None,
        }
        name = rest;
    }
    let held = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let letter = |c: char| match held {
        1 => format!("\x1b[{c}"),
        _ => format!("\x1b[1;{held}{c}"),
    };
    let tilde = |n: u8| match held {
        1 => format!("\x1b[{n}~"),
        _ => format!("\x1b[{n};{held}~"),
    };
    let plain = |s: &str| if alt { format!("\x1b{s}") } else { s.to_owned() };
    let mut chars = name.chars();
    let text = match (name, chars.next(), chars.next()) {
        ("enter" | "return", ..) if shift || ctrl => format!("\x1b[27;{held};13~"),
        ("enter" | "return", ..) => plain("\r"),
        ("esc" | "escape", ..) => plain("\x1b"),
        ("tab", ..) if shift => letter('Z').replace("1;2", ""),
        ("tab", ..) => plain("\t"),
        ("space", ..) => plain(if ctrl { "\0" } else { " " }),
        ("backspace", ..) => plain(if ctrl { "\x08" } else { "\x7f" }),
        ("up", ..) => letter('A'),
        ("down", ..) => letter('B'),
        ("right", ..) => letter('C'),
        ("left", ..) => letter('D'),
        ("home", ..) => letter('H'),
        ("end", ..) => letter('F'),
        ("insert", ..) => tilde(2),
        ("delete", ..) => tilde(3),
        ("pageup" | "pgup", ..) => tilde(5),
        ("pagedown" | "pgdn", ..) => tilde(6),
        (_, Some(c), None) if ctrl => {
            let code = match c {
                '/' => 0x1f,
                'a'..='z' | '[' | ']' | '\\' | '^' | '_' => c as u8 & 0x1f,
                _ => return None,
            };
            plain(&char::from(code).to_string())
        }
        (_, Some(c), None) if shift => plain(&c.to_uppercase().to_string()),
        (_, Some(c), None) => plain(&c.to_string()),
        (_, Some('f'), Some(_)) => match name[1..].parse().ok()? {
            n @ 1..=4_u8 if held == 1 => format!("\x1bO{}", char::from(b'O' + n)),
            n @ 1..=4 => letter(char::from(b'O' + n)),
            n @ 5..=12 => tilde([15, 17, 18, 19, 20, 21, 23, 24][n as usize - 5]),
            _ => return None,
        },
        _ => return None,
    };
    Some(text.into_bytes())
}

/// One input at a time for each terminal, in the order the chat sent them.
#[derive(Default)]
pub struct Queue {
    line: Mutex<Line>,
    moved: Condvar,
}

#[derive(Default)]
struct Line {
    next: u64,
    waiting: VecDeque<u64>,
    /// What came before this one is given up.
    stopped: u64,
}

/// A place in a terminal's queue; dropped, the next has its turn.
pub struct Turn(Heed);

/// Which place that is, for what has to end with it.
#[derive(Clone)]
struct Heed {
    queue: Arc<Queue>,
    n: u64,
}

pub const STOPPED: &str = "Stopped before it was sent.";

impl Queue {
    /// A place at its end. With `first` (Stop, or a question cancelled) everything before it is
    /// given up.
    pub fn join(self: &Arc<Queue>, first: bool) -> Turn {
        let mut line = lock(&self.line);
        line.next += 1;
        let n = line.next;
        line.waiting.push_back(n);
        if first {
            line.stopped = n;
            self.moved.notify_all();
        }
        Turn(Heed { queue: self.clone(), n })
    }

    /// A turn at once, if nobody has one or waits for one.
    pub fn free(self: &Arc<Queue>) -> Option<Turn> {
        let mut line = lock(&self.line);
        if !line.waiting.is_empty() {
            return None;
        }
        line.next += 1;
        let n = line.next;
        line.waiting.push_back(n);
        Some(Turn(Heed { queue: self.clone(), n }))
    }
}

impl Heed {
    fn stopped(&self) -> bool {
        self.n < lock(&self.queue.line).stopped
    }
}

impl Turn {
    /// Whether it was given up since.
    pub fn stopped(&self) -> bool {
        self.0.stopped()
    }

    /// A place right behind the stop that gave this one up, for what is left to do here: it lets the
    /// stop go first, and comes before whatever was sent after it.
    pub fn behind(&self) -> Turn {
        let Heed { queue, n: own } = &self.0;
        let mut line = lock(&queue.line);
        line.next += 1;
        let (n, stop) = (line.next, line.stopped);
        let at = line.waiting.iter().position(|&n| n == stop).map_or(0, |i| i + 1);
        line.waiting.insert(at, n);
        line.waiting.retain(|n| n != own);
        queue.moved.notify_all();
        Turn(Heed { queue: queue.clone(), n })
    }

    pub fn wait(&self) -> Result<(), String> {
        let Heed { queue, n } = &self.0;
        let mut line = lock(&queue.line);
        loop {
            if *n < line.stopped {
                return Err(STOPPED.into());
            }
            if line.waiting.front() == Some(n) {
                return Ok(());
            }
            line = queue.moved.wait(line).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        lock(&self.0.queue.line).waiting.retain(|&n| n != self.0.n);
        self.0.queue.moved.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes hc 0.1.23 writes for terminal.keys.
    #[test]
    fn keys_are_the_bytes_herdr_core_sends_for_them() {
        for (key, bytes) in [
            ("up", "\x1b[A"),
            ("enter", "\r"),
            ("Enter", "\r"),
            ("esc", "\x1b"),
            ("tab", "\t"),
            ("shift+tab", "\x1b[Z"),
            ("space", " "),
            ("backspace", "\x7f"),
            ("ctrl+u", "\x15"),
            ("alt+v", "\x1bv"),
            ("f2", "\x1bOQ"),
            ("f5", "\x1b[15~"),
            ("f12", "\x1b[24~"),
            ("pageup", "\x1b[5~"),
            ("home", "\x1b[H"),
            ("ctrl+home", "\x1b[1;5H"),
            ("delete", "\x1b[3~"),
            ("ctrl+up", "\x1b[1;5A"),
            ("alt+up", "\x1b[1;3A"),
            ("shift+enter", "\x1b[27;2;13~"),
            ("alt+enter", "\x1b\r"),
            ("ctrl+/", "\x1f"),
            ("ctrl+]", "\x1d"),
            ("shift+a", "A"),
            ("ctrl+space", "\0"),
            ("ctrl+alt+a", "\x1b\x01"),
            ("shift+f2", "\x1b[1;2Q"),
            ("ctrl+backspace", "\x08"),
            // As they are, which terminal.keys doesn't take.
            ("+", "+"),
            ("A", "A"),
            ("中", "中"),
        ] {
            assert_eq!(encode(key).map(|b| String::from_utf8(b).unwrap()).as_deref(), Some(bytes), "{key}");
        }
        for key in ["", "ab", "super+a", "ctrl+1", "f13", "f0", "\x1b"] {
            assert_eq!(encode(key), None, "{key:?}");
        }
    }

    #[test]
    fn a_terminal_says_whether_it_takes_a_paste() {
        assert_eq!(says(b"\x1b[?2004l\x1b[2J\x1b[?2004hready"), Some(true));
        assert_eq!(says(b"\x1b[?2004h bye \x1b[?2004l"), Some(false));
        assert_eq!(says(b"ready"), None);
    }

    #[test]
    fn inputs_go_in_order_and_stop_gives_up_what_came_before_it() {
        let q = Arc::new(Queue::default());
        let (a, b, c) = (q.join(false), q.join(false), q.join(false));
        a.wait().unwrap();
        assert!(q.free().is_none() && !a.stopped());
        let order = Arc::new(Mutex::new(Vec::new()));
        // The later one waits first.
        let later = {
            let order = order.clone();
            std::thread::spawn(move || {
                c.wait().unwrap();
                order.lock().unwrap().push('c');
            })
        };
        let sooner = {
            let order = order.clone();
            std::thread::spawn(move || {
                b.wait().unwrap();
                order.lock().unwrap().push('b');
            })
        };
        drop(a);
        sooner.join().unwrap();
        later.join().unwrap();
        assert_eq!(*order.lock().unwrap(), ['b', 'c']);

        let (running, queued) = (q.join(false), q.join(false));
        running.wait().unwrap();
        let stop = q.join(true);
        assert!(running.stopped() && !stop.stopped(), "the one at work sees it");
        assert_eq!(queued.wait(), Err(STOPPED.into()));
        // What the stopped one has to clear away comes before what is sent after the stop.
        let later = q.join(false);
        let rest = running.behind();
        drop((running, queued));
        stop.wait().unwrap();
        assert_eq!(lock(&q.line).waiting, [stop.0.n, rest.0.n, later.0.n]);
        drop(stop);
        rest.wait().unwrap();
        drop((rest, later));
        assert!(q.free().is_some());
    }
}
