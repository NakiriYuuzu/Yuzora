//! Claude Code: ~/.claude/projects/<dir>/<sessionId>.jsonl, one line per message
//! block (thinking, text, a tool call), tool results as user lines, plus lines
//! that are not for people (attachments, API requests, snapshots).
//!
//! The running process names its conversation in ~/.claude/sessions/<pid>.json.

use crate::agent::Proc;
use crate::ask::{Ask, asks};
use crate::chat::{Kind, Log, OpenCall, changes, clip, detail, plain, script, searched, tag, utc_ms};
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

/// Most bytes are in lines that are not for people; their type comes first.
pub fn told(line: &str) -> bool {
    line.strip_prefix("{\"type\":\"").is_none_or(|rest| {
        matches!(
            rest.split('"').next().unwrap_or(""),
            "user" | "assistant" | "system" | "api-request" | "permission-mode"
        )
    })
}

pub fn feed(log: &mut Log, d: &Value, home: &str, changed: &mut Vec<usize>) {
    if d["isSidechain"] == true
        || (d["isMeta"] == true && d["isCompactSummary"] != true && d["subtype"] != "compact_boundary")
    {
        return;
    }
    log.at(d["timestamp"].as_str().and_then(utc_ms));
    match d["type"].as_str().unwrap_or("") {
        "user" => user(log, d, changed),
        "assistant" => assistant(log, d, home, changed),
        "system" if d["subtype"] == "compact_boundary" => log.checkpoint("", changed),
        "system" if d["subtype"] == "turn_duration" => log.turn_open = false,
        "system" if d["subtype"] == "local_command" => {
            let text = d["content"].as_str().unwrap_or("").trim();
            match command(text) {
                // No turn for the model.
                Some(typed) => drop(log.push(Kind::User, &typed, changed)),
                None => printed(log, text, changed),
            }
        }
        // It says why a command didn't run.
        "system" if d["subtype"] == "informational" => {
            let said = d["content"].as_str().unwrap_or("").trim();
            if !said.is_empty() {
                log.push(Kind::Note, &clip(said, 600), changed);
            }
        }
        "permission-mode" => plan_mode(log, d["permissionMode"] == "plan"),
        "api-request" if says_1m(&d["params"]) => log.usage.win = Some(WINDOW_1M),
        _ => {}
    }
}

/// Plan mode can have a model of its own: past either end of it only the next reply names one.
fn plan_mode(log: &mut Log, on: bool) {
    if log.planning.replace(on).is_some_and(|was| was != on) {
        log.model = None;
    }
}

