//! pi: ~/.pi/agent/sessions/--<cwd with / as ->--/<ISO time>_<id>.jsonl. The first
//! line is {"type":"session","cwd",…}; then model changes, messages (user,
//! assistant with thinking/text/toolCall, toolResult) and compactions.
//!
//! pi keeps no session file open. A lone pi can use the newest file since
//! launch. With multiple pis in one folder that time does not identify a
//! pane. Use an explicit session, or a unique user message on that terminal.

pub use crate::agent::Binding;
use crate::agent::Proc;
use crate::ask::{Ask, asks};
use crate::chat::{Kind, Log, clip, detail, plain, searched, utc_ms};
use crate::host::{Look, same_dir};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn requested(argv: &Value) -> Option<&str> {
    argv.as_array()?
        .windows(2)
        .find_map(|pair| matches!(pair[0].as_str()?, "--session-id" | "--session").then(|| pair[1].as_str()).flatten())
}

pub fn locate(r: &Proc, look: &dyn Look, home: &Path, binding: Binding<'_>) -> Option<PathBuf> {
    let since = crate::agent::since(r, look)?;
    let cwd = r.cwd;
    let root = home.join(".pi/agent/sessions");
    let real = look.real(cwd);
    std::iter::once(cwd)
        .chain(real.as_deref().filter(|r| *r != cwd))
        .find_map(|c| newest(&root.join(folder(c)), c, since, binding, look))
}

/// pi's own name for a folder's sessions.
pub fn folder(cwd: &str) -> String {
    let c = cwd.strip_prefix(['/', '\\']).unwrap_or(cwd);
    format!("--{}--", c.replace(['/', '\\', ':'], "-"))
}

fn newest(dir: &Path, cwd: &str, since: SystemTime, binding: Binding<'_>, look: &dyn Look) -> Option<PathBuf> {
    let since_ms = since.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    let mut matches = Vec::new();
    for e in look.list(dir) {
        let Some(name) = e.path.file_name().and_then(|n| n.to_str()).filter(|n| n.ends_with(".jsonl")) else {
            continue;
        };
        let started = name.split('_').next().and_then(utc_ms).unwrap_or(0);
        if e.dir || binding.requested.is_none() && started < since_ms && e.modified < since {
            continue;
        }
        if best.as_ref().is_some_and(|(t, _)| *t > e.modified) {
            continue;
        }
        let Some(header) = look.first_line(&e.path) else { continue };
        if header["type"] != "session" || !header["cwd"].as_str().is_some_and(|c| same_dir(c, cwd)) {
            continue;
        }
        if let Some(id) = binding.requested {
            // Compare against a file already in this folder. Never open an argv path.
            if header["id"] == id || e.path == Path::new(id) {
                return Some(e.path);
            }
        } else if let Some(screen) = binding.screen {
            if !screen.is_empty() && echoed(&e.path, screen, look) {
                matches.push(e.path);
            }
        } else {
            best = Some((e.modified, e.path));
        }
    }
    if matches.len() == 1 {
        return matches.pop();
    }
    best.map(|(_, p)| p)
}

// Read a bounded tail only for agents sharing a folder. Timestamps, file
// modification order and a model's reply are not evidence of a user prompt.
fn echoed(path: &Path, screen: &str, look: &dyn Look) -> bool {
    let Some(chunk) = look.read_from(path, 0, 128 * 1024) else { return false };
    for line in chunk.bytes.rsplit(|b| *b == b'\n') {
        let Ok(row) = serde_json::from_slice::<Value>(line) else { continue };
        if row["type"] != "message" || row["message"]["role"] != "user" {
            continue;
        }
        let prompt = plain(&row["message"]["content"]);
        let rows: Vec<&str> = screen.lines().collect();
        return (0..rows.len()).any(|i| crate::agent::spells(&prompt, rows[i..].iter().copied()));
    }
    false
}

