//! A scripted ACP agent, for yuzora-acp's tests and for running the app
//! against (`YUZORA_ACP_TEST_AGENT='["<path to this>"]'`, debug builds).
//!
//! Each prompt plays one turn: a thought, a plan, a read of README.md through
//! the client (`fs/read_text_file`), an edit of hello.txt that asks for
//! permission, then a streamed Markdown reply quoting the prompt. The prompt
//! "/exit" makes it exit with code 3 and a line on stderr; "/two" asks two
//! questions at once and replies with what each was answered.
//! `YUZORA_ACP_FAKE_DELAY_MS`: the pause between steps (default 0).
//! Arguments: `--pid <file>` writes its process id there; `--fail <method>`
//! answers that request (`initialize`, `session/new`) with an error.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

#[derive(Clone)]
struct Agent {
    out: Arc<Mutex<std::io::Stdout>>,
    /// Our requests to the client, waiting for their answers.
    waiting: Arc<Mutex<HashMap<String, Sender<Value>>>>,
    cancelled: Arc<AtomicBool>,
    cwd: Arc<Mutex<String>>,
    delay: Duration,
}

impl Agent {
    fn send(&self, v: Value) {
        let mut out = self.out.lock().unwrap();
        let _ = writeln!(out, "{v}");
        let _ = out.flush();
    }

    fn update(&self, update: Value) {
        std::thread::sleep(self.delay);
        self.send(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": "fake-1", "update": update } }));
    }

    /// Asks the client and waits for its answer (`result` or `error`).
    fn ask(&self, id: &str, method: &str, params: Value) -> Value {
        self.ask_later(id, method, params).recv().unwrap_or(Value::Null)
    }

    /// Asks the client; the answer comes on the channel.
    fn ask_later(&self, id: &str, method: &str, params: Value) -> Receiver<Value> {
        let (tx, rx) = channel();
        self.waiting.lock().unwrap().insert(id.to_owned(), tx);
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        rx
    }

    /// "/two": two questions out at once, then a reply with what each got.
    fn two(&self, id: Value, n: usize) {
        let options = json!([
            { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
            { "optionId": "reject", "name": "Reject", "kind": "reject_once" },
        ]);
        let asks: Vec<(&str, Receiver<Value>)> = ["a", "b"]
            .into_iter()
            .map(|k| {
                let tool = json!({ "toolCallId": format!("step-{n}-{k}"), "title": format!("Step {k}") });
                (k, self.ask_later(&format!("perm-{n}-{k}"), "session/request_permission",
                    json!({ "sessionId": "fake-1", "toolCall": tool, "options": options })))
            })
            .collect();
        self.update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "Asked twice." } }));
        let got: Vec<String> = asks
            .into_iter()
            .map(|(k, rx)| {
                let outcome = rx.recv().unwrap_or(Value::Null)["result"]["outcome"].clone();
                format!("{k}: {}", outcome["optionId"].as_str().or(outcome["outcome"].as_str()).unwrap_or("?"))
            })
            .collect();
        self.update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": format!("{}.", got.join(", ")) } }));
        self.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": "end_turn" } }));
    }

    fn plan(&self, done: usize, working: bool) {
        let steps = ["Read the README", "Edit hello.txt", "Reply"];
        let entries: Vec<Value> = steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let status = if i < done { "completed" } else if i == done && working { "in_progress" } else { "pending" };
                json!({ "content": s, "priority": "medium", "status": status })
            })
            .collect();
        self.update(json!({ "sessionUpdate": "plan", "entries": entries }));
    }

    fn turn(&self, id: Value, prompt: String, n: usize) {
        let stop = |reason: &str| self.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": reason } }));
        let cwd = self.cwd.lock().unwrap().clone();
        for chunk in ["Let me look at ", "the project ", "before I answer."] {
            self.update(json!({ "sessionUpdate": "agent_thought_chunk", "content": { "type": "text", "text": chunk } }));
        }
        self.plan(0, true);
        let readme = format!("{cwd}/README.md");
        let read = format!("read-{n}");
        self.update(json!({ "sessionUpdate": "tool_call", "toolCallId": read, "title": "Read README.md", "kind": "read",
            "status": "pending", "locations": [{ "path": readme }] }));
        self.update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": read, "status": "in_progress" }));
        let answer = self.ask(&format!("fs-{n}"), "fs/read_text_file", json!({ "sessionId": "fake-1", "path": readme, "line": 1, "limit": 1 }));
        let first = answer["result"]["content"].as_str().map(str::trim_end).unwrap_or("(no README)").to_owned();
        self.update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": read, "status": "completed",
            "content": [{ "type": "content", "content": { "type": "text", "text": first } }] }));
        self.plan(1, true);
        let edit = format!("edit-{n}");
        let path = format!("{cwd}/hello.txt");
        let diff = json!([{ "type": "diff", "path": path, "oldText": "hello\n", "newText": "hello, ACP\n" }]);
        self.update(json!({ "sessionUpdate": "tool_call", "toolCallId": edit, "title": "Edit hello.txt", "kind": "edit",
            "status": "pending", "locations": [{ "path": path }], "content": diff }));
        let options = json!([
            { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
            { "optionId": "reject", "name": "Reject", "kind": "reject_once" },
        ]);
        let picked = self.ask(&format!("perm-{n}"), "session/request_permission",
            json!({ "sessionId": "fake-1", "toolCall": { "toolCallId": edit, "title": "Edit hello.txt" }, "options": options }));
        let outcome = &picked["result"]["outcome"];
        let allowed = outcome["outcome"] == "selected" && outcome["optionId"] == "allow";
        let status = if allowed { "completed" } else { "failed" };
        self.update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": edit, "status": status }));
        if self.cancelled.swap(false, Ordering::SeqCst) {
            return stop("cancelled");
        }
        self.plan(2, true);
        let reply = format!(
            "## Done\n\n> {prompt}\n\nI read **README.md** ({first}) and {} `hello.txt`.\n\n- one\n- two\n\n```rust\nfn main() {{}}\n```\n",
            if allowed { "edited" } else { "left alone" }
        );
        for word in reply.split_inclusive(' ') {
            if self.cancelled.swap(false, Ordering::SeqCst) {
                return stop("cancelled");
            }
            self.update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": word } }));
        }
        self.plan(3, false);
        stop("end_turn");
    }
}

