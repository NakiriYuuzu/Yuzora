//! Codex CLI: ~/.codex/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl, kept open by
//! the codex process, or by the app-server daemon it hands its turns to. Lines are {"timestamp","type","payload"}: response_item
//! (the conversation as the model sees it) and event_msg (turns, token counts).

use crate::agent::Proc;
use crate::chat::{Kind, Log, clip, detail, humanize, short};
use crate::host::{Look, same_dir};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The rollout the agent has open. A subagent's rollout (it names a parent thread) can be
/// open beside it; the newest root thread wins. When its processes hold none, a shared
/// app-server daemon runs its turns (Codex 0.174): the rollout is then the newest root thread
/// for the terminal's folder written since the agent started. Where a process's open files can't
/// be listed (Windows), the Restart Manager says which of the rollouts written since then one
/// of the terminal's processes holds, before that.
pub fn locate(r: &Proc, look: &dyn Look, home: &Path) -> Option<PathBuf> {
    let mut pids = vec![r.pid];
    let open = look.open_paths(r.pid);
    let mut asked = !open.is_empty();
    let mut paths = rollouts(&open);
    if paths.is_empty() {
        // Started through a wrapper (node codex.js), or under the terminal's shell (pwsh → node
        // → codex.exe): a process below holds it.
        for p in r.below(look) {
            let open = look.open_paths(p);
            asked |= !open.is_empty();
            paths.extend(rollouts(&open));
            pids.push(p);
        }
    }
    if let Some(p) = root(paths, look) {
        return Some(p);
    }
    let fresh = fresh(&home.join(".codex/sessions"), crate::agent::since(r, look)?, look);
    if !asked {
        let all: Vec<PathBuf> = fresh.iter().map(|(_, p)| p.clone()).collect();
        if let Some(p) = root(look.held_by(&pids, &all), look) {
            return Some(p);
        }
    }
    pick(&fresh, r.cwd, look)
}

/// The rollouts among a process's open files (a Windows path's slashes either way).
fn rollouts(open: &[String]) -> Vec<PathBuf> {
    open.iter()
        .filter(|p| {
            let p = p.replace('\\', "/");
            p.contains("/sessions/") && p.ends_with(".jsonl")
        })
        .map(PathBuf::from)
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rollout-")))
        .collect()
}

/// Of rollouts, the newest root thread's (else the newest).
fn root(mut paths: Vec<PathBuf>, look: &dyn Look) -> Option<PathBuf> {
    paths.sort();
    paths.dedup();
    let root = |p: &PathBuf| look.first_line(p).is_none_or(|v| v["payload"]["parent_thread_id"].is_null());
    paths.iter().rev().find(|p| root(p)).or(paths.last()).cloned()
}

/// The newest root rollout for cwd written since `since`.
#[cfg(test)]
fn newest(root: &Path, cwd: &str, since: SystemTime, look: &dyn Look) -> Option<PathBuf> {
    pick(&fresh(root, since, look), cwd, look)
}

/// The rollouts written since `since`, newest first, in the last two day folders (a session
/// that started before midnight is in the day before).
fn fresh(root: &Path, since: SystemTime, look: &dyn Look) -> Vec<(SystemTime, PathBuf)> {
    let days = last_dirs(root, 3, look)
        .into_iter()
        .flat_map(|y| last_dirs(&y, 12, look))
        .flat_map(|m| last_dirs(&m, 31, look))
        .take(2);
    let mut out: Vec<(SystemTime, PathBuf)> = days
        .flat_map(|day| look.list(&day))
        .filter(|e| {
            !e.dir
                && e.modified >= since
                && e.path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rollout-") && n.ends_with(".jsonl"))
        })
        .map(|e| (e.modified, e.path))
        .collect();
    out.sort_by(|a, b| b.cmp(a));
    out
}

/// Of fresh rollouts, the newest root thread for cwd. Only first lines are read, newest first.
fn pick(fresh: &[(SystemTime, PathBuf)], cwd: &str, look: &dyn Look) -> Option<PathBuf> {
    let real = look.real(cwd);
    let ours = |v: &Value| {
        let p = &v["payload"];
        v["type"] == "session_meta"
            && p["parent_thread_id"].is_null()
            && p["cwd"].as_str().is_some_and(|c| same_dir(c, cwd) || real.as_deref() == Some(c))
    };
    fresh.iter().find(|(_, p)| look.first_line(p).is_some_and(|v| ours(&v))).map(|(_, p)| p.clone())
}

