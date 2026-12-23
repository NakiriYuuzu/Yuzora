//! Codex CLI: <CODEX_HOME>/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl, kept open by the codex
//! process, or by the app-server daemon it hands its turns to. Lines are {"timestamp","type",
//! "payload"}: response_item (the conversation as the model sees it) and event_msg (turns, token
//! counts).

use crate::agent::{Agent, Binding, Proc, spells};
use crate::ask::{Ask, asks};
use crate::chat::{Kind, Log, OpenCall, ToolState, arg_text, clip, detail, script, short, utc_ms};
use crate::host::{Look, same_dir};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The rollout of the terminal's own conversation; None until one is known to be it.
///
/// A codex process that runs its turns itself holds the rollout open, and from its first second a
/// lock of the thread it writes. It can hold others too: a subagent's, those it was in before, one
/// it only looks into while it starts. One that hands its turns to the shared daemon (Codex 0.174)
/// holds no rollout. That one's is told by what its screen shows, by the id it was started with, or
/// by being the only one of the folder begun since that no other terminal shows.
pub fn locate(r: &Proc, look: &dyn Look, home: &Path, binding: Binding<'_>) -> Option<PathBuf> {
    let since = crate::agent::since(r, look);
    let real = look.real(r.cwd);
    let here = |t: &Thread| same_dir(&t.cwd, r.cwd) || real.as_deref() == Some(&*t.cwd);
    let began = |t: &Thread| since.is_some_and(|s| t.began.is_some_and(|t| t >= s));
    let named = |t: &Thread| binding.requested == Some(&*t.id);
    let threads = |paths: Vec<PathBuf>| -> Vec<Thread> {
        let taken = |p: &PathBuf| binding.others.iter().any(|o| o.file_name() == p.file_name());
        paths.into_iter().filter(|p| !taken(p)).filter_map(|p| Thread::of(p, look)).collect()
    };
    let shown = |of: &[Thread]| {
        let rows = echoes(binding.screen?);
        let mut on = of.iter().filter(|t| t.shows(&rows, look));
        on.next().filter(|_| on.next().is_none()).map(|t| t.path.clone())
    };

    let open = held(r, look, home, since);
    let locks: Vec<&str> = open.iter().filter_map(|f| f.split_once(LOCKS)?.1.strip_suffix(".lock")).collect();
    let mut own = threads(open.iter().filter(|f| rollout(f)).map(PathBuf::from).collect());
    own.retain(|t| locks.contains(&&*t.id) || here(t) && (began(t) || named(t)));
    if !own.is_empty() || !locks.is_empty() {
        // After /new and /resume it holds each it was in: the one on the screen, else the one it wrote last.
        return shown(&own).or_else(|| Some(own.into_iter().max_by_key(|t| look.modified(&t.path))?.path));
    }

    let known = open.iter().find_map(|f| codex_home(f));
    if known.is_none() && !open.is_empty() {
        return None;
    }
    let sessions = known.clone().unwrap_or_else(|| home.join(".codex")).join("sessions");
    let mut fresh = threads(fresh(&sessions, since?, look));
    fresh.retain(here);
    if let Some(path) = shown(&fresh) {
        return Some(path);
    }
    // Its CODEX_HOME can't be told, and may be another: only its screen vouched for one of home's.
    known?;
    if let Some(id) = binding.requested
        && let Some(t) = threads(named_by(&sessions, id, look)).into_iter().find(named)
    {
        return Some(t.path);
    }
    fresh.retain(began);
    if binding.screen.is_none() && fresh.len() == 1 { fresh.pop().map(|t| t.path) } else { None }
}

/// A rollout, by its first line.
struct Thread {
    path: PathBuf,
    id: String,
    cwd: String,
    began: Option<SystemTime>,
}

impl Thread {
    /// None for a subagent's, and for a file that isn't a rollout.
    fn of(path: PathBuf, look: &dyn Look) -> Option<Thread> {
        let head = look.first_line(&path)?;
        let p = &head["payload"];
        if head["type"] != "session_meta" || !p["parent_thread_id"].is_null() || p["source"]["subagent"] != Value::Null
        {
            return None;
        }
        let text = |key: &str| p[key].as_str().unwrap_or("").to_owned();
        let began = p["timestamp"].as_str().and_then(utc_ms).map(|ms| UNIX_EPOCH + Duration::from_millis(ms));
        Some(Thread { id: text("id"), cwd: text("cwd"), began, path })
    }

    /// Whether a screen with these rows has this conversation's last message, or its id.
    fn shows(&self, rows: &[&str], look: &dyn Look) -> bool {
        // "codex resume <id>" is what a conversation that was left says.
        if !self.id.is_empty() && rows.iter().any(|r| r.contains(&*self.id) && !r.contains("resume")) {
            return true;
        }
        let Some(chunk) = look.read_from(&self.path, 0, 128 * 1024) else { return false };
        let said = chunk.bytes.rsplit(|b| *b == b'\n').find_map(|line| {
            let d: Value = serde_json::from_slice(line).ok()?;
            if d["type"] != "response_item" || d["payload"]["role"] != "user" {
                return None;
            }
            let mut log = Log::default();
            message(&mut log, &d["payload"], &mut Vec::new());
            log.entries.pop().map(|e| e.text)
        });
        let marked = |i: usize| {
            rows[i].strip_prefix("› ").map(|first| std::iter::once(first).chain(rows[i + 1..].iter().copied()))
        };
        said.is_some_and(|said| (0..rows.len()).filter_map(marked).any(|rows| spells(&said, rows)))
    }
}

