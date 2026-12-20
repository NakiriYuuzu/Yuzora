//! Claude Code: ~/.claude/projects/<dir>/<sessionId>.jsonl, one line per message
//! block (thinking, text, a tool call), tool results as user lines, plus lines
//! that are not for people (attachments, API requests, snapshots).
//!
//! The running process names its conversation in ~/.claude/sessions/<pid>.json.

use crate::agent::Proc;
use crate::chat::{Kind, Log, clip, detail, humanize, plain, tag};
use crate::host::Look;
use serde_json::Value;
use std::path::{Path, PathBuf};

const WINDOW: u64 = 200_000;
const WINDOW_1M: u64 = 1_000_000;

/// The file that names a process's conversation; it changes on /clear and /resume.
pub fn session_file(pid: i64, home: &Path) -> PathBuf {
    home.join(".claude/sessions").join(format!("{pid}.json"))
}

/// The sessions file names the conversation: the process's own, or, under the terminal's shell
/// (Windows, where the core can't tell the foreground), the one of the Claude below it, so two
/// Claudes in one folder each get their own. A Claude that is the terminal's own process and has
/// no sessions file yet (it is starting) has no conversation: the folder's newest could be another
/// Claude's. Where no sessions file names one, and the process can't be asked about or the
/// terminal's is its shell, the newest transcript of the folder's project written since the
/// terminal was made.
pub fn locate(r: &Proc, look: &dyn Look, home: &Path) -> Option<PathBuf> {
    if let Some(text) = look.read(&session_file(r.pid, home)) {
        return named(&text, home, look);
    }
    if r.own {
        if look.process_start(r.pid).is_some() {
            return None;
        }
    } else {
        let files: Vec<PathBuf> = look.descendants(r.pid).into_iter().map(|p| session_file(p, home)).collect();
        if let Some(t) = look.read_all(&files).into_iter().flatten().find_map(|t| named(&t, home, look)) {
            return Some(t);
        }
    }
    let since = r.born?.checked_sub(std::time::Duration::from_secs(2))?;
    let newest = |dir: &Path| {
        look.list(dir)
            .into_iter()
            .filter(|e| !e.dir && e.modified >= since && e.path.extension().is_some_and(|x| x == "jsonl"))
            .max_by_key(|e| e.modified)
            .map(|e| e.path)
    };
    let root = home.join(".claude/projects");
    let name = project(r.cwd);
    newest(&root.join(&name)).or_else(|| {
        // Claude names it from the folder as it was given ("C:\\Proj" is "C--Proj"); the terminal may
        // say it in another case ("c:\\proj").
        let dir = look.list(&root).into_iter().find(|e| {
            e.dir && e.path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n != name && n.eq_ignore_ascii_case(&name))
        })?;
        newest(&dir.path)
    })
}

/// The transcript a sessions file names.
fn named(text: &str, home: &Path, look: &dyn Look) -> Option<PathBuf> {
    let v: Value = serde_json::from_str(text).ok()?;
    transcript(home, v["sessionId"].as_str()?, look)
}

/// The sessions files to watch: the process's own, or, under the terminal's shell, those of
/// the processes below it that have one (else all of theirs: a Claude starting writes one).
pub fn side_files(r: &Proc, look: &dyn Look, home: &Path) -> Vec<PathBuf> {
    let own = session_file(r.pid, home);
    if r.own {
        return vec![own];
    }
    let mut files = vec![own];
    files.extend(look.descendants(r.pid).into_iter().map(|p| session_file(p, home)));
    let there: Vec<PathBuf> =
        files.iter().zip(look.read_all(&files)).filter(|(_, t)| t.is_some()).map(|(f, _)| f.clone()).collect();
    if there.is_empty() { files } else { there }
}

/// Claude Code's folder name for a project: the cwd (without Windows' `\\?\` and a trailing
/// separator, as Claude is given it) with every character but a letter or digit as "-".
fn project(cwd: &str) -> String {
    let p = crate::host::plain(cwd);
    let t = p.trim_end_matches(['/', '\\']);
    // A root keeps its separator ("/", "C:\\").
    let t = if t.len() < p.len() && (t.is_empty() || t.ends_with(':')) { &p[..t.len() + 1] } else { t };
    t.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// projects/*/<id>.jsonl; the folder name is Claude's own slug of the cwd, so it is looked up, not derived.
pub fn transcript(home: &Path, id: &str, look: &dyn Look) -> Option<PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    look.each(&home.join(".claude/projects"), &format!("{id}.jsonl"))
        .into_iter()
        .filter(|e| !e.dir)
        .max_by_key(|e| e.modified)
        .map(|e| e.path)
}

