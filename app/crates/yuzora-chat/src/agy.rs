//! Antigravity CLI (agy) transcript to chat entries.
//!
//! agy writes ~/.gemini/antigravity-cli/brain/<conversation>/.system_generated/logs/transcript_full.jsonl,
//! one JSON step per line, append-only. A PLANNER_RESPONSE names tool calls; the
//! steps after it (VIEW_FILE, RUN_COMMAND, CODE_ACTION, …) are their results, in order.

use crate::chat::{Kind, Log, clip, humanize, plain};
use crate::host::Look;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The transcript of the conversation an agy process has open, from the files it
/// holds: ~/.gemini/antigravity-cli/{presence,conversations,brain}/<uuid>…
pub fn locate(pid: i64, look: &dyn Look, home: &Path) -> Option<PathBuf> {
    let paths = look.open_paths(pid);
    for dir in ["/antigravity-cli/presence/", "/antigravity-cli/conversations/", "/antigravity-cli/brain/"] {
        for p in &paths {
            if let Some(i) = p.find(dir) {
                let id: String =
                    p[i + dir.len()..].chars().take_while(|c| c.is_ascii_hexdigit() || *c == '-').collect();
                if id.len() == 36 {
                    return Some(
                        home.join(".gemini/antigravity-cli/brain")
                            .join(id)
                            .join(".system_generated/logs/transcript_full.jsonl"),
                    );
                }
            }
        }
    }
    None
}

/// Feeds one transcript line; pushes the indexes of entries it added or changed.
pub fn feed(log: &mut Log, line: &str, home: &str, changed: &mut Vec<usize>) {
    let Ok(d) = serde_json::from_str::<Value>(line) else { return };
    let ty = d["type"].as_str().unwrap_or("");
    match ty {
        "USER_INPUT" => log.user(&user_text(&plain(&d["content"])), changed),
        "PLANNER_RESPONSE" => {
            if let Some(m) = d["model"].as_str().filter(|m| !m.is_empty()) {
                log.model = Some(m.to_string());
            }
            if let Some(input) = d["input_tokens"].as_u64() {
                log.usage.ctx = Some(input.saturating_add(d["cache_read_tokens"].as_u64().unwrap_or(0)));
            }
            let thinking = d["thinking"].as_str().unwrap_or("").trim();
            if !thinking.is_empty() {
                log.append(Kind::Thinking, thinking, changed);
            }
            let calls = d["tool_calls"].as_array().cloned().unwrap_or_default();
            let content = plain(&d["content"]);
            let content = content.trim();
            if !content.is_empty() {
                log.append(Kind::Assistant, content, changed);
                if calls.is_empty() {
                    log.turn_open = false;
                }
            }
            for call in &calls {
                tool_call(log, call, home, changed);
            }
        }
        "ERROR_MESSAGE" => {
            let raw = d["error"].as_str().map(str::to_string).unwrap_or_else(|| plain(&d["content"]));
            let msg = clip(raw.trim(), 600);
            if let Some(i) = log.last_is(Kind::Error) {
                // A retry's error replaces the one before it.
                log.entries[i].text = msg;
                changed.push(i);
            } else {
                log.push(Kind::Error, &msg, changed);
            }
            if retries_left(&raw) == 0 {
                log.settle_all(changed);
                log.turn_open = false;
            }
        }
        "CHECKPOINT" => {
            let summary = checkpoint_summary(&plain(&d["content"]));
            log.push(Kind::Checkpoint, &clip(&summary, 4000), changed);
        }
        "EPHEMERAL_MESSAGE" | "CONVERSATION_HISTORY" | "SYSTEM_MESSAGE" => {}
        _ if ty == "GENERIC" || d["source"] == "MODEL" => tool_result(log, &d, changed),
        _ => {}
    }
}

