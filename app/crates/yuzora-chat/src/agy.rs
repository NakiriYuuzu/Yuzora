//! Antigravity CLI (agy) transcript to chat entries.
//!
//! agy writes ~/.gemini/antigravity-cli/brain/<conversation>/.system_generated/logs/transcript_full.jsonl,
//! one JSON step per line, append-only. A PLANNER_RESPONSE names tool calls; the
//! steps after it (VIEW_FILE, RUN_COMMAND, CODE_ACTION, …) are their results, in order.

use crate::agent::Proc;
use crate::ask::{Ask, asks};
use crate::chat::{Kind, Log, clip, plain, utc_ms};
use crate::host::{Entry, Look};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Where agy keeps a conversation's transcript, under brain/<conversation>/.
const TRANSCRIPT: &str = ".system_generated/logs/transcript_full.jsonl";
/// How many of the newest presence locks the Restart Manager is asked about.
const LOCKS: usize = 16;

/// The transcript of the conversation an agy process has open, from the files it holds:
/// ~/.gemini/antigravity-cli/{presence,conversations,brain}/<uuid>…. Where a process's open
/// files can't be listed (Windows), which of the newest presence locks a process of the
/// terminal holds (Restart Manager); else the conversation written since it started that names
/// its folder, or the only one.
pub fn locate(r: &Proc, look: &dyn Look, home: &Path) -> Option<PathBuf> {
    let root = home.join(".gemini/antigravity-cli");
    let open = look.open_paths(r.pid);
    if let Some(id) = conversation(&open) {
        return Some(transcript(&root, &id));
    }
    let mut asked = !open.is_empty();
    let mut pids = vec![r.pid];
    // Started through a wrapper (node → agy: its children), or under the terminal's shell
    // (its descendants): agy is a process below it.
    for p in r.below(look) {
        let open = look.open_paths(p);
        if let Some(id) = conversation(&open) {
            return Some(transcript(&root, &id));
        }
        asked |= !open.is_empty();
        pids.push(p);
    }
    if asked {
        // Their own files say: none is open yet. Not a guess from what was written lately.
        return None;
    }
    let mut locks: Vec<Entry> = look
        .list(&root.join("presence"))
        .into_iter()
        .filter(|e| !e.dir && e.path.extension().is_some_and(|x| x == "lock"))
        .collect();
    locks.sort_by_key(|lock| std::cmp::Reverse(lock.modified));
    let locks: Vec<PathBuf> = locks.into_iter().take(LOCKS).map(|e| e.path).collect();
    let held: Vec<String> = look.held_by(&pids, &locks).iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if let Some(id) = conversation(&held) {
        return Some(transcript(&root, &id));
    }
    recent(r, look, &root)
}

/// The conversation a path under presence/, conversations/ or brain/ names.
fn conversation(paths: &[String]) -> Option<String> {
    for dir in ["/antigravity-cli/presence/", "/antigravity-cli/conversations/", "/antigravity-cli/brain/"] {
        for p in paths {
            let p = p.replace('\\', "/");
            if let Some(i) = p.find(dir) {
                let id: String =
                    p[i + dir.len()..].chars().take_while(|c| c.is_ascii_hexdigit() || *c == '-').collect();
                if id.len() == 36 {
                    return Some(id);
                }
            }
        }
    }
    None
}

fn transcript(root: &Path, id: &str) -> PathBuf {
    root.join("brain").join(id).join(TRANSCRIPT)
}

/// Of the transcripts written since the agent started, the newest whose first step names its
/// folder, else the only one; None when that is ambiguous.
fn recent(r: &Proc, look: &dyn Look, root: &Path) -> Option<PathBuf> {
    let since = crate::agent::since(r, look)?;
    let mut fresh: Vec<Entry> =
        look.each(&root.join("brain"), TRANSCRIPT).into_iter().filter(|e| !e.dir && e.modified >= since).collect();
    if fresh.len() == 1 {
        return fresh.pop().map(|e| e.path);
    }
    fresh.sort_by_key(|session| std::cmp::Reverse(session.modified));
    fresh.into_iter().take(8).map(|e| e.path).find(|p| look.first_line(p).is_some_and(|v| names(&v, r.cwd)))
}