pub fn feed(log: &mut Log, line: &str, home: &str, changed: &mut Vec<usize>) {
    // Most bytes are in lines that are not for people; their type comes first.
    if let Some(rest) = line.strip_prefix("{\"type\":\"") {
        let ty = rest.split('"').next().unwrap_or("");
        if !matches!(ty, "user" | "assistant" | "system" | "api-request") {
            return;
        }
    }
    let Ok(d) = serde_json::from_str::<Value>(line) else { return };
    if d["isSidechain"] == true
        || (d["isMeta"] == true && d["isCompactSummary"] != true && d["subtype"] != "compact_boundary")
    {
        return;
    }
    match d["type"].as_str().unwrap_or("") {
        "user" => user(log, &d, changed),
        "assistant" => assistant(log, &d, home, changed),
        "system" if d["subtype"] == "compact_boundary" => log.checkpoint("", changed),
        "system" if d["subtype"] == "turn_duration" => log.turn_open = false,
        "api-request" if says_1m(&d["params"]) => log.usage.win = Some(WINDOW_1M),
        _ => {}
    }
}

fn user(log: &mut Log, d: &Value, changed: &mut Vec<usize>) {
    let content = &d["message"]["content"];
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let results: Vec<&Value> = blocks.iter().filter(|b| b["type"] == "tool_result").collect();
    if !results.is_empty() {
        for r in results {
            let out = plain(&r["content"]);
            log.result(r["tool_use_id"].as_str(), r["is_error"] == true, &out, &r["content"], changed);
        }
        if blocks.iter().any(|b| b["text"].as_str().is_some_and(|t| t.starts_with("[Request interrupted"))) {
            stop(log, changed);
        }
        return;
    }
    let text = plain(content);
    let text = text.trim();
    if d["isCompactSummary"] == true {
        log.checkpoint(text, changed);
        return;
    }
    if text.starts_with("[Request interrupted") {
        stop(log, changed);
    } else if text.starts_with("<local-command-stdout>") || text.starts_with("<local-command-stderr>") {
        // A built-in command (/model, /clear …) answered on its own.
        log.turn_open = false;
    } else if text.starts_with("<command-name>") || text.starts_with("<command-message>") {
        let name = tag(text, "command-name").unwrap_or("").trim();
        let args = tag(text, "command-args").unwrap_or("").trim();
        let slash = if name.starts_with('/') { "" } else { "/" };
        log.user(format!("{slash}{name} {args}").trim(), changed);
    } else if let Some(cmd) = tag(text, "bash-input") {
        // ! runs a shell command; no turn for the model.
        log.push(Kind::User, &format!("!{}", cmd.trim()), changed);
    } else if text.starts_with("<bash-stdout>") || text.starts_with("<bash-stderr>") {
    } else if d["origin"]["kind"].as_str().is_some_and(|k| k != "human")
        || text.starts_with("<task-notification>")
        || text.starts_with("<system-reminder>")
    {
        // The harness speaking (a background task ended …): the model answers, the person said nothing.
        log.turn_open = true;
    } else {
        log.user_message(text, blocks.iter(), changed);
    }
}

fn stop(log: &mut Log, changed: &mut Vec<usize>) {
    log.settle_all(changed);
    log.turn_open = false;
}

