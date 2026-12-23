//! herdr-core over `hc connect`: one long-lived connection for requests, another
//! for events. Nothing is spawned per request.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// How long herdr-core may take to answer.
const ANSWERS: Duration = Duration::from_secs(15);
/// What the error of a call that ran out of time starts with. It may have been carried out.
pub const LATE: &str = "hc connect didn't answer";

/// Whether a call failed because herdr-core has no such terminal (any more).
pub fn gone(error: &str) -> bool {
    error.starts_with("no terminal ")
}

/// How hc is started: from a path, or, inside the app, with the app's own
/// command, which runs the core in WSL or natively and opens no console window.
#[derive(Clone)]
pub struct Bin {
    path: PathBuf,
    app: Option<fn() -> Command>,
}

impl Bin {
    pub fn at(path: PathBuf) -> Bin {
        Bin { path, app: None }
    }

    pub fn app(command: fn() -> Command) -> Bin {
        Bin { path: PathBuf::from("hc"), app: Some(command) }
    }

    pub fn display(&self) -> std::path::Display<'_> {
        self.path.display()
    }

    pub(crate) fn command(&self) -> Command {
        match self.app {
            Some(app) => app(),
            None => Command::new(&self.path),
        }
    }
}

/// The hc to use: $HC_BIN, hc on PATH, then ~/.local/bin/hc.
pub fn find() -> PathBuf {
    if let Some(a) = std::env::var("HC_BIN").ok().filter(|s| !s.is_empty()) {
        return PathBuf::from(a);
    }
    let exe = format!("hc{}", std::env::consts::EXE_SUFFIX);
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let c = dir.join(&exe);
            if c.is_file() {
                return c;
            }
        }
    }
    let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default());
    let local = home.join(".local").join("bin").join(&exe);
    // Where herdr-core's Windows installer puts it.
    let installed = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs").join("herdr-core").join(&exe));
    match installed {
        Some(p) if cfg!(windows) && !local.is_file() && p.is_file() => p,
        _ => local,
    }
}

pub struct Conn {
    child: Child,
    input: ChildStdin,
    output: Receiver<String>,
    next: u64,
}

impl Conn {
    pub fn open(bin: &Bin) -> Result<Conn, String> {
        let mut child = bin
            .command()
            .arg("connect")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("can't start {}: {e}", bin.display()))?;
        let input = child.stdin.take().ok_or("no stdin")?;
        let stdout = BufReader::new(child.stdout.take().ok_or("no stdout")?);
        // A pipe can't be read with a time limit: a thread reads it, until the child closes it.
        let (lines, output) = channel();
        std::thread::spawn(move || {
            for line in stdout.lines().map_while(Result::ok) {
                if lines.send(line).is_err() {
                    return;
                }
            }
        });
        Ok(Conn { child, input, output, next: 0 })
    }

    pub fn write(&mut self, method: &str, params: Value) -> Result<u64, String> {
        self.next += 1;
        let line = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params}).to_string();
        writeln!(self.input, "{line}").and_then(|_| self.input.flush()).map_err(|e| format!("hc connect: {e}"))?;
        Ok(self.next)
    }

    pub fn read(&mut self) -> Result<Value, String> {
        parse(&self.output.recv().map_err(|_| "hc connect closed")?)
    }

    /// One request and its answer; notifications in between are dropped.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let limit = match method {
            "machine.exec" => ANSWERS + Duration::from_secs(params["timeout"].as_u64().unwrap_or(60)),
            _ => ANSWERS,
        };
        self.call_within(method, params, limit)
    }

    fn call_within(&mut self, method: &str, params: Value, limit: Duration) -> Result<Value, String> {
        let end = Instant::now() + limit;
        let id = self.write(method, params)?;
        loop {
            let line = match self.output.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(line) => line,
                Err(RecvTimeoutError::Disconnected) => return Err("hc connect closed".into()),
                Err(RecvTimeoutError::Timeout) => {
                    // What answers after all isn't taken for the next call's.
                    let _ = self.child.kill();
                    return Err(format!("{LATE} ({method}). Check the terminal."));
                }
            };
            let v = parse(&line)?;
            if v["id"] != id {
                continue;
            }
            if let Some(e) = v.get("error") {
                return Err(e["message"].as_str().unwrap_or("hc error").to_string());
            }
            return Ok(v["result"].clone());
        }
    }
}

fn parse(line: &str) -> Result<Value, String> {
    serde_json::from_str(line).map_err(|e| format!("hc connect sent {e}"))
}

impl Drop for Conn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Follows every terminal's facts: on_snapshot gets the terminal list (again after
/// a reconnect or a "missed"), on_event each change. Reconnects while the core restarts.
pub fn follow(bin: Bin, on_snapshot: impl Fn(&[Value]), on_event: impl Fn(&str, &str, &Value)) -> ! {
    loop {
        if let Ok(mut c) = Conn::open(&bin)
            && let Ok(id) = c.write("events.subscribe", json!({}))
        {
            while let Ok(v) = c.read() {
                if v["id"] == id {
                    on_snapshot(v["result"]["terminals"].as_array().map_or(&[][..], |a| a.as_slice()));
                    continue;
                }
                let p = &v["params"];
                match v["method"].as_str() {
                    Some("event") => {
                        on_event(p["terminal"].as_str().unwrap_or(""), p["type"].as_str().unwrap_or(""), &p["data"])
                    }
                    Some("missed") => on_snapshot(p["terminals"].as_array().map_or(&[][..], |a| a.as_slice())),
                    _ => {}
                }
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Bug: a call herdr-core never answered held its caller, and that terminal's chat, for good.
    #[test]
    fn a_call_that_is_never_answered_ends() {
        let dir = std::env::temp_dir().join(format!("yzc-hc-late-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("hc");
        std::fs::write(&bin, "#!/bin/sh\nwhile read -r line; do :; done\n").unwrap();
        std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let mut conn = Conn::open(&Bin::at(bin)).unwrap();
        let t = Instant::now();
        let e = conn.call_within("terminal.get", json!({}), Duration::from_millis(200)).unwrap_err();
        assert!(e.starts_with(LATE), "{e}");
        assert!(t.elapsed() < Duration::from_secs(5));
        assert!(conn.call("terminal.get", json!({})).unwrap_err().starts_with("hc connect"), "it is closed");
        let _ = std::fs::remove_dir_all(dir);
    }}