/// A screen's rows without the input box, whose text wasn't sent.
fn echoes(screen: &str) -> Vec<&str> {
    let mut rows: Vec<&str> = screen.lines().map(str::trim_end).collect();
    if let Some((top, end)) = crate::screen::composer(Agent::Codex, &rows) {
        rows.drain(top..end);
    }
    rows
}

const LOCKS: &str = "/thread-writer-locks/";

/// The files the terminal's codex has open, with "/" for slashes: the process's, or those below it
/// where it is a wrapper (node codex.js) or the shell (pwsh → node → codex.exe). Where they can't be
/// listed (Windows), those of Codex's own in home that one of these processes holds.
fn held(r: &Proc, look: &dyn Look, home: &Path, since: Option<SystemTime>) -> Vec<String> {
    let slashes = |f: String| f.replace('\\', "/");
    let mut open: Vec<String> = look.open_paths(r.pid).into_iter().map(slashes).collect();
    if !open.iter().any(|f| codex_home(f).is_some()) {
        let below = r.below(look);
        open.extend(below.iter().flat_map(|&p| look.open_paths(p)).map(slashes));
        if let (true, Some(since)) = (open.is_empty(), since) {
            let codex = home.join(".codex");
            let locks = look.list(&codex.join(LOCKS.trim_matches('/'))).into_iter().filter(|e| e.modified >= since);
            let own = |p: &PathBuf| codex_home(&slashes(p.to_string_lossy().into_owned())).is_some();
            let mut files: Vec<PathBuf> =
                look.list(&codex).into_iter().chain(locks).map(|e| e.path).filter(own).collect();
            files.extend(fresh(&codex.join("sessions"), since, look));
            let pids: Vec<i64> = std::iter::once(r.pid).chain(below).collect();
            open = look.held_by(&pids, &files).iter().map(|f| slashes(f.to_string_lossy().into_owned())).collect();
        }
    }
    open
}

fn rollout(file: &str) -> bool {
    file.contains("/sessions/") && file.rsplit('/').next().is_some_and(is_rollout)
}

fn is_rollout(name: &str) -> bool {
    name.starts_with("rollout-") && name.ends_with(".jsonl")
}

/// The CODEX_HOME a file is of: a rollout, a thread's lock, or the databases every codex holds.
fn codex_home(file: &str) -> Option<PathBuf> {
    if let Some((home, _)) = file.split_once(LOCKS) {
        return Some(home.into());
    }
    if rollout(file) {
        return file.rsplit_once("/sessions/").map(|(home, _)| home.into());
    }
    let (home, name) = file.rsplit_once('/')?;
    (name.ends_with(".sqlite") && (name.starts_with("state_") || name.starts_with("logs_"))).then(|| home.into())
}

/// The folders of the last days, newest first.
fn days<'a>(root: &Path, look: &'a dyn Look) -> impl Iterator<Item = PathBuf> + use<'a> {
    last_dirs(root, 3, look).into_iter().flat_map(|y| last_dirs(&y, 12, look)).flat_map(|m| last_dirs(&m, 31, look))
}

/// The rollouts written since `since`, in the last two day folders (a session that started before
/// midnight is in the day before).
fn fresh(root: &Path, since: SystemTime, look: &dyn Look) -> Vec<PathBuf> {
    let all = days(root, look).take(2).flat_map(|day| look.list(&day));
    let named = |p: &Path| p.file_name().and_then(|n| n.to_str()).is_some_and(is_rollout);
    all.filter(|e| !e.dir && e.modified >= since && named(&e.path)).map(|e| e.path).collect()
}