fn main() {
    let (mut fail, mut args) = (None, std::env::args().skip(1));
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--pid" => std::fs::write(args.next().expect("--pid <file>"), std::process::id().to_string()).expect("the pid file"),
            "--fail" => fail = args.next(),
            _ => {}
        }
    }
    let delay = std::env::var("YUZORA_ACP_FAKE_DELAY_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let agent = Agent {
        out: Arc::new(Mutex::new(std::io::stdout())),
        waiting: Arc::default(),
        cancelled: Arc::default(),
        cwd: Arc::default(),
        delay: Duration::from_millis(delay),
    };
    let mut turns = 0;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let method = msg.get("method").and_then(Value::as_str);
        if let Some(m) = method.filter(|m| fail.as_deref() == Some(*m)) {
            agent.send(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": format!("fake agent: no {m} today") } }));
            continue;
        }
        match method {
            Some("initialize") => agent.send(json!({ "jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": 1,
                "agentCapabilities": { "loadSession": false, "promptCapabilities": { "image": false, "audio": false, "embeddedContext": false } },
                "authMethods": [], "agentInfo": { "name": "fake-agent", "version": "0" } } })),
            Some("session/new") => {
                *agent.cwd.lock().unwrap() = msg["params"]["cwd"].as_str().unwrap_or(".").to_owned();
                agent.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "sessionId": "fake-1" } }));
            }
            Some("session/prompt") => {
                let prompt = msg["params"]["prompt"][0]["text"].as_str().unwrap_or_default().to_owned();
                if prompt == "/exit" {
                    eprintln!("fake agent: asked to exit");
                    std::process::exit(3);
                }
                turns += 1;
                let (agent, n) = (agent.clone(), turns);
                if prompt == "/two" {
                    std::thread::spawn(move || agent.two(id, n));
                } else {
                    std::thread::spawn(move || agent.turn(id, prompt, n));
                }
            }
            Some("session/cancel") => agent.cancelled.store(true, Ordering::SeqCst),
            Some(other) => agent.send(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("no {other}") } })),
            // An answer to one of our requests.
            None => {
                if let Some(tx) = id.as_str().and_then(|k| agent.waiting.lock().unwrap().remove(k)) {
                    let _ = tx.send(msg);
                }
            }
        }
    }
}