fn user(log: &mut Log, d: &Value, changed: &mut Vec<usize>) {
    if let Some(mode) = d["permissionMode"].as_str() {
        plan_mode(log, mode == "plan");
    }
    let content = &d["message"]["content"];
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let results: Vec<&Value> = blocks.iter().filter(|b| b["type"] == "tool_result").collect();
    if !results.is_empty() {
        for r in results {
            let out = answers(&d["toolUseResult"]).unwrap_or_else(|| plain(&r["content"]));
            let out = tag(&out, "tool_use_error").unwrap_or(&out);
            let (id, gave) = (r["tool_use_id"].as_str(), &d["toolUseResult"]);
            // A script goes on by itself; a later Poll has its end.
            if let Some(id) = id
                && gave["asyncDispatched"] == true
                && let Some(n) = gave["evalId"].as_u64()
            {
                log.hold(id, &went_on(&n.to_string()), "", changed);
                continue;
            }
            evals(log, out, changed);
            log.result(id, r["is_error"] == true, out, &r["content"], changed);
            match d["toolDenialKind"].as_str() {
                Some("user-rejected") => log.stopped("Declined"),
                Some("cancelled" | "interrupted") => log.stopped("Interrupted"),
                // A rule or the auto mode's check did, not the person.
                Some(_) => log.gave("Blocked"),
                None if out.contains(REFUSED) => log.stopped("Declined"),
                None => {
                    if let Some(lines) = edited(gave) {
                        log.gave(&lines);
                    }
                }
            }
            if gave["plan"].is_string() && r["is_error"] != true {
                plan_mode(log, false);
            }
        }
        if blocks.iter().any(|b| b["text"].as_str().is_some_and(|t| t.starts_with("[Request interrupted"))) {
            log.stop(changed);
        }
        return;
    }
    let text = unpasted(&plain(content));
    let text = text.trim();
    if d["isCompactSummary"] == true {
        log.checkpoint(text, changed);
        return;
    }
    if text.starts_with("[Request interrupted") {
        log.stop(changed);
    } else if text.starts_with("<local-command-stdout>") || text.starts_with("<local-command-stderr>") {
        // A built-in command (/model, /clear …) answered on its own.
        printed(log, text, changed);
        log.turn_open = false;
    } else if let Some(typed) = command(text) {
        log.user(&typed, changed);
    } else if let Some(cmd) = tag(text, "bash-input") {
        // ! runs a shell command; no turn for the model.
        log.push(Kind::User, &format!("!{}", cmd.trim()), changed);
    } else if text.starts_with("<bash-stdout>") || text.starts_with("<bash-stderr>") {
        printed(log, text, changed);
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

const REFUSED: &str = "The user doesn't want to proceed with this tool use";

/// A script that went on after its call, until a Poll tells its end.
fn went_on(n: &str) -> String {
    format!("eval {n}")
}

/// The scripts that ended, in what a Poll gave: <event kind="repl-eval" eval="6" status="settled">.
fn evals(log: &mut Log, text: &str, changed: &mut Vec<usize>) {
    for event in text.split("<event ").skip(1) {
        let Some((head, rest)) = event.split_once('>') else { continue };
        let said = |name: &str| head.split_once(&format!(" {name}=\""))?.1.split_once('"').map(|(v, _)| v);
        if said("kind") != Some("repl-eval") || said("status") != Some("settled") {
            continue;
        }
        let body = rest.split("</event>").next().unwrap_or("");
        let failed = body.contains("<error>");
        let marks = ["<log>", "</log>", "<result>", "</result>", "<error>", "</error>"];
        let body = marks.iter().fold(body.to_owned(), |text, mark| text.replace(mark, ""));
        let body = body.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
        log.result(said("eval").map(went_on).as_deref(), failed, body.trim(), &Value::Null, changed);
        if body.contains(REFUSED) {
            log.stopped("Declined");
        }
    }
}

/// What a script (Code Mode) does that a person may have to say yes to, in order, without fields where
/// it isn't written out whole; and what it asks.
fn made(code: &str) -> (Vec<OpenCall>, Option<Value>) {
    let Some(all) = script::calls(code) else { return (vec![OpenCall::default()], None) };
    let (mut calls, mut questions) = (Vec::new(), None);
    for call in all {
        calls.push(match call.name.as_str() {
            "Bash" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => {
                call.args(OpenCall::has).and_then(|args| OpenCall::of(&args)).unwrap_or_default()
            }
            "$" => {
                let command = call.args(|_| true).and_then(|v| Some(v.as_str()?.replace("\\`", "`")));
                OpenCall { command, ..OpenCall::default() }
            }
            name if asks(name) => match call.whole().filter(|v| v["questions"].is_array()) {
                Some(ask) => {
                    questions.get_or_insert_with(|| ask.clone());
                    continue;
                }
                None => OpenCall::default(),
            },
            _ => continue,
        });
    }
    (calls, questions)
}

/// What the person answered to AskUserQuestion: the result's own text is written for the
/// model, or empty where code made the call.
fn answers(result: &Value) -> Option<String> {
    let said: Vec<&str> = result["answers"].as_object()?.values().filter_map(Value::as_str).collect();
    (!said.is_empty()).then(|| said.join("; "))
}

/// A slash command as it was typed.
fn command(text: &str) -> Option<String> {
    if !(text.starts_with("<command-name>") || text.starts_with("<command-message>")) {
        return None;
    }
    let name = tag(text, "command-name").unwrap_or("").trim();
    let args = tag(text, "command-args").unwrap_or("").trim();
    let slash = if name.starts_with('/') { "" } else { "/" };
    Some(format!("{slash}{name} {args}").trim().to_owned())
}

/// What a command of its own, or of the shell, printed; and the model and effort it set.
fn printed(log: &mut Log, text: &str, changed: &mut Vec<usize>) {
    let said = ["local-command-stdout", "local-command-stderr", "bash-stdout", "bash-stderr"].iter();
    let said: Vec<String> = said.filter_map(|t| tag(text, t)).map(uncolored).filter(|t| !t.trim().is_empty()).collect();
    let said = said.join("\n");
    let said = said.trim_matches('\n').trim_end();
    let quoted = |after: &str| Some(said.split_once(after)?.1.split_once('`')?.0.to_owned());
    let word = |s: &str| s.split([' ', ':', '`']).next().unwrap_or("").to_lowercase();
    let named = |s: &str| {
        let s = [" for ", " with ", " and ", ". ", "\n"].iter().fold(s, |s, end| s.split(end).next().unwrap_or(s));
        s.trim_matches(['`', '.']).to_owned()
    };
    if let Some(level) = said.strip_prefix("Set effort level to ").or(said.strip_prefix("Effort set to ")) {
        log.effort = Some(word(level));
    } else if let Some(model) = said.strip_prefix("Set model to ").or(said.strip_prefix("Model set to ")) {
        log.model = Some(named(model));
        log.effort = quoted("with `").or(log.effort.take());
    } else if let Some(model) = said.strip_prefix("Kept model as ") {
        log.model = Some(named(model));
    }
    // /context draws squares beside its words, and lists every tool and skill under them.
    let drawn = |c: char| c == ' ' || "⛀⛁⛶⛝".contains(c);
    let said = if said.trim_start().starts_with("Context usage") {
        let rows = said.lines().take_while(|l| !l.trim().is_empty());
        rows.map(|l| l.trim_start_matches(drawn)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
    } else {
        said.to_owned()
    };
    if !matches!(said.as_str(), "" | "(no content)") {
        log.push(Kind::Note, &clip(&said, 4000), changed);
    }
}

/// Without the terminal's color codes.
fn uncolored(s: &str) -> String {
    let mut parts = s.split("\u{1b}[");
    let first = parts.next().unwrap_or("").to_owned();
    parts.fold(first, |out, p| out + p.split_once(|c: char| c.is_ascii_alphabetic()).map_or("", |(_, rest)| rest))
}

/// Claude Code marks what was pasted into a message for the model; the person didn't write that.
fn unpasted(s: &str) -> String {
    if !s.contains("<pasted_content id=") {
        return s.to_owned();
    }
    let marks = |l: &&str| {
        let l = l.trim();
        !((l.starts_with("<pasted_content id=") || l.starts_with("</pasted_content")) && l.ends_with('>'))
    };
    s.split('\n').filter(marks).collect::<Vec<_>>().join("\n")
}

/// The lines an edit added and took: "+4 -2".
fn edited(result: &Value) -> Option<String> {
    let patch = result["structuredPatch"].as_array()?;
    let lines = || patch.iter().filter_map(|h| h["lines"].as_array()).flatten().filter_map(Value::as_str);
    let (mut more, less) =
        (lines().filter(|l| l.starts_with('+')).count(), lines().filter(|l| l.starts_with('-')).count());
    if result["type"] == "create" {
        more = result["content"].as_str().map_or(0, |s| s.lines().count());
    }
    (more + less > 0).then(|| changes(more, less))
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
        log.settle_all(changed);
        log.turn_open = false;
        return;
    }
    for b in m["content"].as_array().map(Vec::as_slice).unwrap_or_default() {
        match b["type"].as_str().unwrap_or("") {
            "thinking" => {
                let t = b["thinking"].as_str().unwrap_or("").trim();
                if !t.is_empty() {
                    log.append(Kind::Thinking, t, changed);
                    log.thought();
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
                // It waits for calls made from a script; those have rows of their own.
                if name == "Poll" {
                    continue;
                }
                let (id, input) = (b["id"].as_str(), &b["input"]);
                if d["isVirtual"] == true {
                    log.inside("REPL");
                    // The record comes when the call has ended.
                    let call = OpenCall::of(input);
                    log.ran(|c| Some(c) == call.as_ref(), None);
                }
                log.tool(id, name, &label(name, input, home), changed);
                log.args(input);
                if asks(name) {
                    log.asks(Ask::of(id, input));
                } else if name == "REPL"
                    && let Some(code) = input["code"].as_str()
                {
                    let (calls, questions) = made(code);
                    log.opens(calls);
                    log.asks(questions.and_then(|q| Ask::of(id, &q)));
                }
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
        // A script whose end no Poll told.
        log.settle_all(changed);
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

/// The argument people know a call by.
fn label(name: &str, input: &Value, home: &str) -> String {
    const KEYS: [&str; 9] =
        ["command", "file_path", "notebook_path", "path", "pattern", "url", "query", "skill", "subagent_type"];
    match name {
        "Grep" | "Glob" => searched(input, &["pattern"], &["path"], home),
        // Its script says less than what the call says of it.
        "REPL" if input["description"].as_str().is_some_and(|s| !s.trim().is_empty()) => {
            clip(input["description"].as_str().unwrap_or_default(), 160)
        }
        _ => detail(input, &KEYS, &["description"], home),
    }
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
            feed(&mut log, l, "/Users/me", &mut ch);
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
        assert_eq!(t.detail, "curl -sI https://example.com | head -1");
        assert_eq!((t.state, t.out.as_str()), (ToolState::Done, "HTTP/2 200"));
        assert_eq!(log.entries[3].text, "HTTP/2 200");
        assert!(!log.turn_open);
        assert_eq!(log.model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(log.usage.ctx, Some(2 + 372 + 35_572));
        assert_eq!(log.usage.win, Some(200_000));
    }

    /// Bug: the paragraphs of a question were drawn over the rows around it, and its row said nothing of the answer.
    #[test]
    fn a_questions_row_is_one_line_and_says_the_answer() {
        let q = "We choose a colour.\n\nWhich one?";
        let ask = json!({"questions": [{"question": q, "header": "Color", "options": [{"label": "Red"}, {"label": "Green"}]}]});
        let mut answered = line(
            "user",
            json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "", "is_error": false}]}),
        );
        answered["toolUseResult"] = json!({"questions": ask["questions"], "answers": {q: "Green"}});
        let log = run(&[
            reply(json!([{"type": "tool_use", "id": "t1", "name": "AskUserQuestion", "input": ask}]), "tool_use", 2),
            answered,
        ]);
        let t = &log.entries[0].tools[0];
        assert_eq!(t.detail, "We choose a colour. Which one?");
        assert_eq!((t.out.as_str(), t.result.as_str()), ("Green", "Green"));
        assert!(log.waiting.asks.is_empty());
    }

    fn said(content: &str) -> Value {
        line("user", json!({"role": "user", "content": content}))
    }

    /// Bug: a long message was shown with the marks Claude Code puts around what was pasted.
    #[test]
    fn a_pasted_message_is_what_the_person_wrote() {
        let log = run(&[said("look:\n\n<pasted_content id=\"3a90\">\nfirst\nsecond\n</pasted_content id=\"3a90\">\n")]);
        assert_eq!(log.entries[0].text, "look:\n\nfirst\nsecond");
    }

    /// Bug: a command that only prints left nothing in the chat, and /effort left the old effort.
    #[test]
    fn what_a_command_prints_is_a_note_and_what_it_set_counts() {
        let own =
            |content: &str| json!({"type": "system", "subtype": "local_command", "isMeta": false, "content": content});
        let log = run(&[
            own(
                "<command-name>/skills</command-name>\n <command-message>skills</command-message>\n <command-args></command-args>",
            ),
            own("<local-command-stdout>\u{1b}[1mNo\u{1b}[22m changes</local-command-stdout>"),
            said("<command-name>/effort</command-name><command-args>low</command-args>"),
            said("<local-command-stdout>Set effort level to low (this session only): Quick</local-command-stdout>"),
            said("<local-command-stdout>(no content)</local-command-stdout>"),
        ]);
        let rows: Vec<(Kind, &str)> = log.entries.iter().map(|e| (e.kind, e.text.as_str())).collect();
        let note = "Set effort level to low (this session only): Quick";
        assert_eq!(
            rows,
            [(Kind::User, "/skills"), (Kind::Note, "No changes"), (Kind::User, "/effort low"), (Kind::Note, note)]
        );
        assert_eq!((log.effort.as_deref(), log.turn_open), (Some("low"), false));
        let shown = "<local-command-stdout> \u{1b}[1mContext usage\u{1b}[22m\n⛁ ⛀ ⛶  Haiku 5.5\n⛶ ⛶ ⛝ \n        \u{1b}[38;2;1;2;3m⛁\u{1b}[39m Skills: 7.1k (2%)\n\nSkills · /skills\n├ run: ~120 tokens</local-command-stdout>";
        assert_eq!(run(&[own(shown)]).entries[0].text, "Context usage\nHaiku 5.5\nSkills: 7.1k (2%)");
        let set = "<local-command-stdout>Set model to `Sonnet 5.6` for this session only with `high` effort</local-command-stdout>";
        let log = run(&[said(set)]);
        assert_eq!((log.model.as_deref(), log.effort.as_deref()), (Some("Sonnet 5.6"), Some("high")));
        for words in
            ["Kept model as `Haiku 5.5`", "Model set to Haiku 5.5 for this session only", "Set model to Haiku 5.5"]
        {
            let log = run(&[said(&format!("<local-command-stdout>{words}</local-command-stdout>"))]);
            assert_eq!(log.model.as_deref(), Some("Haiku 5.5"), "{words}");
        }
    }

    #[test]
    fn a_search_says_what_for_an_edit_how_much_and_a_no_is_not_a_failure() {
        let call = |id: &str, name: &str, input: Value| {
            reply(json!([{"type": "tool_use", "id": id, "name": name, "input": input}]), "tool_use", 2)
        };
        let gave = |id: &str, failed: bool, out: &str| {
            line(
                "user",
                json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": out, "is_error": failed}]}),
            )
        };
        let mut edited = gave("t2", false, "ok");
        edited["toolUseResult"] = json!({"structuredPatch": [{"lines": [" a", "-b", "+c", "+d"]}]});
        let log = run(&[
            call("t1", "Grep", json!({"pattern": "fn main", "path": "/Users/me/src"})),
            gave("t1", false, "a.rs"),
            call("t2", "Edit", json!({"file_path": "/x"})),
            edited,
            call("t3", "Bash", json!({"command": "rm x"})),
            gave("t3", true, "The user doesn't want to proceed with this tool use. The tool use was rejected"),
        ]);
        let t = &log.entries[0].tools;
        assert_eq!(t[0].detail, "fn main in ~/src");
        assert_eq!(t[1].result, "+2 -1");
        assert_eq!((t[2].state, t[2].result.as_str()), (ToolState::Stopped, "Declined"));
    }

    /// Bug: a call made from a script (Code Mode) was listed twice, the first time as its script.
    #[test]
    fn a_script_is_the_calls_it_makes() {
        let mut inner =
            reply(json!([{"type": "tool_use", "id": "r1", "name": "Bash", "input": {"command": "ls"}}]), "tool_use", 2);
        inner["isVirtual"] = json!(true);
        let script = json!([{"type": "tool_use", "id": "t1", "name": "REPL", "input": {"code": "await $`ls`", "description": "List the files"}}]);
        let log = run(&[reply(script, "tool_use", 2), inner]);
        let t = &log.entries[0].tools;
        assert_eq!((t[0].detail.as_str(), t[0].wraps, t[1].wraps), ("List the files", true, false));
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
                "content": [{"type": "text", "text": "<tool_use_error>no index</tool_use_error>"}]}]}),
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
        assert_eq!((t.detail.as_str(), t.state), ("Hub", ToolState::Failed));
        assert_eq!(log.entries.len(), 2);
        assert_eq!(log.entries[1].kind, Kind::Error);
        assert_eq!(log.entries[1].text, "Rate limited");
        assert!(!log.turn_open);
        assert_eq!(log.usage.ctx, Some(35_946), "a synthetic message has no usage");
    }

    fn use_of(id: &str, name: &str, input: Value) -> Value {
        reply(json!([{"type": "tool_use", "id": id, "name": name, "input": input}]), "tool_use", 2)
    }

    fn result_of(id: &str, out: &str, more: &Value) -> Value {
        let failed = more["toolDenialKind"].is_string();
        let content = json!([{"type": "tool_result", "tool_use_id": id, "content": out, "is_error": failed}]);
        let mut v = line("user", json!({"role": "user", "content": content}));
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    }

    #[test]
    fn an_open_call_is_whole_until_its_result() {
        let write = use_of("t1", "Write", json!({"file_path": "/w/long.txt", "content": "row 1\nrow 2\nrow 3\n"}));
        let log = run(std::slice::from_ref(&write));
        let call = log.waiting.request(&["long.txt", "row 2", "row 3"]).unwrap();
        assert_eq!(call.text(), Some("row 1\nrow 2\nrow 3\n"));
        assert_eq!(log.waiting.request(&["another.txt"]), None);
        assert!(run(&[write, result_of("t1", "ok", &json!({}))]).waiting.calls.is_empty());
        let log =
            run(&[use_of("t1", "ExitPlanMode", json!({"plan": "# Goal\n1. **Rename** it", "planFilePath": "/p.md"}))]);
        let plan = log.waiting.request(&["Goal", "1. Rename it"]).and_then(|c| c.plan.as_deref());
        assert_eq!(plan, Some("# Goal\n1. **Rename** it"));
    }

    /// Bug: in Code Mode the approved command, or the question, was known from the screen alone: the
    /// call's own record comes after the answer.
    #[test]
    fn what_a_script_writes_out_is_open_until_it_has_run() {
        let code = "const before = await $`ls -la c.txt`.nothrow();\nconst w = await tools.Write({ file_path: '/w/a', content });\nconst run = await tools.Bash({\n  command: `for i in 1 2; do\n  echo \"line $i\"\ndone`,\n  description: \"Two lines\" });";
        let script = use_of("t1", "REPL", json!({"code": code, "description": "Append"}));
        let went_on =
            result_of("t1", "(dispatched #3)", &json!({"toolUseResult": {"evalId": 3, "asyncDispatched": true}}));
        let made = |name: &str, input: Value| {
            let mut v = use_of("r1", name, input);
            v["isVirtual"] = json!(true);
            v
        };
        let mut lines = vec![script, went_on];
        let log = run(&lines);
        let commands =
            |log: &Log| log.waiting.calls.iter().map(|c| c.text().unwrap_or("").to_owned()).collect::<Vec<_>>();
        assert_eq!(commands(&log), ["ls -la c.txt", "", "for i in 1 2; do\n  echo \"line $i\"\ndone"]);
        assert_eq!(log.entries[0].tools[0].state, ToolState::Running);
        lines.extend([
            made("Bash", json!({"command": "ls -la c.txt"})),
            result_of("r1", "c.txt", &json!({"isVirtual": true})),
        ]);
        assert_eq!(commands(&run(&lines)), ["", "for i in 1 2; do\n  echo \"line $i\"\ndone"]);
        let polled = |body: &str| {
            let event = format!(
                "<event nonce=\"n\" kind=\"repl-eval\" at=\"x\" eval=\"3\" ms=\"9\" status=\"settled\">\n{body}\n</event>"
            );
            result_of("p1", &event, &json!({}))
        };
        lines.push(polled("<result>a &lt; b</result>"));
        let log = run(&lines);
        assert!(log.waiting.calls.is_empty());
        let t = &log.entries[0].tools[0];
        assert_eq!((t.state, t.out.as_str()), (ToolState::Done, "a < b"));
        lines.pop();
        lines.push(polled("<error>The user doesn't want to proceed with this tool use. STOP</error>"));
        assert_eq!(run(&lines).entries[0].tools[0].state, ToolState::Stopped);

        let questions = json!([{"question": "Which?", "header": "H", "options": [{"label": "A"}, {"label": "B"}]}]);
        let asks = json!({"code": format!("const r = await tools.AskUserQuestion({{questions: {questions}}});\nr")});
        let mut lines = vec![use_of("t2", "REPL", asks)];
        assert_eq!(run(&lines).waiting.asks[0].questions[0].q, "Which?");
        lines.extend([
            made("AskUserQuestion", json!({"questions": questions})),
            result_of("r1", "", &json!({"toolUseResult": {"answers": {"Which?": "A"}}})),
        ]);
        assert!(run(&lines).waiting.asks.is_empty());
    }

    #[test]
    fn a_call_refused_by_a_person_a_stop_and_a_rule_end_differently() {
        let end = |kind: &str| {
            let mut log = run(&[
                use_of("t1", "Bash", json!({"command": "rm x"})),
                result_of("t1", "No.", &json!({"toolDenialKind": kind})),
            ]);
            let t = log.entries[0].tools.remove(0);
            (t.state, t.result)
        };
        assert_eq!(end("user-rejected"), (ToolState::Stopped, "Declined".into()));
        assert_eq!(end("cancelled"), (ToolState::Stopped, "Interrupted".into()));
        assert_eq!(end("permission-rule"), (ToolState::Failed, "Blocked".into()));
    }

    /// Bug: a reply that was stopped half way looked complete.
    #[test]
    fn a_stopped_reply_says_so_once() {
        let stop = |text: &str| line("user", json!({"role": "user", "content": [{"type": "text", "text": text}]}));
        let half = reply(json!([{"type": "text", "text": "One, two,"}]), "tool_use", 2);
        let halt = stop("[Request interrupted by user]");
        let log = run(&[half, halt.clone(), halt]);
        let rows: Vec<(Kind, &str)> = log.entries.iter().map(|e| (e.kind, e.text.as_str())).collect();
        assert_eq!(rows, [(Kind::Assistant, "One, two,"), (Kind::Note, "Interrupted")]);
        // The CLI quits: only a turn still open was cut short.
        let ask = stop("Count to three");
        for (end, rows) in [("tool_use", 3), ("end_turn", 2)] {
            let mut log = run(&[ask.clone(), reply(json!([{"type": "text", "text": "One"}]), end, 2)]);
            log.gone(&mut Vec::new());
            assert_eq!(log.entries.len(), rows, "{end}");
        }
        let log = run(&[
            use_of("t1", "Bash", json!({"command": "rm x"})),
            result_of("t1", "No.", &json!({"toolDenialKind": "user-rejected"})),
            stop("[Request interrupted by user for tool use]"),
        ]);
        assert_eq!(log.entries.len(), 1, "the declined call says it");
    }

    #[test]
    fn a_command_that_did_not_run_says_why() {
        let why = "Skill \"plan\" is disabled via skillOverrides.";
        let log = run(&[
            json!({"type": "system", "subtype": "informational", "content": why, "isMeta": false, "level": "warning"}),
        ]);
        assert_eq!((log.entries[0].kind, log.entries[0].text.as_str()), (Kind::Note, why));
    }

    /// Bug: past the end of plan mode, the model that planned was named until the next reply.
    #[test]
    fn plan_mode_s_model_is_not_named_past_its_end() {
        let mode = |m: &str| json!({"type": "permission-mode", "permissionMode": m});
        let said = || reply(json!([{"type": "text", "text": "x"}]), "end_turn", 2);
        let model = |lines: &[Value]| run(lines).model;
        assert!(told(&mode("plan").to_string()), "{}", mode("plan"));
        assert!(model(&[mode("plan"), said(), mode("plan")]).is_some());
        assert_eq!(model(&[mode("plan"), said(), mode("default")]), None);
        assert!(model(&[mode("default"), said(), mode("acceptEdits")]).is_some(), "the same model");
        let approved = result_of("t1", "ok", &json!({"toolUseResult": {"plan": "1. Go"}}));
        let left = [mode("plan"), said(), use_of("t1", "ExitPlanMode", json!({"plan": "1. Go"})), approved];
        assert_eq!(model(&left), None);
        assert!(model(&[&left[..], &[said(), mode("default")]].concat()).is_some(), "the mode's record comes later");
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
        assert_eq!(log.entries.len(), 2);
        assert_eq!(log.entries[0].text, "/model opus");
        assert_eq!((log.entries[1].kind, log.entries[1].text.as_str()), (Kind::Note, "Set model to Opus"));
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