pub fn feed(log: &mut Log, d: &Value, home: &str, changed: &mut Vec<usize>) {
    log.at(d["timestamp"].as_str().and_then(utc_ms));
    match d["type"].as_str().unwrap_or("") {
        "thinking_level_change" => log.effort = d["thinkingLevel"].as_str().map(str::to_owned),
        "model_change" => {
            if let Some(m) = d["modelId"].as_str().filter(|m| !m.is_empty()) {
                log.model = Some(m.to_string());
            }
        }
        "message" => message(log, &d["message"], home, changed),
        "compaction" => {
            let s = d["summary"].as_str().unwrap_or("").trim();
            log.checkpoint(s, changed);
        }
        _ => {}
    }
}

fn message(log: &mut Log, m: &Value, home: &str, changed: &mut Vec<usize>) {
    match m["role"].as_str().unwrap_or("") {
        "user" => log.user_message(plain(&m["content"]).trim(), crate::media::parts(&m["content"]), changed),
        "assistant" => {
            if let Some(model) = m["model"].as_str().filter(|m| !m.is_empty()) {
                log.model = Some(model.to_string());
            }
            for b in m["content"].as_array().map(Vec::as_slice).unwrap_or_default() {
                match b["type"].as_str().unwrap_or("") {
                    "thinking" => {
                        let t = b["thinking"].as_str().unwrap_or("").trim();
                        if !t.is_empty() {
                            log.append(Kind::Thinking, t, changed);
                        }
                    }
                    "text" => {
                        let t = b["text"].as_str().unwrap_or("").trim();
                        if !t.is_empty() {
                            log.append(Kind::Assistant, t, changed);
                        }
                    }
                    "image" => {
                        log.assistant_images(b, changed);
                    }
                    "toolCall" => {
                        let name = b["name"].as_str().unwrap_or("tool");
                        const KEYS: [&str; 6] = ["command", "path", "file_path", "pattern", "query", "url"];
                        let d = match name {
                            "grep" | "find" | "glob" => {
                                searched(&b["arguments"], &["pattern", "query"], &["path"], home)
                            }
                            _ => detail(&b["arguments"], &KEYS, &[], home),
                        };
                        log.tool(b["id"].as_str(), name, &d, changed);
                        log.args(&b["arguments"]);
                        if asks(name) {
                            log.asks(Ask::of(b["id"].as_str(), &b["arguments"]));
                        }
                    }
                    _ => {}
                }
            }
            let u = &m["usage"];
            let ctx =
                ["input", "cacheRead", "cacheWrite"].iter().filter_map(|k| u[*k].as_u64()).fold(0, u64::saturating_add);
            if ctx > 0 {
                log.usage.ctx = Some(ctx);
            }
            match m["stopReason"].as_str() {
                Some("error") => {
                    let e = m["errorMessage"].as_str().unwrap_or("Error");
                    log.push(Kind::Error, &clip(e.trim(), 600), changed);
                    log.settle_all(changed);
                    log.turn_open = false;
                }
                Some("aborted") => log.stop(changed),
                Some("stop" | "end" | "length") => log.turn_open = false,
                _ => {}
            }
        }
        "toolResult" => {
            let out = plain(&m["content"]);
            // A question's own details have the answer alone.
            let said = &m["details"]["answers"];
            let said = said.as_array().is_some_and(|a| a.iter().any(|a| a["answer"].is_string()));
            let out = if said { m["details"].to_string() } else { out };
            log.result(m["toolCallId"].as_str(), m["isError"] == true, &out, &m["content"], changed);
            // The words of pi's own permission-gate example, which the gates in use keep.
            let refused = m["isError"] == true && out == "Blocked by user";
            if refused || m["details"]["dismissed"] == true || m["details"]["cancelled"] == true {
                log.stopped("Declined");
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ToolState;
    use serde_json::json;
    use std::time::Duration;

    fn run(lines: &[Value]) -> Log {
        let mut log = Log::default();
        let mut ch = Vec::new();
        for l in lines {
            feed(&mut log, l, "/Users/me", &mut ch);
        }
        log
    }

    fn msg(message: Value) -> Value {
        json!({"type": "message", "id": "m", "parentId": "p", "timestamp": "2026-12-08T15:09:06.693Z", "message": message})
    }

    #[test]
    fn a_turn_with_thinking_a_tool_and_an_answer() {
        let usage = |input: u64| json!({"input": input, "output": 49, "cacheRead": 26_624, "cacheWrite": 0, "totalTokens": 26_847});
        let log = run(&[
            json!({"type": "session", "version": 3, "id": "s", "timestamp": "2026-12-08T15:07:19.275Z", "cwd": "/tmp/p"}),
            json!({"type": "model_change", "id": "a", "provider": "router", "modelId": "gpt-6-astra"}),
            msg(json!({"role": "system", "content": "", "sections": {"preamble": "You are pi"}})),
            msg(json!({"role": "user", "content": [{"type": "text", "text": "Run curl"}], "timestamp": 1})),
            msg(json!({"role": "assistant", "content": [
                {"type": "thinking", "thinking": "**Running it**", "thinkingSignature": "{}"},
                {"type": "toolCall", "id": "call_1|fc_1", "name": "bash", "arguments": {"command": "curl -sI https://example.com | head -1", "timeout": 120}}],
                "model": "gpt-6-astra", "usage": usage(174), "stopReason": "toolUse"})),
            msg(json!({"role": "toolResult", "toolCallId": "call_1|fc_1", "toolName": "bash",
                "content": [{"type": "text", "text": "HTTP/2 200\n"}], "isError": false})),
            msg(
                json!({"role": "assistant", "content": [{"type": "text", "text": "HTTP/2 200"}], "usage": usage(240), "stopReason": "stop"}),
            ),
            json!({"type": "custom", "customType": "session-metrics-v1", "data": {"prompts": 1}}),
        ]);
        let kinds: Vec<Kind> = log.entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [Kind::User, Kind::Thinking, Kind::Tools, Kind::Assistant]);
        let t = &log.entries[2].tools[0];
        assert_eq!(t.detail, "curl -sI https://example.com | head -1");
        assert_eq!((t.state, t.out.as_str()), (ToolState::Done, "HTTP/2 200"));
        assert!(!log.turn_open);
        assert_eq!(log.model.as_deref(), Some("gpt-6-astra"));
        assert_eq!((log.usage.ctx, log.usage.win), (Some(240 + 26_624), None));
    }

    #[test]
    fn errors_and_failed_tools() {
        let log = run(&[
            msg(json!({"role": "user", "content": "go"})),
            msg(
                json!({"role": "assistant", "content": [{"type": "toolCall", "id": "t1", "name": "edit", "arguments": {"path": "/Users/me/a.ts"}}], "stopReason": "toolUse"}),
            ),
            msg(
                json!({"role": "toolResult", "toolCallId": "t1", "content": [{"type": "text", "text": "Could not find the text"}], "isError": true}),
            ),
            msg(
                json!({"role": "assistant", "content": [], "usage": {"input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0},
                "stopReason": "error", "errorMessage": "API error (400)"}),
            ),
            json!({"type": "compaction", "summary": "## Goal\nShip it", "tokensBefore": 760_843}),
        ]);
        let kinds: Vec<Kind> = log.entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [Kind::User, Kind::Tools, Kind::Error, Kind::Checkpoint]);
        let t = &log.entries[1].tools[0];
        assert_eq!((t.detail.as_str(), t.state), ("~/a.ts", ToolState::Failed));
        assert!(!log.turn_open);
        assert_eq!(log.usage.ctx, None, "a failed request used nothing");
    }

    /// Bug: of two questions in one message only the last was known.
    #[test]
    fn questions_and_commands_of_one_message_are_open_together() {
        let ask = |id: &str, q: &str| {
            json!({"type": "toolCall", "id": id, "name": "ask_user_question",
            "arguments": {"questions": [{"question": q, "options": [{"label": "A"}, {"label": "B"}]}]}})
        };
        let bash = json!({"type": "toolCall", "id": "3", "name": "bash", "arguments": {"command": "rm -rf ./x"}});
        let ended = |id: &str, text: &str, failed: bool| {
            msg(
                json!({"role": "toolResult", "toolCallId": id, "isError": failed, "content": [{"type": "text", "text": text}], "details": {}}),
            )
        };
        let mut lines = vec![msg(
            json!({"role": "assistant", "content": [ask("1", "One?"), ask("2", "Two?"), bash], "stopReason": "toolUse"}),
        )];
        let open =
            |lines: &[Value]| run(lines).waiting.asks.iter().map(|a| a.questions[0].q.clone()).collect::<Vec<_>>();
        assert_eq!(open(&lines), ["One?", "Two?"]);
        lines.push(ended("1", "A", false));
        assert_eq!(open(&lines), ["Two?"]);
        assert_eq!(run(&lines).waiting.request(&["rm -rf ./x"]).and_then(|c| c.text()), Some("rm -rf ./x"));
        lines.push(ended("3", "Blocked by user", true));
        let t = &run(&lines).entries[0].tools[2];
        assert_eq!((t.state, t.result.as_str()), (ToolState::Stopped, "Declined"));
    }

    #[test]
    fn locate_picks_the_session_for_the_folder_started_since_the_process() {
        let home = std::env::temp_dir().join(format!("yzc-pi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let cwd = "/private/tmp/capproj";
        assert_eq!(folder(cwd), "--private-tmp-capproj--");
        let dir = home.join(".pi/agent/sessions").join(folder(cwd));
        std::fs::create_dir_all(&dir).unwrap();
        let header = |cwd: &str| json!({"type": "session", "version": 3, "id": "x", "cwd": cwd}).to_string() + "\n";
        let old = dir.join("2020-01-01T00-00-00-000Z_old.jsonl");
        std::fs::write(&old, header(cwd)).unwrap();
        let set_old = |p: &Path| {
            let f = std::fs::File::options().write(true).open(p).unwrap();
            f.set_modified(UNIX_EPOCH + Duration::from_secs(1_577_836_800)).unwrap();
        };
        set_old(&old);
        let since = SystemTime::now() - Duration::from_secs(60);
        assert_eq!(
            newest(&dir, cwd, since, Binding::default(), &crate::host::LOCAL),
            None,
            "started before the process and not written since"
        );
        let now = "2999-01-01T00-00-00-000Z";
        let fresh = dir.join(format!("{now}_new.jsonl"));
        std::fs::write(&fresh, header(cwd)).unwrap();
        let elsewhere = dir.join(format!("{now}_other.jsonl"));
        std::fs::write(&elsewhere, header("/somewhere/else")).unwrap();
        assert_eq!(newest(&dir, cwd, since, Binding::default(), &crate::host::LOCAL), Some(fresh.clone()));
        // pi -c: an old session written to again.
        std::fs::write(&old, header(cwd) + "{}\n").unwrap();
        set_old(&fresh);
        assert_eq!(newest(&dir, cwd, since, Binding::default(), &crate::host::LOCAL), Some(old));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Bug: a pi just opened (no message yet, so no file of its own) beside another pi in the
    /// same folder showed that pi's conversation: it is written to all along, so it was "written
    /// since" the new one started.
    #[test]
    fn another_pi_in_the_folder_keeps_its_sessions() {
        let home = std::env::temp_dir().join(format!("yzc-pi-rivals-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let cwd = "/work/proj";
        let dir = home.join(".pi/agent/sessions").join(folder(cwd));
        std::fs::create_dir_all(&dir).unwrap();
        let header = json!({"type": "session", "version": 3, "id": "x", "cwd": cwd}).to_string() + "\n";
        let at = |s: u64| UNIX_EPOCH + Duration::from_secs(s);
        let name = |s: u64| {
            let t = chrono_name(s);
            dir.join(format!("{t}_s{s}.jsonl"))
        };
        // The other pi started at 1000 and writes its session (started then) now.
        let theirs = name(1000);
        std::fs::write(&theirs, &header).unwrap();
        let blank = Binding { screen: Some(""), ..Binding::default() };
        let mine_on_screen = Binding { screen: Some("  My question  "), ..Binding::default() };
        let me = at(5000);
        assert_eq!(newest(&dir, cwd, me, blank, &crate::host::LOCAL), None, "no message here yet");
        assert_eq!(
            newest(&dir, cwd, me, Binding::default(), &crate::host::LOCAL),
            Some(theirs.clone()),
            "alone: pi -c"
        );
        // A message here: a session started after this pi.
        let mine = name(5100);
        let write = |path: &Path, text: &str| {
            let message = json!({"type":"message","message":{"role":"user","content":[{"type":"text","text":text}]}});
            std::fs::write(path, format!("{header}{message}\n")).unwrap();
        };
        write(&mine, "My question");
        assert_eq!(newest(&dir, cwd, me, mine_on_screen, &crate::host::LOCAL), Some(mine.clone()));
        // A third pi opened at 6000 starts a session at 6100: not this one's.
        let later = name(6100);
        write(&later, "Another question");
        let other = Binding { screen: Some("Another question"), ..Binding::default() };
        let f = std::fs::File::options().write(true).open(&mine).unwrap();
        f.set_modified(at(5200)).unwrap();
        assert_eq!(newest(&dir, cwd, me, mine_on_screen, &crate::host::LOCAL), Some(mine.clone()));
        assert_eq!(newest(&dir, cwd, at(6000), other, &crate::host::LOCAL), Some(later.clone()));
        write(&later, "My question");
        assert_eq!(newest(&dir, cwd, me, mine_on_screen, &crate::host::LOCAL), None, "same prompt twice");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_second_pi_with_an_empty_editor_does_not_take_the_first_pis_late_session() {
        let home = std::env::temp_dir().join(format!("yzc-pi-two-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let cwd = "/work/proj";
        let dir = home.join(".pi/agent/sessions").join(folder(cwd));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |s: u64| UNIX_EPOCH + Duration::from_secs(s);
        // pi A opened at 1000, pi B at 2000; A sends the first message at 3000.
        let (a, b) = (at(1000), at(2000));
        let as_first = dir.join(format!("{}_a.jsonl", chrono_name(3000)));
        let header = json!({"type": "session", "version": 3, "id": "a", "cwd": cwd}).to_string() + "\n";
        let message = json!({"type":"message","message":{"role":"user","content":"Reply to A only"}});
        std::fs::write(&as_first, header + &message.to_string() + "\n").unwrap();
        let shown = Binding { screen: Some(" Reply to A only \nDone"), ..Binding::default() };
        let wrapped = Binding { screen: Some("  Reply to\n  A only \nDone"), ..Binding::default() };
        let blank = Binding { screen: Some(""), ..Binding::default() };
        assert_eq!(newest(&dir, cwd, a, shown, &crate::host::LOCAL), Some(as_first.clone()));
        assert_eq!(newest(&dir, cwd, a, wrapped, &crate::host::LOCAL), Some(as_first.clone()));
        assert!(!echoed(&as_first, " Reply to\n  B only", &crate::host::LOCAL));
        assert_eq!(newest(&dir, cwd, b, blank, &crate::host::LOCAL), None, "B has not sent anything");
        let argv = json!(["pi", "--session-id", "a"]);
        let explicit = Binding { requested: requested(&argv), ..blank };
        assert_eq!(newest(&dir, cwd, a, explicit, &crate::host::LOCAL), Some(as_first));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// pi's file name time for seconds since 1970: 1970-01-01T01-23-20-000Z.
    fn chrono_name(s: u64) -> String {
        let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
        format!("1970-01-01T{h:02}-{m:02}-{sec:02}-000Z")
    }
}