fn tool_call(log: &mut Log, call: &Value, home: &str, changed: &mut Vec<usize>) {
    let name = call["name"].as_str().unwrap_or("tool");
    let args = match &call["args"] {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        v => v.clone(),
    };
    let title = args["toolSummary"]
        .as_str()
        .or(args["toolAction"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| humanize(name));
    const KEYS: [&str; 9] =
        ["CommandLine", "AbsolutePath", "TargetFile", "DirectoryPath", "SearchPath", "Query", "Url", "Path", "File"];
    let detail = crate::chat::detail(&args, &KEYS, &["toolAction", "toolSummary"], home);
    log.tool(None, name, &title, &detail, changed);
}

/// agy names no call: a result answers the oldest call still waiting.
fn tool_result(log: &mut Log, d: &Value, changed: &mut Vec<usize>) {
    let failed = matches!(d["status"].as_str(), Some("ERROR" | "INVALID" | "CANCELED" | "CANCELLED"))
        || d["error"].as_str().is_some_and(|e| !e.is_empty());
    let raw = if failed && d["error"].is_string() {
        d["error"].as_str().unwrap_or("").to_string()
    } else {
        plain(&d["content"])
    };
    log.settle(None, failed, &clean_output(&raw), changed);
}

/// The words the person typed, out of agy's wrapper tags.
fn user_text(raw: &str) -> String {
    if let (Some(a), Some(b)) = (raw.find("<USER_REQUEST>"), raw.find("</USER_REQUEST>"))
        && b > a
    {
        return raw[a + "<USER_REQUEST>".len()..b].trim().to_string();
    }
    let mut s = raw.to_string();
    for tag in ["ADDITIONAL_METADATA", "USER_SETTINGS_CHANGE", "CONTEXT_SUMMARY"] {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        while let (Some(a), Some(b)) = (s.find(&open), s.find(&close)) {
            if b < a {
                break;
            }
            s.replace_range(a..b + close.len(), "");
        }
    }
    s.trim().to_string()
}

fn retries_left(msg: &str) -> u32 {
    msg.find("Retries remaining:")
        .and_then(|i| msg[i + "Retries remaining:".len()..].split_whitespace().next())
        .and_then(|n| n.trim_end_matches('.').parse().ok())
        .unwrap_or(0)
}

fn checkpoint_summary(s: &str) -> String {
    s.lines()
        .filter(|l| {
            let t = l.trim();
            let marker = t.starts_with("{{") && t.ends_with("}}");
            !marker && !t.starts_with("**The earlier parts of this conversation")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn clean_output(s: &str) -> String {
    let body: Vec<&str> = s
        .lines()
        .filter(|l| !l.starts_with("Created At:") && !l.starts_with("Completed At:"))
        .map(|l| l.trim_start_matches('\t'))
        .collect();
    body.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ToolState;
    use serde_json::json;

    fn run(lines: &[Value]) -> Log {
        let mut log = Log::default();
        let mut ch = Vec::new();
        for l in lines {
            feed(&mut log, &l.to_string(), "/Users/me", &mut ch);
        }
        log
    }

    fn user(i: u64, text: &str) -> Value {
        json!({"step_index": i, "type": "USER_INPUT", "source": "USER_EXPLICIT", "status": "DONE", "created_at": "2026-12-08T10:00:00Z",
            "content": format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nlocal time\n</ADDITIONAL_METADATA>")})
    }

    #[test]
    fn a_message_is_what_the_person_typed() {
        let p = run(&[user(0, "implement @specs.md")]);
        assert_eq!(p.entries.len(), 1);
        assert_eq!(p.entries[0].kind, Kind::User);
        assert_eq!(p.entries[0].text, "implement @specs.md");
        assert!(p.turn_open);
    }

    #[test]
    fn tool_results_pair_with_their_calls_in_order() {
        let p = run(&[
            user(0, "go"),
            json!({"step_index": 1, "type": "PLANNER_RESPONSE", "source": "MODEL", "thinking": "**Plan**",
            "tool_calls": [
                {"name": "view_file", "args": "{\"AbsolutePath\":\"/Users/me/a/specs.md\",\"toolSummary\":\"Viewing specs.md\"}"},
                {"name": "run_command", "args": {"CommandLine": "ls -la"}}
            ]}),
            json!({"step_index": 2, "type": "VIEW_FILE", "source": "MODEL", "status": "DONE",
                "content": "Created At: x\nCompleted At: y\nFile Path: specs\n1: hello"}),
            json!({"step_index": 3, "type": "RUN_COMMAND", "source": "MODEL", "status": "ERROR", "error": "exit 1", "content": "boom"}),
        ]);
        let kinds: Vec<Kind> = p.entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [Kind::User, Kind::Thinking, Kind::Tools]);
        let tools = &p.entries[2].tools;
        assert_eq!(tools[0].title, "Viewing specs.md");
        assert_eq!(tools[0].detail, "~/a/specs.md");
        assert_eq!(tools[0].state, ToolState::Done);
        assert_eq!(tools[0].out, "File Path: specs\n1: hello");
        assert_eq!(tools[1].title, "Run command");
        assert_eq!(tools[1].detail, "ls -la");
        assert_eq!(tools[1].state, ToolState::Failed);
        assert_eq!(tools[1].out, "exit 1");
        assert!(p.turn_open);
    }

    #[test]
    fn a_final_answer_closes_the_turn_and_its_tokens_are_the_context() {
        let p = run(&[
            user(0, "hi"),
            json!({"step_index": 1, "type": "PLANNER_RESPONSE", "source": "MODEL", "model": "gemini-4-hydrogen-low",
                "input_tokens": 2204, "cache_read_tokens": 14385, "output_tokens": 49, "content": "Hello!"}),
        ]);
        assert_eq!(p.entries[1].kind, Kind::Assistant);
        assert!(!p.turn_open);
        assert_eq!(p.model.as_deref(), Some("gemini-4-hydrogen-low"));
        assert_eq!(p.usage.ctx, Some(16_589));
        assert_eq!(p.usage.win, None);
    }

    #[test]
    fn a_retried_error_replaces_the_last_and_the_last_retry_ends_the_turn() {
        let e = |i, n: u32| {
            json!({"step_index": i, "type": "ERROR_MESSAGE", "source": "SYSTEM",
            "error": format!("There was a problem.\nRetries remaining: {n}")})
        };
        let p = run(&[user(0, "x"), e(1, 4), e(2, 3)]);
        assert_eq!(p.entries.len(), 2);
        assert!(p.entries[1].text.ends_with("Retries remaining: 3"));
        assert!(p.turn_open);
        let p = run(&[user(0, "x"), e(1, 0)]);
        assert!(!p.turn_open);
    }

    #[test]
    fn a_new_message_settles_tools_that_never_answered() {
        let p = run(&[
            user(0, "x"),
            json!({"step_index": 1, "type": "PLANNER_RESPONSE", "source": "MODEL", "tool_calls": [{"name": "list_dir", "args": "{}"}]}),
            user(2, "stop"),
        ]);
        assert_eq!(p.entries[1].tools[0].state, ToolState::Done);
        assert_eq!(p.entries.len(), 3);
    }

    #[test]
    fn steps_that_are_not_for_people_are_left_out() {
        let p = run(&[
            json!({"step_index": 0, "type": "CONVERSATION_HISTORY", "source": "SYSTEM", "content": "# history"}),
            json!({"step_index": 1, "type": "EPHEMERAL_MESSAGE", "source": "SYSTEM", "content": "x"}),
            json!({"step_index": 2, "type": "CHECKPOINT", "source": "SYSTEM",
                "content": "{{ CHECKPOINT 0 }}\n **The earlier parts of this conversation have been truncated.**\n\n# USER Objective:\nShip it"}),
        ]);
        assert_eq!(p.entries.len(), 1);
        assert_eq!(p.entries[0].kind, Kind::Checkpoint);
        assert_eq!(p.entries[0].text, "# USER Objective:\nShip it");
    }
}