/// The rollout of a session id, begun in the last month codex was used.
fn named_by(root: &Path, id: &str, look: &dyn Look) -> Vec<PathBuf> {
    let name =
        |p: &Path| p.file_stem().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rollout-") && n.ends_with(id));
    days(root, look)
        .take(31)
        .map(|day| look.list(&day).into_iter().map(|e| e.path).filter(|p| name(p)).collect::<Vec<_>>())
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

/// A folder's subfolders, newest name first, at most n.
fn last_dirs(dir: &Path, n: usize, look: &dyn Look) -> Vec<PathBuf> {
    let mut d: Vec<PathBuf> = look.list(dir).into_iter().filter(|e| e.dir).map(|e| e.path).collect();
    d.sort();
    d.into_iter().rev().take(n).collect()
}

pub fn feed(log: &mut Log, d: &Value, home: &str, changed: &mut Vec<usize>) {
    let p = &d["payload"];
    log.at(d["timestamp"].as_str().and_then(utc_ms));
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
                log.thought();
            }
        }
        ("response_item", "function_call") => {
            let name = p["name"].as_str().unwrap_or("tool");
            let args: Value = p["arguments"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
            // It waits for a script that still runs: that one's row is on show.
            if name == "wait" && args["cell_id"].as_str().is_some_and(|c| log.resume(&cell(c), p["call_id"].as_str())) {
                return;
            }
            const KEYS: [&str; 8] = ["cmd", "command", "path", "file_path", "query", "url", "task_name", "target"];
            let d = detail(&args, &KEYS, &["message", "justification"], home);
            log.tool(p["call_id"].as_str(), name, &d, changed);
            log.args(&args);
            if asks(name) {
                let ask = Ask::of(p["call_id"].as_str(), &args);
                asked(log, ask.map(|a| Ask { via_message: name.ends_with("_async"), ..a }), changed);
            }
        }
        ("response_item", "custom_tool_call") => {
            let name = p["name"].as_str().unwrap_or("tool");
            let input = p["input"].as_str().unwrap_or("");
            let Made { calls, hidden, asks } = if name == "exec" {
                made(input)
            } else {
                Made { calls: patch(input).into_iter().collect(), ..Made::default() }
            };
            let ran = calls.iter().find_map(|c| c.command.as_deref());
            let edits: Vec<&str> = calls.iter().filter_map(|c| c.edit.as_deref()).collect();
            if ran.is_none() && !edits.is_empty() {
                let file = calls.iter().find_map(|c| c.path.as_deref()).unwrap_or_default();
                log.tool(p["call_id"].as_str(), "apply_patch", &short(file, home), changed);
                log.args(&edits.join("\n").into());
            } else {
                let first = input.lines().find(|l| !l.trim().is_empty() && !l.trim_start().starts_with("//"));
                let detail = ran.or(hidden).or(first).unwrap_or_default();
                log.tool(p["call_id"].as_str(), name, &short(detail, home), changed);
                log.args(&p["input"]);
            }
            log.opens(calls);
            // Its question tools are called from a script.
            let later = "request_user_input_async";
            let via_message = input.contains(later) && !input.replace(later, "").contains("request_user_input");
            let ask = asks.and_then(|q| Ask::of(p["call_id"].as_str(), &q));
            asked(log, ask.map(|a| Ask { via_message, ..a }), changed);
        }
        ("response_item", "web_search_call") => {
            let id = p["id"].as_str().unwrap_or("");
            let q = short(p["action"]["query"].as_str().unwrap_or(""), home);
            log.tool(Some(id), "web_search", &q, changed);
            log.settle(Some(id), false, "", changed);
        }
        ("response_item", "function_call_output" | "custom_tool_call_output") => {
            let id = p["call_id"].as_str();
            let (failed, out) = match (output(&p["output"]), id) {
                ((Ended::Running(name), out), Some(id)) => {
                    log.hold(id, &cell(&name), &out, changed);
                    return;
                }
                ((ended, out), _) => (ended == Ended::Failed, out),
            };
            log.result(id, failed, &out, &p["output"], changed);
            if out.starts_with("aborted by user") {
                log.stopped("Interrupted");
            }
        }
        ("event_msg", "item_completed") => ended(log, &p["item"], home, changed),
        ("event_msg", "thread_settings_applied") => {
            let now = &p["thread_settings"];
            log.effort = now["reasoning_effort"].as_str().map(str::to_owned);
            if let Some(m) = now["model"].as_str().filter(|m| !m.is_empty()) {
                log.model = Some(m.to_owned());
            }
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
            log.stop(changed);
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

/// A question asked in the conversation is a message: the next one answers it, and it stays readable.
fn asked(log: &mut Log, ask: Option<Ask>, changed: &mut Vec<usize>) {
    let said =
        ask.iter().filter(|a| a.via_message).flat_map(|a| &a.questions).map(|q| q.q.as_str()).collect::<Vec<_>>();
    let said = said.join("\n\n");
    log.asks(ask);
    if !said.is_empty() {
        log.append(Kind::Assistant, &said, changed);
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
            let marks = |l: &&str| !matches!(l.trim(), "<proposed_plan>" | "</proposed_plan>");
            let text = text.split('\n').filter(marks).collect::<Vec<_>>().join("\n");
            if !text.trim().is_empty() {
                log.append(Kind::Assistant, text.trim(), changed);
            }
            log.assistant_images(&p["content"], changed);
        }
        _ => {}
    }
}

/// How a command or an edit of the running script ended: the script's own output only says that the
/// script ran.
fn ended(log: &mut Log, item: &Value, home: &str, changed: &mut Vec<usize>) {
    let end = match item["status"].as_str() {
        Some("declined") => Some((ToolState::Stopped, "Declined".into())),
        Some("failed") => {
            let words = item["exit_code"].as_i64().map_or("Failed".into(), |n| format!("Exit code {n}"));
            Some((ToolState::Failed, words))
        }
        _ => None,
    };
    match item["type"].as_str() {
        Some("CommandExecution") => {
            let command = arg_text(&item["command"]);
            log.named(COMMAND, &short(command.as_deref().unwrap_or(COMMAND), home), changed);
            log.ran(|c| command.is_some() && c.command == command, end);
        }
        Some("FileChange") => log.ran(|c| c.edit.is_some(), end),
        _ => {}
    }
}

/// The row of a command, or an edit, that only its script knows.
const COMMAND: &str = "a command from a script";
const EDIT: &str = "an edit from a script";

/// What a script does that a person may have to say yes to, or answer.
#[derive(Default)]
struct Made {
    /// Its commands and edits, in order; one without fields is not written out whole.
    calls: Vec<OpenCall>,
    /// What the first of those is.
    hidden: Option<&'static str>,
    asks: Option<Value>,
}

fn made(code: &str) -> Made {
    let mut made = Made::default();
    let Some(calls) = script::calls(code) else {
        return Made { calls: vec![OpenCall::default()], hidden: Some(COMMAND), ..made };
    };
    let names_one = code.contains("request_user_input");
    for call in calls {
        // Whatever it is called through, what it is given says what it is.
        let (read, what) = if call.name.ends_with("apply_patch") {
            let args = call.args(|_| true).unwrap_or_default();
            let text = args.as_str().or(args["input"].as_str()).or(args["patch"].as_str());
            (text.and_then(patch), Some(EDIT))
        } else if call.name.ends_with("exec_command") || call.has("cmd") {
            (call.args(OpenCall::has).and_then(|args| OpenCall::of(&args)), Some(COMMAND))
        } else if names_one && call.has("questions") {
            made.asks = made.asks.or_else(|| call.whole().filter(|v| v["questions"].is_array()).cloned());
            if made.asks.is_some() {
                continue;
            }
            (None, None)
        } else {
            continue;
        };
        if read.is_none() {
            made.hidden = made.hidden.or(what);
        }
        made.calls.push(read.unwrap_or_default());
    }
    made
}

fn patch(text: &str) -> Option<OpenCall> {
    let text = text.trim();
    let all = text.starts_with("*** Begin Patch") && text.ends_with("*** End Patch");
    let file = text.lines().find_map(|l| {
        ["*** Update File: ", "*** Add File: ", "*** Delete File: "].iter().find_map(|p| l.strip_prefix(p))
    });
    all.then(|| OpenCall { path: file.map(str::to_owned), edit: Some(text.to_owned()), ..OpenCall::default() })
}

#[derive(Debug, PartialEq)]
enum Ended {
    Done,
    Failed,
    /// It goes on under this number; a "wait" call gets the rest.
    Running(String),
}

fn cell(id: &str) -> String {
    format!("cell {id}")
}

/// How it ended, and the text, of a call's output: a string, content parts, or a JSON string with
/// {"output", "metadata": {"exit_code"}} from older Codex.
fn output(v: &Value) -> (Ended, String) {
    let ended = |failed| if failed { Ended::Failed } else { Ended::Done };
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    if let Some((failed, out)) = shell(&text) {
        return (ended(failed), out);
    }
    // exec: "Script completed\nWall time 0.2 seconds\nOutput:\n…"
    let ended = match text.lines().next().and_then(|l| l.strip_prefix("Script running with cell ID ")) {
        Some(id) => Ended::Running(id.trim().to_owned()),
        None => ended(text.starts_with("Script") && !text.starts_with("Script completed")),
    };
    let body = match text.find("\nOutput:\n") {
        Some(i) if text[..i].lines().count() <= 3 => text[i + "\nOutput:\n".len()..].to_string(),
        _ => text,
    };
    match shell(&body) {
        Some((true, out)) if ended == Ended::Done => (Ended::Failed, out),
        Some((_, out)) => (ended, out),
        None => (ended, body),
    }
}

/// Whether it failed, and the output, where a command's result was printed as the JSON it is.
fn shell(text: &str) -> Option<(bool, String)> {
    let o: Value = serde_json::from_str(text).ok()?;
    let out = o.get("output")?.as_str()?;
    let code = o["metadata"]["exit_code"].as_i64().or(o["exit_code"].as_i64()).unwrap_or(0);
    Some((code != 0 || o["success"] == false, out.to_owned()))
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
    use crate::host::{Chunk, Entry, LOCAL, Shape};
    use serde_json::json;

    fn run(lines: &[Value]) -> Log {
        let mut log = Log::default();
        let mut ch = Vec::new();
        for l in lines {
            feed(&mut log, l, "/Users/me", &mut ch);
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
        assert_eq!(t.detail, "curl -sI https://example.com | head -1");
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
        assert_eq!((t.detail.as_str(), t.state), ("ssh_check", ToolState::Stopped));
        assert!(!log.turn_open);
        assert_eq!(log.usage, Usage::default());
    }

    /// Bug: a question open for more than half a minute was drawn as failed, with a row for the wait.
    #[test]
    fn a_script_that_goes_on_is_one_running_call_until_its_wait_ends() {
        let ask = "text(await tools.request_user_input({questions:[{id:\"c\",question:\"Which?\",options:[{label:\"Red\"}]}]}))";
        let gave = |id: &str, out: Value| {
            at("response_item", json!({"type": "function_call_output", "call_id": id, "output": out}))
        };
        let mut lines = vec![
            at("response_item", json!({"type": "custom_tool_call", "call_id": "c1", "name": "exec", "input": ask})),
            gave("c1", json!("Script running with cell ID 2\nWall time 31.0 seconds\nOutput:\n")),
            at(
                "response_item",
                json!({"type": "function_call", "name": "wait", "call_id": "c2", "arguments": "{\"cell_id\":\"2\"}"}),
            ),
            gave("c2", json!("Script running with cell ID 2\nWall time 30.0 seconds\nOutput:\n")),
        ];
        let log = run(&lines);
        assert_eq!((log.entries[0].tools.len(), log.entries[0].tools[0].state), (1, ToolState::Running));
        assert!(!log.waiting.asks.is_empty());
        lines.extend([
            at(
                "response_item",
                json!({"type": "function_call", "name": "wait", "call_id": "c3", "arguments": "{\"cell_id\":\"2\"}"}),
            ),
            gave(
                "c3",
                json!(
                    "Script completed\nWall time 0.0 seconds\nOutput:\n{\"answers\":{\"c\":{\"answers\":[\"Red\"]}}}"
                ),
            ),
        ]);
        let log = run(&lines);
        let t = &log.entries[0].tools;
        assert_eq!((t.len(), t[0].state, t[0].result.as_str()), (1, ToolState::Done, "Red"));
        assert!(log.waiting.asks.is_empty());
    }

    fn exec(input: &str) -> Value {
        at("response_item", json!({"type": "custom_tool_call", "call_id": "c1", "name": "exec", "input": input}))
    }

    fn gave(out: Value) -> Value {
        at("response_item", json!({"type": "custom_tool_call_output", "call_id": "c1", "output": out}))
    }

    fn item(item: Value) -> Value {
        at("event_msg", json!({"type": "item_completed", "item": item}))
    }

    /// Bug: a command that failed in a script that ran read as done.
    #[test]
    fn a_script_ends_as_the_worst_of_its_commands() {
        let script = "const a = await tools.exec_command({cmd:\"ls\"});\nconst b = await tools.exec_command({\"cmd\": `cat <<'EOF'\n\\`x\\`\nEOF`});\ntext(b);";
        let command = |text: &str, status: &str, code: Value| {
            item(
                json!({"type": "CommandExecution", "command": ["/bin/zsh", "-lc", text], "status": status, "exit_code": code}),
            )
        };
        let done = json!([{"type": "input_text", "text": "Script completed\nWall time 0.2 seconds\nOutput:\n"},
            {"type": "input_text", "text": r#"{"chunk_id":"4","exit_code":1,"output":"cat: no such file"}"#}]);
        let mut lines = vec![exec(script)];
        let all: Vec<String> = run(&lines).waiting.calls.into_iter().filter_map(|c| c.command).collect();
        assert_eq!(all, ["ls", "cat <<'EOF'\n`x`\nEOF"]);
        lines.push(command("ls", "completed", json!(0)));
        assert_eq!(run(&lines).waiting.calls.len(), 1, "the first was let through");
        lines.push(command("cat <<'EOF'\n`x`\nEOF", "failed", json!(1)));
        lines.push(gave(done.clone()));
        let log = run(&lines);
        let t = &log.entries[0].tools[0];
        assert_eq!(
            (t.state, t.result.as_str(), t.out.as_str()),
            (ToolState::Failed, "Exit code 1", "cat: no such file")
        );
        let log = run(&[
            exec("await tools.exec_command({cmd:'rm x'})"),
            command("rm x", "declined", Value::Null),
            gave(json!("aborted by user after 0.9s")),
            at("event_msg", json!({"type": "turn_aborted", "reason": "interrupted"})),
        ]);
        let t = &log.entries[0].tools[0];
        assert_eq!((t.state, t.result.as_str(), log.entries.len()), (ToolState::Stopped, "Declined", 1));
    }

    /// Bug: an edit made from a script had the script's first line for a name, and its approval no edit.
    #[test]
    fn a_patch_in_a_script_is_an_edit() {
        let body = "*** Begin Patch\\n*** Add File: /Users/me/note.md\\n+# Note\\n+\\u2014 \\ud83d\\ude00 it's\\n*** End Patch";
        let mut lines =
            vec![exec(&format!("// don't\nconst patch = \"{body}\";\ntext(await tools.apply_patch(patch));"))];
        let log = run(&lines);
        let t = &log.entries[0].tools[0];
        assert_eq!((t.name.as_str(), t.detail.as_str()), ("apply_patch", "~/note.md"));
        let call = log.waiting.request(&["note.md"]).unwrap();
        assert!(call.text().unwrap().contains("+— 😀 it's\n"), "{call:?}");
        lines.push(item(json!({"type": "FileChange", "status": "completed"})));
        assert!(run(&lines).waiting.calls.is_empty());
        lines.push(gave(json!("Script completed\nWall time 0.0 seconds\nOutput:\n{}")));
        assert_eq!(run(&lines).entries[0].tools[0].result, "+2");
        let raw = "tools.apply_patch(String.raw`*** Begin Patch\n*** Update File: a.rs\n-\\n\n+\\t\n*** End Patch`)";
        assert_eq!(made(raw).calls[0].text().unwrap().lines().nth(2), Some("-\\n"));
    }

    #[test]
    fn a_command_only_the_script_knows_is_named_but_not_called_whole() {
        let hidden = [OpenCall::default()];
        for cmd in [
            "`rm ${dir}`",
            "'rm -rf ' + dir",
            "'rm -rf ' /* all of it */ + dir",
            "['rm', dir].join(' ')",
            "next",
            "\"python3 - <<'PY'\\nPY\\n\" + more",
        ] {
            let log = run(&[exec(&format!(
                "const next = f();\nconst r = await tools.exec_command({{cmd: {cmd}, workdir: dir}});"
            ))]);
            assert_eq!(
                (log.entries[0].tools[0].detail.as_str(), &log.waiting.calls[..]),
                (COMMAND, &hidden[..]),
                "{cmd}"
            );
        }
        for (code, name) in [
            ("tools.apply_patch('*** Begin Patch\\n' + rows)", EDIT),
            ("const run = cmd => tools.exec_command({cmd}); run('ls')", COMMAND),
        ] {
            let log = run(&[exec(code)]);
            assert_eq!(
                (log.entries[0].tools[0].detail.as_str(), &log.waiting.calls[..]),
                (name, &hidden[..]),
                "{code}"
            );
        }
        // Its record has what ran.
        let log = run(&[
            exec("await tools.exec_command({cmd: next})"),
            item(
                json!({"type": "CommandExecution", "command": ["/bin/zsh", "-lc", "rm -rf x\nls"], "status": "completed", "exit_code": 0}),
            ),
        ]);
        assert_eq!(log.entries[0].tools[0].detail, "rm -rf x");
        for cmd in ["'a \\'b\\''", "\"a 'b'\", // quoted\n", "`a 'b'`, yield_time_ms: wait"] {
            let calls = run(&[exec(&format!("exec_command({{cmd:{cmd}}})"))]).waiting.calls;
            assert_eq!(calls[0].command.as_deref(), Some("a 'b'"), "{cmd}");
        }
        // The approval may be for the other.
        let two = |first: &str| {
            run(&[exec(&format!("exec_command({{cmd: '{first}'}}); await tools.exec_command({{cmd: next}});"))]).waiting
        };
        assert!(two("cargo test").request(&["cargo tes"]).is_none());
        assert!(two("cargo test").request(&["cargo test"]).is_some());
        let log = run(&[exec("// @exec: {\"yield_time_ms\": 1000}\ntext(ALL_TOOLS);")]);
        assert_eq!(log.entries[0].tools[0].detail, "text(ALL_TOOLS);");
        for code in ["", "'", "`${", "const cmd = \"", "cmd:'\\u12", "/* cmd: 'x'", "x.cmd === 'ls'"] {
            assert_eq!(made(code).calls, [], "{code}");
        }
    }

    /// Bug: the row of a question asked through a variable was the script's first line.
    #[test]
    fn a_question_asked_through_a_variable_names_its_row() {
        let ask = |tool: &str| {
            let find = format!("const t = ALL_TOOLS.find(x => x.name === \"mcp__message_user__{tool}\");");
            let q = r#"{question: "Which color?", options: [{label: "Blue"}, {label: "Green"}]}"#;
            run(&[exec(&format!("{find}\nconst r = await tools[t.name]({{questions: [{q}]}});"))])
        };
        let log = ask("request_user_input");
        assert_eq!(log.entries[0].tools[0].detail, "Which color?");
        assert_eq!(
            (log.waiting.asks[0].questions[0].q.as_str(), log.waiting.asks[0].via_message),
            ("Which color?", false)
        );
        assert!(ask("request_user_input_async").waiting.asks[0].via_message);
        let answers = json!({"answers": {"color": {"answers": ["None of the above", "user_note: Teal"]}, "size": {"answers": ["Large"]}}});
        for printed in [answers.to_string(), json!(answers.to_string()).to_string()] {
            let one = "tools.request_user_input({questions: [{question: 'Which?', options: ['A', 'B']}]})";
            let log =
                run(&[exec(one), gave(json!(format!("Script completed\nWall time 0.0 seconds\nOutput:\n{printed}")))]);
            assert_eq!(log.entries[0].tools[0].result, "Teal; Large");
        }
    }

    #[test]
    fn a_choice_of_model_and_a_plan_read_without_a_reply() {
        let set = json!({"type": "thread_settings_applied", "thread_settings": {"model": "gpt-6-sol", "reasoning_effort": "high"}});
        let plan = "<proposed_plan>\n1. Go\n</proposed_plan>";
        let log = run(&[
            at("turn_context", json!({"model": "gpt-6-luna", "effort": "low"})),
            at("event_msg", set),
            at(
                "response_item",
                json!({"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": plan}]}),
            ),
        ]);
        assert_eq!((log.model.as_deref(), log.effort.as_deref()), (Some("gpt-6-sol"), Some("high")));
        assert_eq!(log.entries[0].text, "1. Go");
    }

    #[test]
    fn a_question_asked_in_the_conversation_stays_there_as_a_message() {
        let args =
            json!({"questions": [{"id": "a", "question": "Which color?"}, {"id": "b", "question": "Which size?"}]})
                .to_string();
        let call = |name: &str| {
            at("response_item", json!({"type": "function_call", "call_id": "c1", "name": name, "arguments": args}))
        };
        let log = run(&[
            call("request_user_input_async"),
            at("response_item", json!({"type": "function_call_output", "call_id": "c1", "output": "ok"})),
        ]);
        let said =
            log.entries.iter().filter(|e| e.kind == Kind::Assistant).map(|e| e.text.as_str()).collect::<Vec<_>>();
        assert_eq!(said, ["Which color?\n\nWhich size?"]);
        assert!(run(&[call("request_user_input")]).entries.iter().all(|e| e.kind != Kind::Assistant));
    }

    #[test]
    fn outputs_read_old_and_new_shapes() {
        assert_eq!(
            output(&json!("{\"output\":\"no such file\",\"metadata\":{\"exit_code\":1}}")),
            (Ended::Failed, "no such file".into())
        );
        assert_eq!(output(&json!("plain")), (Ended::Done, "plain".into()));
    }

    /// One codex process (7) and a folder of rollouts. Files are read from this computer.
    struct Codex {
        dir: PathBuf,
        open: Vec<String>,
        listed: bool,
    }

    const OLD: &str = "2026-12-01T08:00:00.000Z";
    const NEW: &str = "2026-12-23T12:00:05.000Z";

    impl Look for Codex {
        fn open_paths(&self, pid: i64) -> Vec<String> {
            if pid == 7 && self.listed { self.open.clone() } else { Vec::new() }
        }
        fn held_by(&self, pids: &[i64], files: &[PathBuf]) -> Vec<PathBuf> {
            let held = |f: &&PathBuf| pids.contains(&7) && self.open.iter().any(|o| Path::new(o) == f.as_path());
            files.iter().filter(held).cloned().collect()
        }
        fn children(&self, pid: i64) -> Vec<i64> {
            if pid == 6 { vec![7] } else { Vec::new() }
        }
        fn process_start(&self, _: i64) -> Option<SystemTime> {
            Some(UNIX_EPOCH + Duration::from_millis(utc_ms("2026-12-23T12:00:00.000Z")?))
        }
        fn real(&self, dir: &str) -> Option<String> {
            Some(dir.replace("/tmp/", "/private/tmp/"))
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

    impl Drop for Codex {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    impl Codex {
        /// It holds the databases of its CODEX_HOME, here `dir/<home>`.
        fn new(name: &str, home: &str) -> Codex {
            let dir = std::env::temp_dir().join(format!("yzc-codex-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let db = dir.join(home).join("state_5.sqlite");
            std::fs::create_dir_all(db.parent().unwrap()).unwrap();
            std::fs::write(&db, "").unwrap();
            Codex { open: vec![db.to_string_lossy().into_owned()], dir, listed: true }
        }
        /// A rollout of `dir/<home>`: its day, its thread, and what was last said in it.
        fn rollout(&self, home: &str, day: &str, id: &str, meta: Value, said: &str) -> PathBuf {
            let path = self.dir.join(home).join("sessions").join(day).join(format!("rollout-{id}.jsonl"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let mut payload = json!({"id": id, "cwd": "/tmp/p", "timestamp": NEW});
            payload.as_object_mut().unwrap().extend(meta.as_object().unwrap().clone());
            let user = json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": said}]});
            let lines = [json!({"type": "session_meta", "payload": payload}), at("response_item", user)];
            std::fs::write(&path, lines.map(|l| l.to_string() + "\n").concat()).unwrap();
            path
        }
        fn hold(&mut self, path: &Path) {
            self.open.push(path.to_string_lossy().into_owned());
        }
        fn lock(&mut self, home: &str, id: &str) {
            let lock = self.dir.join(home).join(format!("thread-writer-locks/{id}.lock"));
            std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
            std::fs::write(&lock, "").unwrap();
            self.hold(&lock);
        }
        fn at(&self, binding: Binding) -> Option<PathBuf> {
            locate(&Proc { pid: 7, own: true, cwd: "/tmp/p", born: None }, self, &self.dir, binding)
        }
        fn found(&self) -> Option<PathBuf> {
            self.at(Binding::default())
        }
        fn seen(&self, screen: &str) -> Option<PathBuf> {
            self.at(Binding { screen: Some(screen), ..Binding::default() })
        }
    }

    const DAY: &str = "2026/12/23";

    /// Bug: Codex opens old rollouts while it starts, and the pane showed the conversation of
    /// another folder, days old.
    #[test]
    fn a_rollout_it_holds_is_its_own_only_with_evidence() {
        let mut c = Codex::new("held", ".codex");
        let other = c.rollout(".codex", DAY, "other", json!({"cwd": "/tmp/q"}), "x");
        let old = c.rollout(".codex", DAY, "old", json!({"timestamp": OLD}), "x");
        let guard = c.rollout(".codex", DAY, "guard", json!({"source": {"subagent": {"other": "guardian"}}}), "x");
        let child = c.rollout(".codex", DAY, "sub", json!({"parent_thread_id": "mine"}), "x");
        for path in [&other, &old, &guard, &child] {
            c.hold(path);
        }
        assert_eq!(c.found(), None, "another folder's, an old one, and subagents'");
        assert_eq!(c.at(Binding { requested: Some("old"), ..Binding::default() }), Some(old.clone()), "resume old");
        let mine = c.rollout(".codex", DAY, "mine", json!({}), "x");
        c.hold(&mine);
        assert_eq!(c.found(), Some(mine.clone()));
        assert_eq!(c.at(Binding { others: &[mine], ..Binding::default() }), None, "another terminal shows it");
    }

    /// From its first second a codex locks the thread it writes, which has no rollout before the
    /// first message.
    #[test]
    fn a_thread_it_locked_is_its_own() {
        let mut c = Codex::new("lock", ".codex");
        let theirs = c.rollout(".codex", DAY, "theirs", json!({}), "their question");
        c.lock(".codex", "mine");
        assert_eq!(c.found(), None, "nothing was said to it");
        assert_eq!(c.seen("› their question\n"), None);
        c.hold(&theirs);
        assert_eq!(c.found(), Some(theirs.clone()), "begun since it started, here");
        // Resumed from a list: an old one, begun in another folder.
        let mut c = Codex::new("lock2", ".codex");
        let first = c.rollout(".codex", DAY, "first", json!({}), "first question");
        let resumed =
            c.rollout(".codex", "2026/11/02", "resumed", json!({"timestamp": OLD, "cwd": "/tmp/q"}), "then what");
        for (id, path) in [("first", &first), ("resumed", &resumed)] {
            c.lock(".codex", id);
            c.hold(path);
        }
        assert_eq!(c.seen("› then what\n\n• This."), Some(resumed.clone()), "the one it shows");
        assert_eq!(c.seen("› first question\n\n• This."), Some(first));
        std::fs::File::options()
            .append(true)
            .open(&resumed)
            .unwrap()
            .set_modified(SystemTime::now() + Duration::from_secs(9))
            .unwrap();
        assert_eq!(c.found(), Some(resumed), "the one it wrote last");
    }

    /// Bug: Codex 0.174 hands its turns to an app-server daemon, which holds the rollout, so the
    /// terminal's own process has none open; and a Codex nothing was said to yet showed what
    /// another in its folder was asked.
    #[test]
    fn a_rollout_the_daemon_holds_is_known_by_the_screen_or_as_the_only_one() {
        let c = Codex::new("daemon", ".codex");
        assert_eq!(c.found(), None, "nothing yet");
        c.rollout(".codex", DAY, "before", json!({"timestamp": OLD}), "x");
        c.rollout(".codex", DAY, "other", json!({"cwd": "/tmp/q"}), "x");
        c.rollout(".codex", DAY, "sub", json!({"parent_thread_id": "x"}), "x");
        assert_eq!(c.found(), None, "older, another folder's, a subagent's");
        let theirs = c.rollout(".codex", DAY, "0198-theirs", json!({}), "their question, which is long");
        assert_eq!(c.found(), Some(theirs.clone()), "the only one, and nobody else is there");
        assert_eq!(c.at(Binding { others: std::slice::from_ref(&theirs), ..Binding::default() }), None);
        assert_eq!(c.seen("› Ask Codex to do anything\n\n  gpt-6 low · /tmp/p"), None, "another codex is there");
        let mine = c.rollout(".codex", DAY, "0198-mine", json!({"cwd": "/private/tmp/p"}), "mine");
        assert_eq!(c.found(), None, "two that nothing tells apart");
        assert_eq!(c.seen("› their question,\n  which is long\n\n• Sure"), Some(theirs.clone()), "wrapped");
        assert_eq!(c.seen("› mine\n\n• Sure"), Some(mine.clone()));
        assert_eq!(c.seen("• mine\n› mine too\n  mine"), None, "a reply, another message");
        assert_eq!(c.seen("• Sure\n\n› mine\n\n  gpt-6 low · /tmp/p\n  ? for shortcuts"), None, "not sent yet");
        assert_eq!(c.seen("  codex resume 0198-theirs\n  Session: 0198-mine"), Some(mine), "its id");
        let old = c.rollout(".codex", "2026/11/02", "asked-for", json!({"timestamp": OLD}), "x");
        assert_eq!(c.at(Binding { requested: Some("asked-for"), ..Binding::default() }), Some(old), "resume <id>");
    }

    /// Bug: a Codex with a CODEX_HOME of its own was given a conversation from ~/.codex.
    #[test]
    fn a_codex_with_a_home_of_its_own_is_never_given_one_of_another() {
        let mut c = Codex::new("home", "work-home");
        c.rollout(".codex", DAY, "real", json!({}), "hello");
        assert_eq!(c.found(), None);
        assert_eq!(c.seen("› hello\n\n• Hi"), None);
        let mine = c.rollout("work-home", DAY, "mine", json!({}), "hello");
        assert_eq!(c.found(), Some(mine.clone()));
        assert_eq!(c.seen("› hello\n\n• Hi"), Some(mine));
        // What it holds can be listed, and it isn't a file of any CODEX_HOME.
        c.open = vec!["/dev/null".into()];
        assert_eq!(c.seen("› hello\n\n• Hi"), None);
    }

    /// Windows lists no open files, but says whether a process holds a given one.
    #[test]
    fn where_open_files_cant_be_listed_it_is_asked_what_it_holds() {
        let mut c = Codex::new("windows", ".codex");
        c.listed = false;
        let wrapper = Proc { pid: 6, own: true, cwd: "/tmp/p", born: None };
        let mine = c.rollout(".codex", DAY, "mine", json!({}), "x");
        assert_eq!(locate(&wrapper, &c, &c.dir, Binding::default()), Some(mine.clone()), "its databases: the only one");
        c.rollout(".codex", DAY, "theirs", json!({}), "hello");
        assert_eq!(c.found(), None);
        c.hold(&mine);
        assert_eq!(c.found(), Some(mine), "held");
        c.open.clear();
        assert_eq!(c.found(), None, "nothing says that it is of this home");
        assert!(c.seen("› hello\n\n• Hi").is_some(), "but its screen may");
    }
}