fn assistant(log: &mut Log, d: &Value, home: &str, changed: &mut Vec<usize>) {
    let m = &d["message"];
    let model = m["model"].as_str().unwrap_or("");
    let synthetic = model == "<synthetic>";
    if !synthetic && !model.is_empty() {
        log.model = Some(model.to_string());
    }
    if d["isApiErrorMessage"] == true {
        let msg = plain(&m["content"]);
        log.push(Kind::Error, &clip(msg.trim(), 600), changed);
        stop(log, changed);
        return;
    }
    for b in m["content"].as_array().map(Vec::as_slice).unwrap_or_default() {
        match b["type"].as_str().unwrap_or("") {
            "thinking" => {
                let t = b["thinking"].as_str().unwrap_or("").trim();
                if !t.is_empty() {
                    log.append(Kind::Thinking, t, changed);
                }
            }
            // A synthetic text is Claude Code's own note ("No response requested."), not the model's.
            "text" if !synthetic => {
                let t = b["text"].as_str().unwrap_or("").trim();
                if !t.is_empty() {
                    log.append(Kind::Assistant, t, changed);
                }
            }
            "image" if !synthetic => {
                log.assistant_images(b, changed);
            }
            "tool_use" | "server_tool_use" => {
                let name = b["name"].as_str().unwrap_or("tool");
                let (title, detail) = label(name, &b["input"], home);
                log.tool(b["id"].as_str(), name, &title, &detail, changed);
            }
            ty if ty.ends_with("_tool_result") => {
                log.result(b["tool_use_id"].as_str(), false, &plain(&b["content"]), &b["content"], changed);
            }
            _ => {}
        }
    }
    let u = &m["usage"];
    if !synthetic && let Some(input) = u["input_tokens"].as_u64() {
        let ctx = input
            .saturating_add(u["cache_creation_input_tokens"].as_u64().unwrap_or(0))
            .saturating_add(u["cache_read_input_tokens"].as_u64().unwrap_or(0));
        log.usage.ctx = Some(ctx);
        let big = ctx > WINDOW || log.usage.win == Some(WINDOW_1M) || model_1m(model);
        log.usage.win = Some(if big { WINDOW_1M } else { WINDOW });
    }
    if !synthetic && matches!(m["stop_reason"].as_str(), Some("end_turn" | "max_tokens" | "refusal")) {
        log.turn_open = false;
    }
}

fn model_1m(model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    m.contains("[1m]") || m.ends_with("-1m")
}

/// An API request on the 1M-token window: the model or a context-1m beta says so.
fn says_1m(params: &Value) -> bool {
    model_1m(params["model"].as_str().unwrap_or(""))
        || params["betas"]
            .as_array()
            .is_some_and(|b| b.iter().any(|x| x.as_str().is_some_and(|s| s.starts_with("context-1m"))))
}