/// Whether a step's text names the folder, as a whole path (a Windows one in any case, with either slash).
fn names(step: &Value, cwd: &str) -> bool {
    let cwd = cwd.trim_end_matches(['/', '\\']);
    if cwd.is_empty() {
        return false;
    }
    let windows = crate::host::windows_path(cwd);
    let norm = |s: &str| if windows { s.replace('\\', "/").to_lowercase() } else { s.to_string() };
    let (text, cwd) = (norm(&plain(&step["content"])), norm(cwd));
    text.match_indices(&cwd).any(|(i, _)| {
        text[i + cwd.len()..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.')))
    })
}

/// Feeds one transcript line; pushes the indexes of entries it added or changed.
pub fn feed(log: &mut Log, d: &Value, home: &str, changed: &mut Vec<usize>) {
    let ty = d["type"].as_str().unwrap_or("");
    log.at(d["created_at"].as_str().and_then(utc_ms));
    match ty {
        "USER_INPUT" => {
            let media = ["content", "attachments", "media"].into_iter().flat_map(|key| crate::media::parts(&d[key]));
            log.user_message(&user_text(&plain(&d["content"])), media, changed);
        }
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
            }
            let image = log.assistant_images(&d["content"], changed);
            if (image || !content.is_empty()) && calls.is_empty() {
                log.turn_open = false;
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
            log.checkpoint(&summary, changed);
        }
        "EPHEMERAL_MESSAGE" | "CONVERSATION_HISTORY" | "SYSTEM_MESSAGE" => {}
        _ if ty == "GENERIC" || d["source"] == "MODEL" => tool_result(log, d, changed),
        _ => {}
    }
}

fn tool_call(log: &mut Log, call: &Value, home: &str, changed: &mut Vec<usize>) {
    let name = call["name"].as_str().unwrap_or("tool");
    let args = match &call["args"] {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        v => v.clone(),
    };
    const KEYS: [&str; 9] =
        ["CommandLine", "AbsolutePath", "TargetFile", "DirectoryPath", "SearchPath", "Query", "Url", "Path", "File"];
    let detail = match name {
        "grep_search" | "find_by_name" | "codebase_search" => {
            crate::chat::searched(&args, &["Query", "Pattern"], &["SearchPath", "SearchDirectory"], home)
        }
        _ => crate::chat::detail(&args, &KEYS, &["toolAction", "toolSummary"], home),
    };
    log.tool(None, name, &detail, changed);
    log.args(&args);
    if asks(name) {
        log.asks(Ask::of(None, &args));
    }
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
    if let Some(ms) = d["created_at"].as_str().and_then(utc_ms).zip(took(&raw)).map(|(t, took)| t + took) {
        log.at(Some(ms));
    }
    log.result(None, failed, &clean_output(&raw), &d["content"], changed);
    if matches!(d["status"].as_str(), Some("CANCELED" | "CANCELLED")) {
        log.stopped("Cancelled");
    } else if failed && raw.contains("user denied permission") {
        log.stopped("Declined");
    }
}

/// How long a step ran, by the two times over its output: both local, so only their distance counts.
fn took(out: &str) -> Option<u64> {
    let time = |name: &str| {
        let text = out.lines().take(3).find_map(|l| l.trim_start().strip_prefix(name))?;
        utc_ms(&format!("{}Z", text.trim().get(..19)?))
    };
    time("Completed At:")?.checked_sub(time("Created At:")?)
}

