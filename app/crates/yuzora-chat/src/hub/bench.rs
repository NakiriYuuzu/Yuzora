//! Measurements, not checks: what the paths a chat view waits on cost, in time and bytes.
//!
//!   cargo test --release -- --ignored --nocapture --test-threads 1 bench_
//!   YZC_BENCH='claude:/path/a.jsonl pi:/path/b.jsonl' cargo test --release -- --ignored --nocapture --test-threads 1 bench_
//!
//! Without YZC_BENCH each agent gets a synthetic transcript, the same bytes every run,
//! shaped like a long real session: most of its bytes are tool output.

use super::*;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;

const RUNS: usize = 15;
const APPENDED: usize = 2000;

/// The bytes of the synthetic ones on 0f4b513a. A time is another on each machine: run that commit
/// beside this one for it.
const BEFORE: [(&str, f64); 8] = [
    ("snapshot bytes agy", 251_300.0),
    ("snapshot bytes claude", 784_284.0),
    ("snapshot bytes codex", 421_491.0),
    ("snapshot bytes pi", 86_440.0),
    ("append bytes agy", 4_714_670.0),
    ("append bytes claude", 14_407_586.0),
    ("append bytes codex", 6_638_884.0),
    ("append bytes pi", 3_419_627.0),
];

fn against(what: &str, now: f64) {
    if std::env::var_os("YZC_BENCH").is_none() {
        let was = BEFORE.iter().find(|(k, _)| *k == what).expect("a value before").1;
        println!("  {what}: {was} before, {now} now, {:.1} times less", was / now);
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn at(v: &[f64], p: f64) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * p).round() as usize]
}

struct Input {
    agent: Agent,
    path: PathBuf,
}

/// The transcripts to measure; a folder of synthetic ones goes when they do.
struct Inputs(Vec<Input>, Option<PathBuf>);

