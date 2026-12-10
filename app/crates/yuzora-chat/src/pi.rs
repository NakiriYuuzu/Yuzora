//! pi: ~/.pi/agent/sessions/--<cwd with / as ->--/<ISO time>_<id>.jsonl. The first
//! line is {"type":"session","cwd",…}; then model changes, messages (user,
//! assistant with thinking/text/toolCall, toolResult) and compactions.
//!
//! pi keeps no session file open, so the session is the file for the terminal's
//! folder that was started (or written) since the process started. Another pi in
//! the same folder writes there too: a session started after it is its, and one
//! started before both (its own, or one resumed) is only taken by a pi alone there.
//! A pi with no message yet has no file: none is the answer then.
//!
//! What this can't tell: two pis opened in a folder before either wrote. The first
//! session started after the second opened is taken for the second's, though the
//! first may have written it: the first then shows none, the second the first's.

use crate::agent::Proc;
use crate::chat::{Kind, Log, clip, detail, humanize, plain, utc_ms};
use crate::host::{Look, same_dir};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// rivals: when the other live pis in the folder started (as [`crate::agent::since`] says).
pub fn locate(r: &Proc, look: &dyn Look, home: &Path, rivals: &[SystemTime]) -> Option<PathBuf> {
    let since = crate::agent::since(r, look)?;
    let cwd = r.cwd;
    let root = home.join(".pi/agent/sessions");
    let real = look.real(cwd);
    std::iter::once(cwd)
        .chain(real.as_deref().filter(|r| *r != cwd))
        .find_map(|c| newest(&root.join(folder(c)), c, since, rivals, look))
}

/// pi's own name for a folder's sessions.
pub fn folder(cwd: &str) -> String {
    let c = cwd.strip_prefix(['/', '\\']).unwrap_or(cwd);
    format!("--{}--", c.replace(['/', '\\', ':'], "-"))
}

/// The most recently written session in dir for cwd that was started or written since `since`,
/// and is not a rival's (see the module's note). Only the first lines of those are read.
pub fn newest(dir: &Path, cwd: &str, since: SystemTime, rivals: &[SystemTime], look: &dyn Look) -> Option<PathBuf> {
    let ms = |t: &SystemTime| t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as u64);
    let since_ms = ms(&since)?;
    let rivals: Vec<u64> = rivals.iter().filter_map(ms).collect();
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for e in look.list(dir) {
        let Some(name) = e.path.file_name().and_then(|n| n.to_str()).filter(|n| n.ends_with(".jsonl")) else {
            continue;
        };
        let started = name.split('_').next().and_then(utc_ms).unwrap_or(0);
        if e.dir || started < since_ms && e.modified < since {
            continue;
        }
        // Started before this pi and written since: resumed here (pi -c), or the session another
        // pi in the folder writes. Only a pi alone there can tell.
        if started < since_ms && !rivals.is_empty() {
            continue;
        }
        // Started after a pi that started after this one: that pi's.
        if rivals.iter().any(|&r| r > since_ms && r <= started) {
            continue;
        }
        if best.as_ref().is_some_and(|(t, _)| *t > e.modified) {
            continue;
        }
        if look
            .first_line(&e.path)
            .is_some_and(|v| v["type"] == "session" && v["cwd"].as_str().is_some_and(|c| same_dir(c, cwd)))
        {
            best = Some((e.modified, e.path));
        }
    }
    best.map(|(_, p)| p)
}

pub fn feed(log: &mut Log, line: &str, home: &str, changed: &mut Vec<usize>) {
    let Ok(d) = serde_json::from_str::<Value>(line) else { return };
    match d["type"].as_str().unwrap_or("") {
        "model_change" => {
            if let Some(m) = d["modelId"].as_str().filter(|m| !m.is_empty()) {
                log.model = Some(m.to_string());
            }
        }
        "message" => message(log, &d["message"], home, changed),
        "compaction" => {
            let s = d["summary"].as_str().unwrap_or("").trim();
            if !s.is_empty() {
                log.push(Kind::Checkpoint, &clip(s, 4000), changed);
            }
        }
        _ => {}
    }
}