/// A folder's subfolders, newest name first, at most n.
fn last_dirs(dir: &Path, n: usize, look: &dyn Look) -> Vec<PathBuf> {
    let mut d: Vec<PathBuf> = look.list(dir).into_iter().filter(|e| e.dir).map(|e| e.path).collect();
    d.sort();
    d.into_iter().rev().take(n).collect()
}

pub fn feed(log: &mut Log, line: &str, home: &str, changed: &mut Vec<usize>) {
    let Ok(d) = serde_json::from_str::<Value>(line) else { return };
    let p = &d["payload"];
    match (d["type"].as_str().unwrap_or(""), p["type"].as_str().unwrap_or("")) {
        ("world_state", _) => {
            if let Some(body) = p["state"]["host_skills"]["body"].as_str() {
                log.codex_skills = crate::files::codex_catalog(body);
            }
        }
        ("turn_context", _) => {
            log.effort = p["effort"].as_str().map(str::to_owned);
            if let Some(m) = p["model"].as_str().filter(|m| !m.is_empty()) {
                log.model = Some(m.to_string());
            }
        }
        ("compacted", _) | ("event_msg", "context_compacted") | ("response_item", "compaction") => {
            log.checkpoint(p["summary"].as_str().or_else(|| p["message"].as_str()).unwrap_or_default(), changed);
        }
        ("response_item", "image_generation_call") => {
            log.assistant_images(p, changed);
        }
        ("response_item", "message") => message(log, p, changed),
        ("response_item", "reasoning") => {
            let mut parts: Vec<&str> =
                p["summary"].as_array().into_iter().flatten().filter_map(|s| s["text"].as_str()).collect();
            if parts.is_empty() {
                parts = p["content"].as_array().into_iter().flatten().filter_map(|s| s["text"].as_str()).collect();
            }
            let text = parts.join("\n\n");
            if !text.trim().is_empty() {
                log.append(Kind::Thinking, text.trim(), changed);
            }
        }
        ("response_item", "function_call") => {
            let name = p["name"].as_str().unwrap_or("tool");
            let args: Value = p["arguments"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
            const KEYS: [&str; 8] = ["cmd", "command", "path", "file_path", "query", "url", "task_name", "target"];
            let d = detail(&args, &KEYS, &["message", "justification"], home);
            log.tool(p["call_id"].as_str(), name, &humanize(name), &d, changed);
        }
        ("response_item", "custom_tool_call") => {
            let name = p["name"].as_str().unwrap_or("tool");
            let input = p["input"].as_str().unwrap_or("");
            let (title, d) = custom_label(name, input, home);
            log.tool(p["call_id"].as_str(), name, &title, &d, changed);
        }
        ("response_item", "web_search_call") => {
            let id = p["id"].as_str().unwrap_or("");
            let q = short(p["action"]["query"].as_str().unwrap_or(""), home);
            log.tool(Some(id), "web_search", "Web search", &q, changed);
            log.settle(Some(id), false, "", changed);
        }
        ("response_item", "function_call_output" | "custom_tool_call_output") => {
            let (failed, out) = output(&p["output"]);
            log.result(p["call_id"].as_str(), failed, &out, &p["output"], changed);
        }
        ("event_msg", "task_started") => {
            log.turn_open = true;
            if let Some(w) = p["model_context_window"].as_u64() {
                log.usage.win = Some(w);
            }
        }
        ("event_msg", "task_complete") => {
            if let Some(e) = p["error"]["message"].as_str() {
                log.push(Kind::Error, &clip(e.trim(), 600), changed);
            }
            log.turn_open = false;
        }
        ("event_msg", "turn_aborted") => {
            log.settle_all(changed);
            log.turn_open = false;
        }
        ("event_msg", "error") => {
            if let Some(e) = p["message"].as_str() {
                log.push(Kind::Error, &clip(e.trim(), 600), changed);
            }
        }
        ("event_msg", "token_count") => token_count(log, p),
        _ => {}
    }
}

/// What the person typed is a user message whose part is "user.text"; the other
/// user messages are instructions Codex adds (AGENTS.md, the environment).
fn message(log: &mut Log, p: &Value, changed: &mut Vec<usize>) {
    let parts = p["content"].as_array().map(Vec::as_slice).unwrap_or_default();
    match p["role"].as_str() {
        Some("developer") => {
            for part in parts {
                if let Some(items) = part["text"].as_str().and_then(crate::files::codex_catalog) {
                    log.codex_skills = Some(items);
                }
            }
        }
        Some("user") => {
            let kinds = p["internal_chat_message_metadata_passthrough"]["content_item_kinds"].as_array();
            let typed: Vec<&Value> = parts
                .iter()
                .enumerate()
                .filter(|(i, part)| match kinds {
                    Some(k) => k.get(*i).and_then(Value::as_str).is_some_and(|k| k.starts_with("user.")),
                    None => {
                        part["type"] == "input_image"
                            || part["text"]
                                .as_str()
                                .is_some_and(|t| !t.starts_with('<') && !t.starts_with("# AGENTS.md"))
                    }
                })
                .map(|(_, part)| part)
                .collect();
            // A clipboard image is wrapped in two internal text parts. Do
            // not display the temporary path or open that path ourselves.
            let text: Vec<&str> = typed
                .iter()
                .enumerate()
                .filter_map(|(i, part)| {
                    let s = part["text"].as_str()?;
                    if (s.trim_start().starts_with("<image ")
                        && typed.get(i + 1).is_some_and(|p| p["type"] == "input_image"))
                        || (s.trim() == "</image>" && i > 0 && typed[i - 1]["type"] == "input_image")
                    {
                        return None;
                    }
                    Some(s)
                })
                .collect();
            log.user_message(text.join("\n").trim(), typed.into_iter(), changed);
        }
        Some("assistant") => {
            let text: Vec<&str> = parts.iter().filter_map(|x| x["text"].as_str()).collect();
            let text = text.join("\n");
            if !text.trim().is_empty() {
                log.append(Kind::Assistant, text.trim(), changed);
            }
            log.assistant_images(&p["content"], changed);
        }
        _ => {}
    }
}

/// exec runs a script that calls tools; its first command says what it does.
fn custom_label(name: &str, input: &str, home: &str) -> (String, String) {
    match name {
        "exec" => {
            let n = input.matches("exec_command(").count();
            let title = match n {
                0 => "Run script".to_string(),
                1 => "Run command".to_string(),
                n => format!("Run {n} commands"),
            };
            let cmd =
                first_cmd(input).unwrap_or_else(|| input.lines().find(|l| !l.trim().is_empty()).unwrap_or("").into());
            (title, short(&cmd, home))
        }
        "apply_patch" => {
            let file = input.lines().find_map(|l| {
                ["*** Update File: ", "*** Add File: ", "*** Delete File: "].iter().find_map(|p| l.strip_prefix(p))
            });
            ("Edit files".into(), short(file.unwrap_or(""), home))
        }
        _ => (humanize(name), short(input, home)),
    }
}

/// The string after the first cmd: in a script, unescaped.
fn first_cmd(code: &str) -> Option<String> {
    let rest = code[code.find("cmd:")? + 4..].trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let mut out = String::new();
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            c if c == quote => return Some(out),
            c => out.push(c),
        }
    }
    None
}

