//! herdr-core over `hc connect`: one long-lived connection for requests, another
//! for events. Nothing is spawned per request.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

/// The hc to use: $HC_BIN, hc on PATH, then ~/.local/bin/hc.
pub fn find() -> PathBuf {
    if let Some(a) = std::env::var("HC_BIN").ok().filter(|s| !s.is_empty()) {
        return PathBuf::from(a);
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let c = dir.join("hc");
            if c.is_file() {
                return c;
            }
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".local/bin/hc")
}

pub struct Conn {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Conn {
    pub fn open(bin: &Path) -> Result<Conn, String> {
        let mut child = Command::new(bin)
            .arg("connect")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("can't start {}: {e}", bin.display()))?;
        let input = child.stdin.take().ok_or("no stdin")?;
        let output = BufReader::new(child.stdout.take().ok_or("no stdout")?);
        Ok(Conn { child, input, output, next: 0 })
    }

    pub fn write(&mut self, method: &str, params: Value) -> Result<u64, String> {
        self.next += 1;
        let line = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params}).to_string();
        writeln!(self.input, "{line}").and_then(|_| self.input.flush()).map_err(|e| format!("hc connect: {e}"))?;
        Ok(self.next)
    }

    pub fn read(&mut self) -> Result<Value, String> {
        let mut line = String::new();
        let n = self.output.read_line(&mut line).map_err(|e| format!("hc connect: {e}"))?;
        if n == 0 {
            return Err("hc connect closed".into());
        }
        serde_json::from_str(&line).map_err(|e| format!("hc connect sent {e}"))
    }

    /// One request and its answer; notifications in between are dropped.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.write(method, params)?;
        loop {
            let v = self.read()?;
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

impl Drop for Conn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Follows every terminal's facts: on_snapshot gets the terminal list (again after
/// a reconnect or a "missed"), on_event each change. Reconnects while the core restarts.
pub fn follow(bin: PathBuf, on_snapshot: impl Fn(&[Value]), on_event: impl Fn(&str, &str, &Value)) -> ! {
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