/// A short title (the call's own description when it has one) and the argument people know it by.
fn label(name: &str, input: &Value, home: &str) -> (String, String) {
    let title =
        input["description"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string).unwrap_or_else(|| {
            match name {
                "Read" => "Read file".into(),
                "Write" => "Write file".into(),
                "Edit" | "MultiEdit" => "Edit file".into(),
                "NotebookEdit" => "Edit notebook".into(),
                "Glob" => "Find files".into(),
                "Grep" => "Search".into(),
                "WebFetch" => "Fetch".into(),
                "WebSearch" | "web_search" => "Web search".into(),
                "TodoWrite" => "Update todos".into(),
                // mcp__server__tool
                n => humanize(n.rsplit("__").next().unwrap_or(n)),
            }
        });
    const KEYS: [&str; 9] =
        ["command", "file_path", "notebook_path", "path", "pattern", "url", "query", "skill", "subagent_type"];
    (title, detail(input, &KEYS, &["description"], home))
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

    fn line(ty: &str, message: Value) -> Value {
        json!({"parentUuid": null, "isSidechain": false, "type": ty, "message": message,
            "uuid": "u", "timestamp": "2026-12-08T15:09:06.072Z", "sessionId": "s", "version": "2.1.339"})
    }

    fn reply(content: Value, stop: &str, input: u64) -> Value {
        line(
            "assistant",
            json!({"model": "claude-opus-5-5", "id": "msg_1", "type": "message", "role": "assistant",
            "content": content, "stop_reason": stop,
            "usage": {"input_tokens": input, "cache_creation_input_tokens": 372, "cache_read_input_tokens": 35_572, "output_tokens": 10}}),
        )
    }

    #[test]
    fn a_turn_with_thinking_a_tool_and_an_answer() {
        let mut typed = line("user", json!({"role": "user", "content": "Run curl and reply with what it printed."}));
        typed["origin"] = json!({"kind": "human"});
        let log = run(&[
            json!({"type": "permission-mode", "permissionMode": "default", "sessionId": "s"}),
            typed,
            json!({"type": "attachment", "isSidechain": false, "attachment": {"type": "date", "date": "2026-12-08"}}),
            reply(json!([{"type": "thinking", "thinking": "Run it.", "signature": "x"}]), "tool_use", 2),
            reply(
                json!([{"type": "tool_use", "id": "toolu_1", "name": "Bash",
                "input": {"command": "curl -sI https://example.com | head -1", "description": "Fetch the header"}}]),
                "tool_use",
                2,
            ),
            line(
                "user",
                json!({"role": "user", "content": [{"tool_use_id": "toolu_1", "type": "tool_result",
                "content": "HTTP/2 200", "is_error": false}]}),
            ),
            json!({"type": "api-request-blob", "sessionId": "s", "message": {"role": "user", "content": [{"type": "text", "text": "huge"}]}}),
            reply(json!([{"type": "text", "text": "HTTP/2 200"}]), "end_turn", 2),
            json!({"type": "system", "subtype": "turn_duration", "durationMs": 4098, "isSidechain": false}),
        ]);
        let kinds: Vec<Kind> = log.entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [Kind::User, Kind::Thinking, Kind::Tools, Kind::Assistant]);
        assert_eq!(log.entries[0].text, "Run curl and reply with what it printed.");
        let t = &log.entries[2].tools[0];
        assert_eq!(
            (t.title.as_str(), t.detail.as_str()),
            ("Fetch the header", "curl -sI https://example.com | head -1")
        );
        assert_eq!((t.state, t.out.as_str()), (ToolState::Done, "HTTP/2 200"));
        assert_eq!(log.entries[3].text, "HTTP/2 200");
        assert!(!log.turn_open);
        assert_eq!(log.model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(log.usage.ctx, Some(2 + 372 + 35_572));
        assert_eq!(log.usage.win, Some(200_000));
    }

    #[test]
    fn the_window_is_1m_past_200k_or_when_the_request_says_so() {
        let log = run(&[reply(json!([{"type": "text", "text": "x"}]), "end_turn", 190_000)]);
        assert_eq!((log.usage.ctx, log.usage.win), (Some(225_944), Some(1_000_000)));
        let log = run(&[
            json!({"type": "api-request", "params": {"model": "claude-opus-5-5", "betas": ["context-1m-2025-08-07"]}}),
            reply(json!([{"type": "text", "text": "x"}]), "end_turn", 2),
        ]);
        assert_eq!(log.usage.win, Some(1_000_000));
    }

    #[test]
    fn a_failed_tool_and_lines_not_for_people() {
        let log = run(&[
            reply(
                json!([{"type": "tool_use", "id": "t1", "name": "mcp__codebase-memory__search_graph", "input": {"query": "Hub"}}]),
                "tool_use",
                2,
            ),
            line(
                "user",
                json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "is_error": true,
                "content": [{"type": "text", "text": "no index"}]}]}),
            ),
            {
                let mut v = line("user", json!({"role": "user", "content": "Base directory for this skill"}));
                v["isMeta"] = json!(true);
                v
            },
            {
                let mut v =
                    line("user", json!({"role": "user", "content": "<task-notification>done</task-notification>"}));
                v["origin"] = json!({"kind": "task-notification"});
                v
            },
            {
                let mut v = line(
                    "assistant",
                    json!({"model": "<synthetic>", "role": "assistant", "content": [{"type": "text", "text": "Rate limited"}],
                    "stop_reason": "stop_sequence", "usage": {"input_tokens": 0}}),
                );
                v["isApiErrorMessage"] = json!(true);
                v
            },
            {
                let mut v = line(
                    "assistant",
                    json!({"model": "claude-opus-5-5", "content": [{"type": "text", "text": "from a subagent"}]}),
                );
                v["isSidechain"] = json!(true);
                v
            },
        ]);
        let t = &log.entries[0].tools[0];
        assert_eq!((t.title.as_str(), t.detail.as_str(), t.state), ("Search graph", "Hub", ToolState::Failed));
        assert_eq!(log.entries.len(), 2);
        assert_eq!(log.entries[1].kind, Kind::Error);
        assert_eq!(log.entries[1].text, "Rate limited");
        assert!(!log.turn_open);
        assert_eq!(log.usage.ctx, Some(35_946), "a synthetic message has no usage");
    }

    #[test]
    fn slash_commands_read_as_typed() {
        let log = run(&[
            line(
                "user",
                json!({"role": "user", "content":
                "<command-name>/model</command-name>\n<command-message>model</command-message>\n<command-args>opus</command-args>"}),
            ),
            line(
                "user",
                json!({"role": "user", "content": "<local-command-stdout>Set model to Opus</local-command-stdout>"}),
            ),
        ]);
        assert_eq!(log.entries.len(), 1);
        assert_eq!(log.entries[0].text, "/model opus");
        assert!(!log.turn_open);
    }

    #[test]
    fn locate_follows_the_sessions_file_to_the_transcript() {
        let home = std::env::temp_dir().join(format!("yzc-claude-locate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".claude/sessions")).unwrap();
        std::fs::create_dir_all(home.join(".claude/projects/-tmp-a")).unwrap();
        std::fs::create_dir_all(home.join(".claude/projects/-tmp-b")).unwrap();
        let sid = "9f9786ab-91db-4339-a646-b0b8dada8d60";
        let mine = home.join(".claude/projects/-tmp-b").join(format!("{sid}.jsonl"));
        std::fs::write(&mine, "").unwrap();
        // No such process: its age can't be asked.
        let pid = 2_000_000_042;
        let locate = |born| locate(&Proc { pid, own: true, cwd: "/tmp/b", born }, &crate::host::LOCAL, &home);
        assert_eq!(locate(None), None, "no sessions file, and nothing says when it started");
        let born = Some(std::time::SystemTime::now() - std::time::Duration::from_secs(60));
        assert_eq!(
            locate(born),
            Some(mine.clone()),
            "no sessions file: the folder's newest since its terminal was made"
        );
        std::fs::write(
            session_file(pid, &home),
            json!({"pid": pid, "sessionId": sid, "cwd": "/tmp/b", "status": "idle"}).to_string(),
        )
        .unwrap();
        assert_eq!(locate(None), Some(mine));
        std::fs::write(session_file(pid, &home), json!({"pid": pid, "sessionId": "../../etc/passwd"}).to_string())
            .unwrap();
        assert_eq!(locate(born), None);
        // A Claude that is still starting (alive, no sessions file yet): not the folder's newest.
        let me = i64::from(std::process::id());
        assert_eq!(locate_alive(me, born, &home), None, "a live pid without its sessions file binds nothing");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Windows: the terminal's pid is its shell's (the core can't tell the foreground). The
    /// Claude below it writes the sessions file that names the conversation.
    #[cfg(unix)]
    #[test]
    fn under_the_terminals_shell_the_claude_below_it_names_the_conversation() {
        let home = std::env::temp_dir().join(format!("yzc-claude-below-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".claude/sessions")).unwrap();
        let sid = "4c1e2f3a-91db-4339-a646-b0b8dada8d60";
        let mine = home.join(".claude/projects/-tmp-b").join(format!("{sid}.jsonl"));
        std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
        std::fs::write(&mine, "").unwrap();
        // This process stands for the shell; a child of it for Claude.
        let shell = i64::from(std::process::id());
        let mut claude = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let kid = i64::from(claude.id());
        let r = Proc { pid: shell, own: false, cwd: "/tmp/b", born: None };
        let side = side_files(&r, &crate::host::LOCAL, &home);
        assert!(side.contains(&session_file(kid, &home)), "while none is written, every one below is watched");
        assert_eq!(locate(&r, &crate::host::LOCAL, &home), None, "nothing names it yet");
        std::fs::write(session_file(kid, &home), json!({"pid": kid, "sessionId": sid}).to_string()).unwrap();
        assert_eq!(locate(&r, &crate::host::LOCAL, &home), Some(mine));
        assert_eq!(side_files(&r, &crate::host::LOCAL, &home), [session_file(kid, &home)], "then the one written");
        let _ = claude.kill();
        let _ = claude.wait();
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Bug: Claude names a project from the folder as it was given; the terminal may say it in
    /// another case, with `\\?\` or a trailing separator (Windows).
    #[test]
    fn a_project_is_named_from_the_folder_as_claude_was_given_it() {
        assert_eq!(project("/tmp/b"), "-tmp-b");
        assert_eq!(project("/tmp/b/"), "-tmp-b");
        assert_eq!(project(r"\\?\C:\Users\me\Proj\"), "C--Users-me-Proj");
        assert_eq!(project(r"C:\"), "C--");
        assert_eq!(project("/"), "-");
        let home = std::env::temp_dir().join(format!("yzc-claude-case-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let t = home.join(".claude/projects/C--Users-me-Proj/a.jsonl");
        std::fs::create_dir_all(t.parent().unwrap()).unwrap();
        std::fs::write(&t, "").unwrap();
        let born = Some(std::time::SystemTime::now() - std::time::Duration::from_secs(60));
        let r = Proc { pid: 2_000_000_042, own: false, cwd: r"c:\users\me\proj", born };
        // A case-insensitive disk (macOS, Windows) finds it by the name itself.
        let found = locate(&r, &crate::host::LOCAL, &home).map(|p| p.to_string_lossy().to_lowercase());
        assert_eq!(found, Some(t.to_string_lossy().to_lowercase()));
        let _ = std::fs::remove_dir_all(&home);
    }

    fn locate_alive(pid: i64, born: Option<std::time::SystemTime>, home: &Path) -> Option<PathBuf> {
        locate(&Proc { pid, own: true, cwd: "/tmp/b", born }, &crate::host::LOCAL, home)
    }
}