/// The words the person typed, out of agy's wrapper tags.
fn user_text(raw: &str) -> String {
    if let (Some(a), Some(b)) = (raw.find("<USER_REQUEST>"), raw.find("</USER_REQUEST>"))
        && b > a
    {
        let text = raw[a + "<USER_REQUEST>".len()..b].trim();
        // In plan mode agy puts its command ahead of every message.
        return text.strip_prefix("/plan ").unwrap_or(text).to_string();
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
    use crate::host::{Chunk, LOCAL, Shape};
    use serde_json::json;
    use std::time::SystemTime;

    /// Processes as given (pid, its open files, its children); files from this computer.
    struct Procs(Vec<(i64, Vec<String>, Vec<i64>)>);

    impl Look for Procs {
        fn open_paths(&self, pid: i64) -> Vec<String> {
            self.0.iter().find(|p| p.0 == pid).map(|p| p.1.clone()).unwrap_or_default()
        }
        fn children(&self, pid: i64) -> Vec<i64> {
            self.0.iter().find(|p| p.0 == pid).map(|p| p.2.clone()).unwrap_or_default()
        }
        fn process_start(&self, _: i64) -> Option<SystemTime> {
            None
        }
        fn real(&self, dir: &str) -> Option<String> {
            LOCAL.real(dir)
        }
        fn read(&self, path: &Path) -> Option<String> {
            LOCAL.read(path)
        }
        fn first_line(&self, path: &Path) -> Option<Value> {
            LOCAL.first_line(path)
        }
        fn list(&self, dir: &Path) -> Vec<Entry> {
            LOCAL.list(dir)
        }
        fn each(&self, dir: &Path, name: &str) -> Vec<Entry> {
            LOCAL.each(dir, name)
        }
        fn modified(&self, path: &Path) -> Option<SystemTime> {
            LOCAL.modified(path)
        }
        fn read_from(&self, path: &Path, from: u64, tail: u64) -> Option<Chunk> {
            LOCAL.read_from(path, from, tail)
        }
        fn heads(&self, jobs: &[(Shape, PathBuf)]) -> Vec<Vec<(String, String)>> {
            LOCAL.heads(jobs)
        }
        fn index(&self, root: &Path) -> Vec<String> {
            LOCAL.index(root)
        }
    }

    fn run(lines: &[Value]) -> Log {
        let mut log = Log::default();
        let mut ch = Vec::new();
        for l in lines {
            feed(&mut log, l, "/Users/me", &mut ch);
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
        // agy's own, in plan mode.
        assert_eq!(run(&[user(0, "/plan implement it")]).entries[0].text, "implement it");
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
        assert_eq!(tools[0].detail, "~/a/specs.md");
        assert_eq!(tools[0].state, ToolState::Done);
        assert_eq!(tools[0].out, "File Path: specs\n1: hello");
        assert_eq!(tools[1].detail, "ls -la");
        assert_eq!(tools[1].state, ToolState::Failed);
        assert_eq!(tools[1].out, "exit 1");
        assert!(p.turn_open);
    }

    /// Bug: a command the person said no to was a failure.
    #[test]
    fn a_declined_command_is_no_failure() {
        let mut lines = vec![json!({"type": "PLANNER_RESPONSE", "source": "MODEL",
            "tool_calls": [{"name": "run_command", "args": {"CommandLine": "curl x"}}]})];
        assert_eq!(run(&lines).waiting.request(&["curl x"]).and_then(|c| c.text()), Some("curl x"));
        lines.push(json!({"type": "GENERIC", "source": "MODEL", "status": "ERROR",
            "error": "permission check failed for unsandboxed \"curl x\": user denied permission to run command:\ncurl x"}));
        let t = &run(&lines).entries[0].tools[0];
        assert_eq!((t.state, t.result.as_str()), (ToolState::Stopped, "Declined"));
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

    /// Windows, where a process's open files can't be listed and no lock is held by the
    /// terminal's processes: the conversation written since the agent started that names its
    /// folder, or the only one; none when that is ambiguous.
    #[test]
    fn where_its_files_cant_be_listed_the_conversation_since_it_started_is_found() {
        let home = std::env::temp_dir().join(format!("yzc-agy-recent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let root = home.join(".gemini/antigravity-cli");
        let write = |id: &str, folder: &str| {
            let p = transcript(&root, id);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, user(0, &format!("look at {folder}/src")).to_string() + "\n").unwrap();
            p
        };
        let (a, b) = ("11111111-2222-3333-4444-555555555555", "66666666-7777-8888-9999-aaaaaaaaaaaa");
        let born = Some(std::time::SystemTime::now() - std::time::Duration::from_secs(60));
        let r = |cwd: &'static str, born| Proc { pid: 2_000_000_042, own: false, cwd, born };
        let other = write(a, "/work/project");
        assert_eq!(locate(&r("/elsewhere", born), &crate::host::LOCAL, &home), Some(other.clone()), "the only one");
        let mine = write(b, "/work/proj");
        assert_eq!(locate(&r("/work/proj", born), &crate::host::LOCAL, &home), Some(mine), "the one naming its folder");
        assert_eq!(locate(&r("/elsewhere", born), &crate::host::LOCAL, &home), None, "ambiguous");
        assert_eq!(locate(&r("/work/proj", None), &crate::host::LOCAL, &home), None, "nothing says when it started");
        let later = Some(std::time::SystemTime::now() + std::time::Duration::from_secs(60));
        assert_eq!(locate(&r("/work/project", later), &crate::host::LOCAL, &home), None, "written before it started");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// macOS and Linux, agy started through a wrapper (node → agy): the wrapper's own files name
    /// no conversation, and its child holding the presence lock does. Where they were asked and
    /// none holds one, nothing: not the conversation written lately, which can be another agy's.
    #[test]
    fn a_child_holding_the_presence_lock_names_the_conversation() {
        let home = std::env::temp_dir().join(format!("yzc-agy-child-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let root = home.join(".gemini/antigravity-cli");
        let (id, other) = ("b1b1ebef-47a5-4b1a-8e53-ef478fb084e3", "11111111-2222-3333-4444-555555555555");
        let written = transcript(&root, other);
        std::fs::create_dir_all(written.parent().unwrap()).unwrap();
        std::fs::write(&written, user(0, "look at /work/proj/src").to_string() + "\n").unwrap();
        let born = Some(SystemTime::now() - std::time::Duration::from_secs(60));
        let r = Proc { pid: 10, own: true, cwd: "/work/proj", born };
        let wrapper = |child: Vec<String>| Procs(vec![(10, vec!["/usr/lib/agy/cli.js".into()], vec![11]), (11, child, vec![])]);
        let lock = root.join("presence").join(format!("{id}.lock")).to_string_lossy().into_owned();
        assert_eq!(locate(&r, &wrapper(vec![lock]), &home), Some(transcript(&root, id)), "the child's lock");
        assert_eq!(locate(&r, &wrapper(vec!["/dev/null".into()]), &home), None, "asked, and none held");
        let unasked = Procs(vec![(10, Vec::new(), vec![11]), (11, Vec::new(), Vec::new())]);
        assert_eq!(locate(&r, &unasked, &home), Some(written), "can't be asked: the one written since it started");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_folder_is_named_as_a_whole_path_and_a_windows_one_in_any_case() {
        let step = |t: &str| user(0, t);
        assert!(names(&step("fix /work/proj/src"), "/work/proj"));
        assert!(!names(&step("fix /work/project/src"), "/work/proj"));
        assert!(!names(&step("fix /work/Proj"), "/work/proj"));
        assert!(names(&step(r"fix C:\Users\me\Proj\a.rs"), "c:/users/me/proj/"));
        assert!(!names(&step(r"fix C:\Users\me\Project"), r"C:\Users\me\Proj"));
        assert!(!names(&step("anything"), ""));
    }

    #[test]
    fn a_conversation_is_named_by_a_path_under_presence_conversations_or_brain() {
        let id = "b1b1ebef-47a5-4b1a-8e53-ef478fb084e3";
        let held = |p: &str| conversation(&[p.to_string()]);
        assert_eq!(held(&format!("/home/me/.gemini/antigravity-cli/presence/{id}.lock")).as_deref(), Some(id));
        assert_eq!(held(&format!(r"C:\Users\me\.gemini\antigravity-cli\brain\{id}\x")).as_deref(), Some(id));
        assert_eq!(held("/home/me/.gemini/antigravity-cli/presence/short.lock"), None);
    }
}