/// (failed, text) of a call's output: a string, content parts, or a JSON string with
/// {"output", "metadata": {"exit_code"}} from older Codex.
fn output(v: &Value) -> (bool, String) {
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    if let Ok(o) = serde_json::from_str::<Value>(&text)
        && o.is_object()
        && o["output"].is_string()
    {
        let code = o["metadata"]["exit_code"].as_i64().unwrap_or(0);
        return (code != 0 || o["success"] == false, o["output"].as_str().unwrap_or("").to_string());
    }
    // exec: "Script completed\nWall time 0.2 seconds\nOutput:\n…"
    let failed = text.starts_with("Script") && !text.starts_with("Script completed");
    let body = match text.find("\nOutput:\n") {
        Some(i) if text[..i].lines().count() <= 3 => text[i + "\nOutput:\n".len()..].to_string(),
        _ => text,
    };
    (failed, body)
}

fn token_count(log: &mut Log, p: &Value) {
    let info = &p["info"];
    // input_tokens counts the cached part too (cached_input_tokens is a subset).
    if let Some(input) = info["last_token_usage"]["input_tokens"].as_u64() {
        log.usage.ctx = Some(input);
    }
    if let Some(w) = info["model_context_window"].as_u64() {
        log.usage.win = Some(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{ToolState, Usage};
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

    fn at(ty: &str, payload: Value) -> Value {
        json!({"timestamp": "2026-11-13T01:53:31.000Z", "type": ty, "payload": payload})
    }

    fn passthrough(kinds: &[&str]) -> Value {
        json!({"turn_id": "t1", "content_item_kinds": kinds})
    }

    #[test]
    fn a_turn_with_reasoning_a_tool_and_an_answer() {
        let log = run(&[
            at("session_meta", json!({"id": "s1", "session_id": "s1", "cwd": "/tmp/p", "cli_version": "0.174.0"})),
            at("event_msg", json!({"type": "task_started", "turn_id": "t1", "model_context_window": 428_000})),
            at("turn_context", json!({"turn_id": "t1", "cwd": "/tmp/p", "model": "gpt-6.2-astra"})),
            at(
                "response_item",
                json!({"type": "message", "role": "user", "content": [
                {"type": "input_text", "text": "# AGENTS.md instructions\n<INSTRUCTIONS>…"},
                {"type": "input_text", "text": "<environment_context>…</environment_context>"}],
                "internal_chat_message_metadata_passthrough": passthrough(&["agents_md.instructions", "environments.environment_context"])}),
            ),
            at(
                "response_item",
                json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Run curl"}],
                "internal_chat_message_metadata_passthrough": passthrough(&["user.text"])}),
            ),
            at(
                "event_msg",
                json!({"type": "item_completed", "item": {"type": "UserMessage", "content": [{"type": "text", "text": "Run curl"}]}}),
            ),
            at(
                "response_item",
                json!({"type": "reasoning", "summary": [{"type": "summary_text", "text": "**Running the command**"}],
                "encrypted_content": "gAAAA"}),
            ),
            at(
                "response_item",
                json!({"type": "custom_tool_call", "status": "completed", "call_id": "call_1", "name": "exec",
                "input": "text(await tools.exec_command({cmd:\"curl -sI https://example.com | head -1\",max_output_tokens:2000}));"}),
            ),
            at(
                "response_item",
                json!({"type": "custom_tool_call_output", "call_id": "call_1", "output": [
                {"type": "input_text", "text": "Script completed\nWall time 0.2 seconds\nOutput:\n"},
                {"type": "input_text", "text": "HTTP/2 200"}]}),
            ),
            at(
                "response_item",
                json!({"type": "message", "role": "assistant", "phase": "final_answer",
                "content": [{"type": "output_text", "text": "HTTP/2 200", "annotations": []}]}),
            ),
            at(
                "event_msg",
                json!({"type": "token_count", "info": {
                "last_token_usage": {"input_tokens": 29_047, "cached_input_tokens": 6912, "output_tokens": 273, "total_tokens": 29_320},
                "model_context_window": 428_000},
                "rate_limits": {"limit_id": "codex", "primary": {"used_percent": 77.0, "window_minutes": 10_080, "resets_at": 1_794_964_597_u64},
                    "secondary": {"used_percent": 3.5, "window_minutes": 300, "resets_at": 1_794_540_000_u64}}}),
            ),
            at("event_msg", json!({"type": "task_complete", "turn_id": "t1", "last_agent_message": "HTTP/2 200"})),
        ]);
        let kinds: Vec<Kind> = log.entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [Kind::User, Kind::Thinking, Kind::Tools, Kind::Assistant]);
        assert_eq!(log.entries[0].text, "Run curl");
        assert_eq!(log.entries[1].text, "**Running the command**");
        let t = &log.entries[2].tools[0];
        assert_eq!((t.title.as_str(), t.detail.as_str()), ("Run command", "curl -sI https://example.com | head -1"));
        assert_eq!((t.state, t.out.as_str()), (ToolState::Done, "HTTP/2 200"));
        assert!(!log.turn_open);
        assert_eq!(log.model.as_deref(), Some("gpt-6.2-astra"));
        assert_eq!(log.usage, Usage { ctx: Some(29_047), win: Some(428_000) });
    }

    #[test]
    fn a_turn_ended_by_an_error_and_one_cut_short() {
        let log = run(&[
            at("event_msg", json!({"type": "task_started", "turn_id": "t1"})),
            at(
                "response_item",
                json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": "hi"}],
                "internal_chat_message_metadata_passthrough": passthrough(&["user.text"])}),
            ),
            at(
                "event_msg",
                json!({"type": "token_count", "info": null, "rate_limits": {"primary": null, "secondary": null}}),
            ),
            at(
                "event_msg",
                json!({"type": "task_complete", "error": {"message": "You've hit your usage limit.", "codex_error_info": "usage_limit_exceeded"}}),
            ),
            at("event_msg", json!({"type": "task_started", "turn_id": "t2"})),
            at(
                "response_item",
                json!({"type": "function_call", "call_id": "c2", "name": "spawn_agent", "namespace": "collaboration",
                "arguments": "{\"task_name\":\"ssh_check\",\"message\":\"gAAAA\"}"}),
            ),
            at("event_msg", json!({"type": "turn_aborted", "reason": "interrupted"})),
        ]);
        let kinds: Vec<Kind> = log.entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [Kind::User, Kind::Error, Kind::Tools]);
        assert_eq!(log.entries[1].text, "You've hit your usage limit.");
        let t = &log.entries[2].tools[0];
        assert_eq!((t.title.as_str(), t.detail.as_str(), t.state), ("Spawn agent", "ssh_check", ToolState::Done));
        assert!(!log.turn_open);
        assert_eq!(log.usage, Usage::default());
    }

    #[test]
    fn outputs_read_old_and_new_shapes() {
        assert_eq!(
            output(&json!("{\"output\":\"no such file\",\"metadata\":{\"exit_code\":1}}")),
            (true, "no such file".into())
        );
        assert_eq!(output(&json!("plain")), (false, "plain".into()));
        assert_eq!(first_cmd("tools.exec_command({cmd:'a \\'b\\''})"), Some("a 'b'".into()));
        assert_eq!(
            custom_label("apply_patch", "*** Begin Patch\n*** Update File: /Users/me/x.rs\n@@", "/Users/me").1,
            "~/x.rs"
        );
    }

    /// Bug: Codex 0.174 hands its turns to an app-server daemon, which holds the rollout,
    /// so the terminal's own process had none open and the chat stayed empty.
    #[test]
    fn a_rollout_held_elsewhere_is_the_newest_root_thread_for_the_folder() {
        let root = std::env::temp_dir().join(format!("yzc-codex-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (old_day, day) = (root.join("2026/12/08"), root.join("2026/12/09"));
        std::fs::create_dir_all(&old_day).unwrap();
        std::fs::create_dir_all(&day).unwrap();
        let since = SystemTime::now() - Duration::from_secs(60);
        let write = |dir: &Path, name: &str, payload: serde_json::Value, age: u64| {
            let path = dir.join(format!("rollout-{name}.jsonl"));
            std::fs::write(&path, json!({"type": "session_meta", "payload": payload}).to_string() + "\n").unwrap();
            let f = std::fs::File::options().write(true).open(&path).unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
            path
        };
        assert_eq!(newest(&root, "/tmp/p", since, &crate::host::LOCAL), None, "nothing yet");
        write(&day, "before", json!({"cwd": "/tmp/p"}), 600);
        write(&day, "other", json!({"cwd": "/tmp/q"}), 1);
        write(&day, "sub", json!({"cwd": "/tmp/p", "parent_thread_id": "x"}), 1);
        assert_eq!(newest(&root, "/tmp/p", since, &crate::host::LOCAL), None, "older, another folder's, a subagent's");
        let yesterday = write(&old_day, "late", json!({"cwd": "/tmp/p"}), 20);
        assert_eq!(newest(&root, "/tmp/p", since, &crate::host::LOCAL), Some(yesterday), "started before midnight");
        let mine = write(&day, "mine", json!({"cwd": "/tmp/p"}), 5);
        assert_eq!(newest(&root, "/tmp/p", since, &crate::host::LOCAL), Some(mine));
        let _ = std::fs::remove_dir_all(&root);
    }
}