impl Drop for Inputs {
    fn drop(&mut self) {
        if let Some(dir) = &self.1 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn inputs() -> Inputs {
    if let Ok(list) = std::env::var("YZC_BENCH") {
        let list = list
            .split_whitespace()
            .map(|a| {
                let (key, path) = a.split_once(':').expect("agent:path");
                let agent = [Agent::Agy, Agent::Claude, Agent::Codex, Agent::Pi]
                    .into_iter()
                    .find(|x| x.key() == key)
                    .expect("agy, claude, codex or pi");
                Input { agent, path: PathBuf::from(path) }
            })
            .collect();
        return Inputs(list, None);
    }
    let dir = std::env::temp_dir().join(format!("yzc-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let list = [Agent::Agy, Agent::Claude, Agent::Codex, Agent::Pi]
        .into_iter()
        .map(|agent| {
            let path = dir.join(format!("{}.jsonl", agent.key()));
            std::fs::write(&path, synthetic(agent, 20 << 20)).unwrap();
            Input { agent, path }
        })
        .collect();
    Inputs(list, Some(dir))
}

fn bound(agent: Agent, path: &Path) -> (Arc<Hub>, Arc<Session>) {
    let hub = Hub::new(PathBuf::from("/nonexistent/hc"), PathBuf::from("/Users/me"));
    let s = hub.session("t1");
    {
        let mut st = s.st.lock().unwrap();
        st.agent = Some(agent);
        st.path = Some(path.to_path_buf());
    }
    (hub, s)
}

/// A client on loopback, and what reached the other end once it closes: (lines, bytes, longest line).
fn client() -> (Arc<Client>, std::thread::JoinHandle<(usize, usize, usize)>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let out = TcpStream::connect(l.local_addr().unwrap()).unwrap();
    let (peer, _) = l.accept().unwrap();
    let count = std::thread::spawn(move || {
        let (mut lines, mut bytes, mut biggest) = (0, 0, 0);
        let mut r = BufReader::new(peer);
        let mut buf = Vec::new();
        while r.read_until(b'\n', &mut buf).unwrap_or(0) > 0 {
            lines += 1;
            bytes += buf.len();
            biggest = biggest.max(buf.len());
            buf.clear();
        }
        (lines, bytes, biggest)
    });
    let c = Client::new(out);
    // Not on screen: pump's kick must not start reading a screen there is no core for.
    c.visible.store(false, Ordering::Relaxed);
    *c.terminal.lock().unwrap() = Some("t1".into());
    (c, count)
}

/// Opening a chat on a session: the tail read and parsed, then the first page sent.
#[test]
#[ignore]
fn bench_bind() {
    for i in &inputs().0 {
        let (mut parse, mut snap, mut bytes, mut entries) = (Vec::new(), Vec::new(), 0, 0);
        for _ in 0..RUNS {
            let (hub, s) = bound(i.agent, &i.path);
            let t = Instant::now();
            hub.pump(&s, true);
            parse.push(ms(t.elapsed()));
            let st = s.st.lock().unwrap();
            let t = Instant::now();
            let line = json!({"ev": "snapshot", "state": snapshot("t1", &st)}).to_string();
            snap.push(ms(t.elapsed()));
            bytes = line.len();
            entries = st.log.entries.len();
        }
        let read = std::fs::metadata(&i.path).unwrap().len().min(MAX_READ);
        println!(
            "bind {:<6} read {:>9} B  entries {:>5}  pump p50 {:>7.2} ms ({:>6.0} MB/s)  snapshot p50 {:>6.3} ms {:>8} B",
            i.agent.key(),
            read,
            entries,
            at(&parse, 0.5),
            read as f64 / 1e6 / (at(&parse, 0.5) / 1000.0),
            at(&snap, 0.5),
            bytes
        );
        against(&format!("snapshot bytes {}", i.agent.key()), bytes as f64);
    }
}

/// Scrolling up: every page of 60 the view can ask for, from the newest back.
#[test]
#[ignore]
fn bench_pages() {
    for i in &inputs().0 {
        let (hub, s) = bound(i.agent, &i.path);
        hub.pump(&s, true);
        let (c, _count) = client();
        let n = s.st.lock().unwrap().log.entries.len();
        let (mut times, mut sizes) = (Vec::new(), Vec::new());
        for _ in 0..RUNS {
            let mut before = n;
            while before > 0 {
                let t = Instant::now();
                let line = json!({"entries": hub.page(&c, before, 60), "id": 1}).to_string();
                times.push(ms(t.elapsed()));
                sizes.push(line.len() as f64);
                before = before.saturating_sub(60);
            }
        }
        println!(
            "pages {:<6} {:>4} pages  p50 {:>6.3} ms  max {:>6.3} ms  bytes p50 {:>8.0}  max {:>8.0}",
            i.agent.key(),
            times.len() / RUNS,
            at(&times, 0.5),
            at(&times, 1.0),
            at(&sizes, 0.5),
            at(&sizes, 1.0)
        );
    }
}

/// An agent at work: the last lines of the tail appended one at a time, each pumped
/// to a watching client as the file watcher would.
#[test]
#[ignore]
fn bench_append() {
    for i in &inputs().0 {
        let data = std::fs::read(&i.path).unwrap();
        let data = &data[data.len().saturating_sub(MAX_READ as usize)..];
        let data = &data[data.iter().position(|&b| b == b'\n').map_or(0, |p| p + 1)..];
        let lines: Vec<&[u8]> = data.split_inclusive(|&b| b == b'\n').collect();
        let k = lines.len().min(APPENDED);
        let dir = std::env::temp_dir().join(format!("yzc-bench-append-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.jsonl");
        std::fs::write(&path, lines[..lines.len() - k].concat()).unwrap();
        let (hub, s) = bound(i.agent, &path);
        hub.pump(&s, true);
        let (c, count) = client();
        s.st.lock().unwrap().subs.push(c.clone());
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        let mut times = Vec::new();
        for l in &lines[lines.len() - k..] {
            f.write_all(l).unwrap();
            let t = Instant::now();
            hub.pump(&s, false);
            times.push(ms(t.elapsed()));
        }
        s.st.lock().unwrap().subs.clear();
        drop(c);
        let (msgs, bytes, biggest) = count.join().unwrap();
        let total: f64 = times.iter().sum();
        println!(
            "append {:<6} {:>4} lines  p50 {:>6.3} ms  p99 {:>6.3} ms  max {:>6.3} ms  total {:>7.1} ms  sent {:>4} msgs {:>9} B (max {:>7} B)",
            i.agent.key(),
            k,
            at(&times, 0.5),
            at(&times, 0.99),
            at(&times, 1.0),
            total,
            msgs,
            bytes,
            biggest
        );
        against(&format!("append bytes {}", i.agent.key()), bytes as f64);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// One screen read while an agent works: the core's answer parsed and the four readers run.
#[test]
#[ignore]
fn bench_screen() {
    for (name, screen) in screens() {
        let reply = json!({"jsonrpc": "2.0", "id": 7, "result": {"text": screen}}).to_string();
        let mut times = Vec::new();
        for _ in 0..RUNS {
            let t = Instant::now();
            let n = 2000;
            for _ in 0..n {
                let v: Value = serde_json::from_str(&reply).unwrap();
                let text = v["result"]["text"].as_str().unwrap_or("");
                let working = screen::working(text);
                let (prompt, panel) = screen::live(
                    name.split('-').next().and_then(Agent::from_program),
                    text,
                    &Waiting::default(),
                    false,
                );
                std::hint::black_box((working, prompt, panel, screen::usage(text)));
            }
            times.push(ms(t.elapsed()) * 1000.0 / n as f64);
        }
        println!("screen {:<14} {:>6} B  p50 {:>7.1} µs per read", name, screen.len(), at(&times, 0.5));
    }
}

/// A step in an agent's open picker, from the key at the service to the view told of it: tests/tui.pl
/// draws 6 ms after a key, as the real ones do. Warm, soon after another; cold, once the close look
/// at the screen is over.
#[cfg(unix)]
#[test]
#[ignore]
fn bench_keys() {
    let dir = props::Scratch::new("bench-keys");
    let hub = props::tui(&dir.0, "agent=claude\nslow=1");
    let s = hub.existing("t1").unwrap();
    let mut from = props::watching(&s);
    let mut step = |key: &str, sel: u64| {
        let t = Instant::now();
        let hub = hub.clone();
        let prompt = s.st.lock().unwrap().prompt.clone();
        let req = json!({"op": "keys", "keys": [key], "prompt": prompt});
        let sent = std::thread::spawn(move || crate::press(&hub, "t1", &req).unwrap());
        props::highlights(&mut from, sel);
        let took = ms(t.elapsed());
        sent.join().unwrap();
        took
    };
    step("alt+p", 4);
    let mut sel = 4;
    for (name, n, rest) in [("warm", 40, 120), ("cold", 12, 3000)] {
        let mut times = Vec::new();
        for i in 0..n {
            std::thread::sleep(Duration::from_millis(rest + i * 37 % 130));
            sel = (sel + 4) % 5;
            times.push(step("up", sel));
        }
        println!(
            "keys {name}  {n:>3} steps  p50 {:>6.1} ms  p95 {:>6.1} ms  max {:>6.1} ms",
            at(&times, 0.5),
            at(&times, 0.95),
            at(&times, 1.0)
        );
    }
}

/// 80-row screens as each agent draws them while it works or asks.
fn screens() -> Vec<(&'static str, String)> {
    let history = |n: usize| -> String {
        (0..n)
            .map(|i| match i % 4 {
                0 => format!("⏺ Read src/module_{i}.rs (120 lines)"),
                1 => format!("  ⎿  fn handler_{i}(req: &Request) -> Result<Response, Error> {{ … }}"),
                2 => String::new(),
                _ => format!(
                    "The function on line {i} returns early when the cache is warm; the rest of it is unchanged."
                ),
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let rule = "─".repeat(100);
    vec![
        (
            "claude-working",
            format!(
                "{}\n✻ Brewing… (3s · esc to interrupt)\n{rule}\n❯ \n{rule}\n  ⏵⏵ accept edits on · 1 background task",
                history(75)
            ),
        ),
        (
            "codex-working",
            format!(
                "{}\n• Working (3s • esc to interrupt)\n› Ask Codex to do anything\n  GPT-6.2 xhigh · 451K window · Context 88% left · weekly 0% left\n  ? for shortcuts",
                history(76)
            ),
        ),
        (
            "pi-working",
            format!(
                "{}\n── ⠋ Working ───────────────\n{rule}\n \n{rule}\n~/proj (main)                    Prompts 1\n6.7%/400k (auto)              gpt-6 • medium",
                history(73)
            ),
        ),
        (
            "agy-menu",
            format!(
                "{}\n\nCommand\n{rule}\n\nRequesting permission for:\n   rm -rf target\n\nRun this command?\n> 1. Yes, run command\n  2. Yes, and always allow\n  3. No, cancel\n\n  ↑/↓ Navigate · tab Amend\nesc to cancel",
                history(66)
            ),
        ),
    ]
}

/// A transcript of about `size` bytes in the agent's own format.
fn synthetic(agent: Agent, size: usize) -> String {
    let mut g = Gen(0x9e37_79b9_7f4a_7c15);
    let mut out = String::new();
    let mut turn = 0;
    while out.len() < size {
        turn += 1;
        match agent {
            Agent::Claude => claude_turn(&mut g, &mut out, turn),
            Agent::Codex => codex_turn(&mut g, &mut out, turn),
            Agent::Pi => pi_turn(&mut g, &mut out, turn),
            Agent::Agy => agy_turn(&mut g, &mut out, turn),
        }
    }
    out
}

/// xorshift64: the same "random" sizes and words every run.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// Text of about n bytes: words, quotes, tabs and line breaks, as tool output has.
    fn text(&mut self, n: usize) -> String {
        const WORDS: [&str; 12] =
            ["fn", "let", "the", "src/main.rs", "\"quoted\"", "error:", "\t", "=>", "path\\to", "ok", "42", "über"];
        let mut s = String::with_capacity(n + 16);
        while s.len() < n {
            s.push_str(WORDS[self.below(WORDS.len() as u64) as usize]);
            s.push(if self.below(9) == 0 { '\n' } else { ' ' });
        }
        s
    }

    /// A tool's output: mostly a few KB, sometimes a whole file; div makes it smaller.
    fn output_text(&mut self, div: usize) -> String {
        let n = match self.below(100) {
            0..60 => 500 + self.below(3500),
            60..90 => 4000 + self.below(16_000),
            90..98 => 20_000 + self.below(60_000),
            _ => 100_000 + self.below(500_000),
        };
        self.text(n as usize / div)
    }
}

const TS: &str = "2026-12-08T15:09:06.072Z";

fn line(out: &mut String, v: Value) {
    out.push_str(&v.to_string());
    out.push('\n');
}

fn claude_turn(g: &mut Gen, out: &mut String, turn: usize) {
    let head = |ty: &str| {
        json!({"parentUuid": "p", "isSidechain": false, "type": ty, "uuid": "u", "timestamp": TS,
        "sessionId": "s", "version": "2.1.339", "cwd": "/Users/me/proj", "gitBranch": "main"})
    };
    let mut user = head("user");
    user["message"] = json!({"role": "user", "content": g.text(200)});
    user["origin"] = json!({"kind": "human"});
    line(out, user);
    for step in 0..20 {
        let mut a = head("attachment");
        a["attachment"] = json!({"type": "file", "content": g.text(2500)});
        line(out, a);
        line(
            out,
            json!({"type": "api-request", "params": {"model": "claude-opus-5-5", "max_tokens": 32000}, "sessionId": "s"}),
        );
        let id = format!("toolu_{turn}_{step}");
        let usage = json!({"input_tokens": 2, "cache_creation_input_tokens": 372, "cache_read_input_tokens": 35_572, "output_tokens": 10});
        if g.below(2) == 0 {
            let mut t = head("assistant");
            t["message"] = json!({"model": "claude-opus-5-5", "role": "assistant", "content": [{"type": "thinking", "thinking": g.text(1000), "signature": "x"}], "stop_reason": null, "usage": usage});
            line(out, t);
        }
        let mut call = head("assistant");
        call["message"] = json!({"model": "claude-opus-5-5", "role": "assistant", "stop_reason": "tool_use", "usage": usage,
            "content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": g.text(80), "description": "Run the tests"}}]});
        line(out, call);
        let body = g.output_text(1);
        let mut result = head("user");
        result["message"] = json!({"role": "user", "content": [{"tool_use_id": id, "type": "tool_result", "content": body, "is_error": false}]});
        result["toolUseResult"] = json!({"stdout": body, "stderr": "", "interrupted": false});
        line(out, result);
    }
    let mut done = head("assistant");
    done["message"] = json!({"model": "claude-opus-5-5", "role": "assistant", "stop_reason": "end_turn",
        "usage": {"input_tokens": 2, "output_tokens": 400}, "content": [{"type": "text", "text": g.text(2000)}]});
    line(out, done);
    line(out, json!({"type": "system", "subtype": "turn_duration", "durationMs": 4098, "isSidechain": false}));
}

fn codex_turn(g: &mut Gen, out: &mut String, turn: usize) {
    let at = |ty: &str, p: Value| json!({"timestamp": TS, "type": ty, "payload": p});
    line(out, at("event_msg", json!({"type": "task_started", "turn_id": turn, "model_context_window": 428_000})));
    line(out, at("turn_context", json!({"turn_id": turn, "cwd": "/Users/me/proj", "model": "gpt-6.2-astra"})));
    line(
        out,
        at(
            "response_item",
            json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": g.text(200)}],
        "internal_chat_message_metadata_passthrough": {"content_item_kinds": ["user.text"]}}),
        ),
    );
    for step in 0..20 {
        let id = format!("call_{turn}_{step}");
        line(
            out,
            at(
                "response_item",
                json!({"type": "reasoning", "summary": [{"type": "summary_text", "text": g.text(300)}], "encrypted_content": g.text(1500)}),
            ),
        );
        line(
            out,
            at(
                "response_item",
                json!({"type": "function_call", "call_id": id, "name": "exec_command",
            "arguments": json!({"cmd": g.text(80)}).to_string()}),
            ),
        );
        line(
            out,
            at("response_item", json!({"type": "function_call_output", "call_id": id, "output": g.output_text(1)})),
        );
        line(
            out,
            at(
                "event_msg",
                json!({"type": "token_count", "info": {"last_token_usage": {"input_tokens": 29_047}, "model_context_window": 428_000}}),
            ),
        );
    }
    line(
        out,
        at(
            "response_item",
            json!({"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": g.text(2000)}]}),
        ),
    );
    line(out, at("event_msg", json!({"type": "task_complete", "turn_id": turn})));
}

fn pi_turn(g: &mut Gen, out: &mut String, turn: usize) {
    let msg = |m: Value| json!({"type": "message", "id": "m", "parentId": "p", "timestamp": TS, "message": m});
    if turn == 1 {
        line(out, json!({"type": "session", "version": 3, "id": "s", "timestamp": TS, "cwd": "/Users/me/proj"}));
        line(out, json!({"type": "model_change", "id": "a", "provider": "router", "modelId": "gpt-6-astra"}));
    }
    line(out, msg(json!({"role": "user", "content": [{"type": "text", "text": g.text(200)}]})));
    let usage = json!({"input": 174, "output": 49, "cacheRead": 26_624, "cacheWrite": 0});
    for step in 0..20 {
        let id = format!("call_{turn}_{step}");
        line(
            out,
            msg(json!({"role": "assistant", "stopReason": "toolUse", "usage": usage, "content": [
            {"type": "thinking", "thinking": g.text(800), "thinkingSignature": "{}"},
            {"type": "toolCall", "id": id, "name": "bash", "arguments": {"command": g.text(80), "timeout": 120}}]})),
        );
        line(
            out,
            msg(json!({"role": "toolResult", "toolCallId": id, "toolName": "bash", "isError": false,
            "content": [{"type": "text", "text": g.output_text(4)}]})),
        );
        line(out, json!({"type": "custom", "customType": "session-metrics-v1", "data": {"prompts": turn}}));
    }
    line(
        out,
        msg(
            json!({"role": "assistant", "stopReason": "stop", "usage": usage, "content": [{"type": "text", "text": g.text(2000)}]}),
        ),
    );
}

fn agy_turn(g: &mut Gen, out: &mut String, turn: usize) {
    line(
        out,
        json!({"type": "USER_INPUT", "source": "USER_EXPLICIT", "status": "DONE", "created_at": TS,
        "content": format!("<USER_REQUEST>\n{}\n</USER_REQUEST>", g.text(200))}),
    );
    for _ in 0..10 {
        let args = json!({"CommandLine": g.text(80), "toolSummary": "Run the tests"}).to_string();
        line(
            out,
            json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "created_at": TS, "model": "gemini-4", "input_tokens": 2204,
            "thinking": g.text(600), "tool_calls": [{"name": "run_command", "args": args}]}),
        );
        line(
            out,
            json!({"type": "RUN_COMMAND", "source": "MODEL", "status": "DONE", "created_at": TS, "content": g.output_text(4)}),
        );
    }
    line(
        out,
        json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "created_at": TS, "content": g.text(1500), "step_index": turn}),
    );
}