fn message(log: &mut Log, m: &Value, home: &str, changed: &mut Vec<usize>) {
    match m["role"].as_str().unwrap_or("") {
        "user" => log.user(plain(&m["content"]).trim(), changed),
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
                    "toolCall" => {
                        let name = b["name"].as_str().unwrap_or("tool");
                        const KEYS: [&str; 6] = ["command", "path", "file_path", "pattern", "query", "url"];
                        let d = detail(&b["arguments"], &KEYS, &[], home);
                        log.tool(b["id"].as_str(), name, &title(name), &d, changed);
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
                Some("aborted") => {
                    log.settle_all(changed);
                    log.turn_open = false;
                }
                Some("stop" | "end" | "length") => log.turn_open = false,
                _ => {}
            }
        }
        "toolResult" => {
            let out = plain(&m["content"]);
            log.settle(m["toolCallId"].as_str(), m["isError"] == true, &out, changed);
        }
        _ => {}
    }
}

fn title(name: &str) -> String {
    match name {
        "bash" => "Run command".into(),
        "read" => "Read file".into(),
        "write" => "Write file".into(),
        "edit" => "Edit file".into(),
        "grep" => "Search".into(),
        "find" | "glob" => "Find files".into(),
        "ls" => "List folder".into(),
        n => humanize(n),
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
            feed(&mut log, &l.to_string(), "/Users/me", &mut ch);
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
        assert_eq!((t.title.as_str(), t.detail.as_str()), ("Run command", "curl -sI https://example.com | head -1"));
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
        assert_eq!((t.title.as_str(), t.detail.as_str(), t.state), ("Edit file", "~/a.ts", ToolState::Failed));
        assert!(!log.turn_open);
        assert_eq!(log.usage.ctx, None, "a failed request used nothing");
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
            newest(&dir, cwd, since, &[], &crate::host::LOCAL),
            None,
            "started before the process and not written since"
        );
        let now = "2999-01-01T00-00-00-000Z";
        let fresh = dir.join(format!("{now}_new.jsonl"));
        std::fs::write(&fresh, header(cwd)).unwrap();
        let elsewhere = dir.join(format!("{now}_other.jsonl"));
        std::fs::write(&elsewhere, header("/somewhere/else")).unwrap();
        assert_eq!(newest(&dir, cwd, since, &[], &crate::host::LOCAL), Some(fresh.clone()));
        // pi -c: an old session written to again.
        std::fs::write(&old, header(cwd) + "{}\n").unwrap();
        set_old(&fresh);
        assert_eq!(newest(&dir, cwd, since, &[], &crate::host::LOCAL), Some(old));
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
        let rival = [at(1000)];
        let me = at(5000);
        assert_eq!(newest(&dir, cwd, me, &rival, &crate::host::LOCAL), None, "no message here yet");
        assert_eq!(newest(&dir, cwd, me, &[], &crate::host::LOCAL), Some(theirs.clone()), "alone: pi -c");
        // A message here: a session started after this pi.
        let mine = name(5100);
        std::fs::write(&mine, &header).unwrap();
        assert_eq!(newest(&dir, cwd, me, &rival, &crate::host::LOCAL), Some(mine.clone()));
        // A third pi opened at 6000 starts a session at 6100: not this one's.
        let later = name(6100);
        std::fs::write(&later, &header).unwrap();
        let rivals = [at(1000), at(6000)];
        let f = std::fs::File::options().write(true).open(&mine).unwrap();
        f.set_modified(at(5200)).unwrap();
        assert_eq!(newest(&dir, cwd, me, &rivals, &crate::host::LOCAL), Some(mine));
        assert_eq!(newest(&dir, cwd, at(6000), &[at(1000), me], &crate::host::LOCAL), Some(later));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// The limit the module's note names: what a session's start time can't tell.
    #[test]
    fn two_new_pis_take_a_session_by_when_it_started_not_by_who_wrote_it() {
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
        std::fs::write(&as_first, header).unwrap();
        assert_eq!(newest(&dir, cwd, a, &[b], &crate::host::LOCAL), None, "A's own, taken for B's");
        assert_eq!(newest(&dir, cwd, b, &[a], &crate::host::LOCAL), Some(as_first));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// pi's file name time for seconds since 1970: 1970-01-01T01-23-20-000Z.
    fn chrono_name(s: u64) -> String {
        let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
        format!("1970-01-01T{h:02}-{m:02}-{sec:02}-000Z")
    }
}
