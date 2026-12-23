//! The chat every agent's transcript is read into: entries, the open turn, and
//! how much of the context window is used.
//! Each agent module maps one transcript line into calls on [`Log`].

use crate::ask::Ask;
use crate::media::{Picture, parts, picture};
pub use crate::parse::{clip, utc_ms};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::sync::Arc;

pub mod script;

pub const MAX_TEXT: usize = 60_000;
/// The arguments that are a command line.
const COMMANDS: [&str; 3] = ["command", "cmd", "CommandLine"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    User,
    Assistant,
    Thinking,
    Tools,
    Checkpoint,
    Error,
    /// What a command of the agent's own printed; not a reply.
    Note,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::User => "user",
            Kind::Assistant => "assistant",
            Kind::Thinking => "thinking",
            Kind::Tools => "tools",
            Kind::Checkpoint => "checkpoint",
            Kind::Error => "error",
            Kind::Note => "note",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolState {
    Running,
    Done,
    Failed,
    /// The person said no to it, or stopped the turn it was in.
    Stopped,
}

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub detail: String,
    /// Its arguments in full, where the detail leaves some out.
    pub args: String,
    /// It asks the person something; the detail is the question.
    asks: bool,
    /// It only ran the calls listed after it (Claude Code's REPL).
    pub wraps: bool,
    pub state: ToolState,
    pub out: String,
    /// What it gave back, in a few words.
    pub result: String,
    /// When it was called and when its result came, in ms since 1970, where the transcript says.
    pub t0: Option<u64>,
    pub t1: Option<u64>,
    images: Vec<Arc<Picture>>,
}

impl Tool {
    fn json(&self) -> Value {
        let s = match self.state {
            ToolState::Running => "run",
            ToolState::Done => "ok",
            ToolState::Failed => "err",
            ToolState::Stopped => "off",
        };
        let (kind, run, done) = if self.asks { ("ask", "Asking".into(), "Asked".into()) } else { verb(&self.name) };
        let mut v = json!({"name": self.name, "kind": kind, "run": run, "done": done,
            "detail": self.detail, "s": s,
            "has": {"d": !self.args.is_empty(), "o": !self.out.is_empty(), "images": !self.images.is_empty()}});
        if !self.result.is_empty() {
            v["result"] = json!(self.result);
        }
        if self.wraps {
            v["wraps"] = json!(true);
        }
        times(&mut v, self.t0, self.t1);
        if !self.images.is_empty() {
            v["images"] = ids(&self.images);
        }
        v
    }

    /// Its arguments and output in full.
    pub fn whole(&self) -> Value {
        json!({"d": self.args, "o": self.out, "images": ids(&self.images)})
    }
}

fn ids(images: &[Arc<Picture>]) -> Value {
    json!(images.iter().map(|p| &p.id).collect::<Vec<_>>())
}

fn times(v: &mut Value, t0: Option<u64>, t1: Option<u64>) {
    for (key, t) in [("t0", t0), ("t1", t1)] {
        if let Some(t) = t {
            v[key] = json!(t);
        }
    }
}

/// What a tool does, whatever its harness calls it: (kind, while it runs, once it has).
fn verb(tool: &str) -> (&'static str, String, String) {
    // "mcp__server__tool"
    let name = tool.rsplit("__").next().unwrap_or(tool);
    let (kind, run, done) = match name.to_ascii_lowercase().as_str() {
        "read" | "read_file" | "view_file" | "view" | "view_image" | "notebookread" | "ls" | "list_dir" => {
            ("read", "Reading", "Read")
        }
        "grep" | "glob" | "find" | "search" | "grep_search" | "find_by_name" | "codebase_search" | "toolsearch" => {
            ("search", "Searching", "Searched")
        }
        "websearch" | "web_search" | "search_web" => ("web", "Searching", "Searched"),
        "webfetch" | "web_fetch" | "fetch" | "fetch_content" | "read_url_content" => ("web", "Fetching", "Fetched"),
        "edit"
        | "edit_file"
        | "multiedit"
        | "write"
        | "notebookedit"
        | "apply_patch"
        | "write_file"
        | "write_to_file"
        | "replace_file_content"
        | "multi_replace_file_content" => ("edit", "Editing", "Edited"),
        "bash" | "bashoutput" | "exec" | "exec_command" | "run_command" | "shell" | "write_stdin" | "repl" => {
            ("run", "Running", "Ran")
        }
        _ => {
            let name = name.replace('_', " ");
            return ("other", format!("Using {name}"), format!("Used {name}"));
        }
    };
    (kind, run.into(), done.into())
}

/// The output in a few words: its one short line, or how many it has. JSON is for the model.
fn gist(out: &str) -> String {
    let json = out.starts_with(['{', '[']) && serde_json::from_str::<Value>(out).is_ok();
    match out.lines().count() {
        0 => String::new(),
        1 if json && matches!(dense(out).as_str(), "{}" | "[]") => String::new(),
        1 if !json && out.chars().count() <= 40 => out.to_owned(),
        1 => "1 line".into(),
        n => format!("{n} lines"),
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub kind: Kind,
    pub text: String,
    pub tools: Vec<Tool>,
    /// When a thought began and ended.
    pub t0: Option<u64>,
    pub t1: Option<u64>,
    images: Vec<Arc<Picture>>,
}

impl Entry {
    pub fn json(&self, i: usize) -> Value {
        let mut v = json!({"i": i, "k": self.kind.word()});
        if !self.text.is_empty() {
            v["t"] = json!(self.text);
        }
        if !self.images.is_empty() {
            v["images"] = ids(&self.images);
        }
        times(&mut v, self.t0, self.t1);
        if !self.tools.is_empty() {
            v["tools"] = self.tools.iter().map(Tool::json).collect();
        }
        v
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    /// Tokens in the context window as of the last answer.
    pub ctx: Option<u64>,
    /// The context window's size.
    pub win: Option<u64>,
}

impl Usage {
    /// {"ctx","win"}, absent fields left out.
    pub fn json(&self) -> Value {
        let mut v = json!({});
        if let Some(c) = self.ctx {
            v["ctx"] = json!(c);
        }
        if let Some(w) = self.win {
            v["win"] = json!(w);
        }
        v
    }
}

struct Pending {
    entry: usize,
    tool: usize,
    id: Option<String>,
    ask: Option<Ask>,
    /// How many of the open calls are its: itself, or what its script calls.
    open: usize,
    /// How one of those ended, where that isn't well.
    end: Option<(ToolState, String)>,
}

/// What the transcript says the agent waits on: the text the screen has room for only a part of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waiting {
    /// The questions, oldest first.
    pub asks: Vec<Ask>,
    /// The calls without a result, oldest first: one of them is what an approval asks about.
    pub calls: Vec<OpenCall>,
}

/// A call to approve, whole: what it would do, in the fields that apply. Without any, a script makes
/// it with values only the script has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpenCall {
    pub command: Option<String>,
    /// The file it reads, writes or edits.
    pub path: Option<String>,
    /// What it writes there.
    pub content: Option<String>,
    /// What it changes there: rows with "-" and "+", or the patch.
    pub edit: Option<String>,
    pub plan: Option<String>,
}

impl Waiting {
    /// The open call these rows of the screen are from: the only one that has them all, in order. The
    /// rows come without what the CLI draws beside the text ("$ ", line numbers, scroll cues, an edit's
    /// unchanged lines); a "…" at either end is fine, a file's path comes first. None when that is none
    /// or can be another: only the screen says what is asked then.
    pub fn request(&self, rows: &[&str]) -> Option<&OpenCall> {
        let bare = |r: &str| dense(r.trim().trim_start_matches(['~', '…']).trim_end_matches('…'));
        let rows: Vec<String> = rows.iter().map(|r| bare(r)).filter(|r| !r.is_empty()).collect();
        // A part can be of a call that only its script knows, too.
        let known = !self.calls.iter().any(|c| *c == OpenCall::default());
        let mut fits = self.calls.iter().filter(|c| c.shows(&rows).is_some_and(|whole| whole || known));
        let first = fits.next()?;
        fits.all(|c| c == first).then_some(first)
    }

    /// Whether a command has these rows as lines of its own, and others over or under them.
    pub fn goes_on(&self, rows: &str) -> bool {
        let shown = dense(rows);
        let part = |command: &str| {
            let lines: Vec<String> = command.lines().map(dense).filter(|l| !l.is_empty()).collect();
            (0..lines.len()).any(|from| {
                let mut rest = shown.as_str();
                let more = |l: &&String| rest.strip_prefix(l.as_str()).map(|r| rest = r).is_some();
                let n = lines[from..].iter().take_while(more).count();
                rest.is_empty() && n > 0 && n < lines.len()
            })
        };
        !shown.is_empty() && self.calls.iter().filter_map(|c| c.command.as_deref()).any(part)
    }
}

/// Whether the rows are in the text, one behind the other, with `least` letters: None if not, and whether
/// they are all of it.
fn found(rows: &[String], text: &str, least: usize) -> Option<bool> {
    let whole = rows.concat() == text;
    let mut rest = text;
    let all = rows.iter().all(|r| rest.split_once(r.as_str()).map(|(_, behind)| rest = behind).is_some());
    (whole || all && rows.iter().map(|r| r.chars().count()).sum::<usize>() >= least).then_some(whole)
}

/// Fewer letters than this can be in any command.
const ENOUGH: usize = 8;

fn dense(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

const PATHS: [&str; 7] = ["file_path", "notebook_path", "path", "Path", "TargetFile", "AbsolutePath", "DirectoryPath"];
const CONTENTS: [&str; 4] = ["content", "Content", "CodeContent", "new_source"];
const OLD: [&str; 4] = ["old_string", "oldText", "Target", "TargetContent"];
const NEW: [&str; 4] = ["new_string", "newText", "Replacement", "ReplacementContent"];
const EDITS: [&str; 3] = ["edits", "Edits", "ReplacementChunks"];

impl OpenCall {
    /// Whether an argument of this name is one of the fields.
    pub fn has(key: &str) -> bool {
        [&COMMANDS[..], &PATHS, &CONTENTS, &OLD, &NEW, &EDITS, &["plan"]].iter().any(|keys| keys.contains(&key))
    }

    /// Whether these rows, without space, are from this call, and whether they are all it does.
    fn shows(&self, rows: &[String]) -> Option<bool> {
        if rows.is_empty() {
            return None;
        }
        if let Some(command) = &self.command {
            return found(rows, &dense(command), ENOUGH);
        }
        // The path as far as it is drawn, cut to the pane's width.
        let path = self.path.as_deref().map(|p| dense(p).replace('\\', "/"));
        let named = path.and_then(|path| {
            let is = |n: &usize| {
                let drawn = rows[..*n].concat().replace('\\', "/");
                let end = |long: &str, short: &str| {
                    long.strip_suffix(short).is_some_and(|l| l.is_empty() || l.ends_with('/'))
                };
                end(&path, drawn.trim_start_matches("./")) || end(&drawn, path.trim_start_matches("./"))
            };
            (1..=rows.len().min(8)).find(is)
        });
        let (rows, text) = (&rows[named.unwrap_or(0)..], self.text().map(dense).unwrap_or_default());
        if rows.is_empty() {
            return Some(false);
        }
        if let Some(plan) = &self.plan {
            // Drawn without its Markdown signs.
            let words = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            return found(&rows.iter().map(|r| words(r)).collect::<Vec<_>>(), &words(plan), ENOUGH);
        }
        // Beside the file's name a short row is enough.
        found(rows, &text, if named.is_some() { 1 } else { ENOUGH })
    }

    /// From a call's arguments, whichever harness spells them. None for a call with nothing to show.
    pub fn of(args: &Value) -> Option<OpenCall> {
        let text = |v: &Value, keys: &[&str]| keys.iter().find_map(|k| v[*k].as_str()).map(str::to_owned);
        let edit = |v: &Value| {
            let (old, new) = (text(v, &OLD), text(v, &NEW));
            (old.is_some() || new.is_some()).then(|| difference(&old.unwrap_or_default(), &new.unwrap_or_default()))
        };
        let edits: Vec<String> = match EDITS.iter().find_map(|k| args[*k].as_array()) {
            Some(list) => list.iter().filter_map(edit).collect(),
            None => edit(args).into_iter().collect(),
        };
        let call = OpenCall {
            command: COMMANDS.iter().find_map(|k| arg_text(&args[*k])),
            path: text(args, &PATHS),
            content: text(args, &CONTENTS),
            edit: (!edits.is_empty()).then(|| edits.join("\n")),
            plan: text(args, &["plan"]),
        };
        (call != OpenCall::default()).then_some(call)
    }

    /// What it would do: the command, the edit, the new content or the plan.
    pub fn text(&self) -> Option<&str> {
        [&self.command, &self.edit, &self.content, &self.plan].into_iter().find_map(|f| f.as_deref())
    }
}

/// An edit as rows: " " for the lines at either end that stay, "-" for those it takes, "+" for those it adds.
fn difference(old: &str, new: &str) -> String {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = old[same..].iter().rev().zip(new[same..].iter().rev()).take_while(|(a, b)| a == b).count();
    let row = |sign: char| move |l: &&str| format!("{sign}{l}");
    let gone = old[same..old.len() - tail].iter().map(row('-'));
    let more = new[same..new.len() - tail].iter().map(row('+'));
    let rows = old[..same].iter().map(row(' ')).chain(gone).chain(more);
    rows.chain(old[old.len() - tail..].iter().map(row(' '))).collect::<Vec<_>>().join("\n")
}

#[derive(Default)]
pub struct Log {
    pub entries: Vec<Entry>,
    /// The active Codex rollout's advertised $ mentions, including plugin skills.
    pub codex_skills: Option<Vec<Value>>,
    pub uploads: Option<std::path::PathBuf>,
    pub workspace: Option<std::path::PathBuf>,
    /// A message was sent and the turn it started hasn't ended.
    pub turn_open: bool,
    /// The model the last reply came from, as the agent names it.
    pub model: Option<String>,
    pub effort: Option<String>,
    pub usage: Usage,
    pub waiting: Waiting,
    /// Whether Claude Code is in plan mode, which can have a model of its own.
    pub planning: Option<bool>,
    /// When the line being read was written, and the one before it.
    now: Option<u64>,
    before: Option<u64>,
    pending: VecDeque<Pending>,
    /// The call that settled last.
    settled: Option<(usize, usize)>,
}

impl Log {
    /// The next transcript line was written at `ms`.
    pub fn at(&mut self, ms: Option<u64>) {
        self.before = std::mem::replace(&mut self.now, ms).or(self.before);
    }

    /// The call just added is a question for the person.
    pub fn asks(&mut self, ask: Option<Ask>) {
        let Some(ask) = ask else { return };
        if let Some(p) = self.pending.back_mut() {
            p.ask = Some(ask.clone());
            if let Some(t) = self.entries.get_mut(p.entry).and_then(|e| e.tools.get_mut(p.tool)) {
                // A row is one line; a question may be paragraphs.
                let q = ask.questions[0].q.split_whitespace().collect::<Vec<_>>().join(" ");
                let was = std::mem::replace(&mut t.detail, clip(&q, 200));
                if t.args.is_empty() {
                    t.args = was;
                }
                t.asks = true;
            }
        }
        // The record of a question that a script asked has the same questions.
        self.waiting.asks.retain(|a| a.questions != ask.questions);
        self.waiting.asks.push(ask);
    }

    /// The commands and edits the script just added calls, in order.
    pub fn opens(&mut self, calls: Vec<OpenCall>) {
        let Some(p) = self.pending.back_mut() else { return };
        let before = self.waiting.calls.len() - p.open;
        p.open = calls.len();
        self.waiting.calls.truncate(before);
        self.waiting.calls.extend(calls);
    }

    /// One of them ended, so it waits no more; `end` where it failed or was refused, which is
    /// then how the script ends.
    pub fn ran(&mut self, is: impl Fn(&OpenCall) -> bool, end: Option<(ToolState, String)>) {
        let at = self.waiting.calls.iter().position(is);
        let mut upto = 0;
        let owner = self.pending.iter().position(|p| {
            upto += p.open;
            at.is_some_and(|at| at < upto)
        });
        let Some(p) = owner.or(self.pending.len().checked_sub(1)).and_then(|i| self.pending.get_mut(i)) else { return };
        p.end = p.end.take().or(end);
        if let Some(at) = at {
            p.open -= 1;
            self.waiting.calls.remove(at);
        }
    }

    /// The row of a call named `was` for want of better, now that this is known.
    pub fn named(&mut self, was: &str, detail: &str, changed: &mut Vec<usize>) {
        for p in &self.pending {
            if let Some(t) =
                self.entries.get_mut(p.entry).and_then(|e| e.tools.get_mut(p.tool)).filter(|t| t.detail == was)
            {
                detail.clone_into(&mut t.detail);
                changed.push(p.entry);
                return;
            }
        }
    }

    /// The thought just added took from the line before it to this one.
    pub fn thought(&mut self) {
        if let Some(i) = self.last_is(Kind::Thinking) {
            let e = &mut self.entries[i];
            e.t0 = e.t0.or(self.before);
            e.t1 = self.now.filter(|_| e.t0.is_some());
        }
    }

    /// One call's arguments and output, as the "tool" op answers.
    pub fn whole(&self, i: usize, n: usize) -> Option<Value> {
        self.entries.get(i)?.tools.get(n).map(Tool::whole)
    }

    pub fn last_is(&self, kind: Kind) -> Option<usize> {
        self.entries.last().filter(|e| e.kind == kind).map(|_| self.entries.len() - 1)
    }

    pub fn push(&mut self, kind: Kind, text: &str, changed: &mut Vec<usize>) -> usize {
        self.entries.push(Entry {
            kind,
            text: clip(text, MAX_TEXT),
            tools: Vec::new(),
            t0: None,
            t1: None,
            images: Vec::new(),
        });
        let i = self.entries.len() - 1;
        changed.push(i);
        i
    }

    /// Adds to the last entry when it is of the same kind, else starts one.
    pub fn append(&mut self, kind: Kind, text: &str, changed: &mut Vec<usize>) {
        let (text, images) =
            crate::media::markdown(text, self.workspace.as_deref().filter(|_| kind == Kind::Assistant));
        let text = text.as_ref();
        let i = match self.last_is(kind) {
            Some(i) => {
                let e = &mut self.entries[i];
                // The same block again is left out; one that only ends the same way is not.
                if e.text.is_empty() {
                    e.text = clip(text, MAX_TEXT);
                } else if !text.is_empty() && e.text != text && !e.text.ends_with(&format!("\n\n{text}")) {
                    e.text = clip(&format!("{}\n\n{}", e.text, text), MAX_TEXT);
                }
                changed.push(i);
                i
            }
            None => self.push(kind, text, changed),
        };
        let row = &mut self.entries[i].images;
        row.extend(images.into_iter().take(8usize.saturating_sub(row.len())));
    }

    /// A message from the person starts a turn; tools still running belonged to the one before.
    pub fn user(&mut self, text: &str, changed: &mut Vec<usize>) {
        self.settle_all(changed);
        self.turn_open = true;
        if !text.is_empty() {
            self.push(Kind::User, text, changed);
        }
    }

    pub fn user_message<'a>(&mut self, text: &str, content: impl Iterator<Item = &'a Value>, changed: &mut Vec<usize>) {
        let images: Vec<_> = content
            .filter_map(|v| picture(v).or_else(|| crate::media::uploaded(self.uploads.as_deref()?, v)))
            .take(8)
            .collect();
        if text.is_empty() && images.is_empty() {
            return;
        }
        self.settle_all(changed);
        self.turn_open = true;
        let i = self.push(Kind::User, text, changed);
        self.entries[i].images = images;
    }

    pub fn assistant_images(&mut self, content: &Value, changed: &mut Vec<usize>) -> bool {
        let mut images = parts(content).filter_map(picture).peekable();
        if images.peek().is_none() {
            return false;
        }
        let i = self.last_is(Kind::Assistant).unwrap_or_else(|| self.push(Kind::Assistant, "", changed));
        let row = &mut self.entries[i].images;
        row.extend(images.take(8usize.saturating_sub(row.len())));
        changed.push(i);
        true
    }

    /// A boundary event may be followed by its human-readable summary.
    pub fn checkpoint(&mut self, summary: &str, changed: &mut Vec<usize>) {
        let text = clip(summary.trim(), 4000);
        if let Some(i) = self.last_is(Kind::Checkpoint) {
            if self.entries[i].text.is_empty() && !text.is_empty() {
                self.entries[i].text = text;
                changed.push(i);
            }
        } else {
            self.push(Kind::Checkpoint, &text, changed);
        }
        self.usage.ctx = None;
    }

    /// A tool call, into the tools entry at the end (or a new one).
    pub fn tool(&mut self, id: Option<&str>, name: &str, detail: &str, changed: &mut Vec<usize>) {
        let entry = match self.last_is(Kind::Tools) {
            Some(i) => i,
            None => self.push(Kind::Tools, "", changed),
        };
        let e = &mut self.entries[entry];
        e.tools.push(Tool {
            name: name.to_string(),
            detail: detail.to_string(),
            args: String::new(),
            asks: false,
            wraps: false,
            state: ToolState::Running,
            out: String::new(),
            result: String::new(),
            t0: self.now,
            t1: None,
            images: Vec::new(),
        });
        let tool = e.tools.len() - 1;
        let id = id.map(str::to_string);
        self.pending.push_back(Pending { entry, tool, id, ask: None, open: 0, end: None });
        changed.push(entry);
    }

    /// The call just added in full: a command as it is, other arguments as JSON.
    pub fn args(&mut self, args: &Value) {
        self.opens(OpenCall::of(args).into_iter().collect());
        let Some(t) = self.pending.back().and_then(|p| self.entries.get_mut(p.entry)?.tools.get_mut(p.tool)) else {
            return;
        };
        let text = match args {
            Value::String(s) => s.clone(),
            Value::Object(o) if o.keys().any(|k| COMMANDS.contains(&k.as_str())) => {
                COMMANDS.iter().find_map(|k| arg_text(&o.get(*k).cloned().unwrap_or_default())).unwrap_or_default()
            }
            Value::Object(o) => {
                let mut said =
                    o.iter().filter(|(k, _)| !matches!(k.as_str(), "description" | "toolSummary" | "toolAction"));
                match (said.next(), said.next()) {
                    (None, _) => String::new(),
                    (Some((_, Value::String(s))), None) => s.clone(),
                    _ => serde_json::to_string_pretty(args).unwrap_or_default(),
                }
            }
            _ => String::new(),
        };
        if text.trim() != t.detail {
            t.args = clip(text.trim(), MAX_TEXT);
        }
    }

    /// A tool's result: the call with this id, or without one the oldest still waiting.
    pub fn settle(&mut self, id: Option<&str>, failed: bool, out: &str, changed: &mut Vec<usize>) {
        self.result(id, failed, out, &Value::Null, changed);
    }

    pub fn result(&mut self, id: Option<&str>, failed: bool, out: &str, content: &Value, changed: &mut Vec<usize>) {
        self.settled = None;
        let at = match id {
            Some(id) => self.pending.iter().position(|p| p.id.as_deref() == Some(id)),
            None => (!self.pending.is_empty()).then_some(0),
        };
        let before: usize = self.pending.iter().take(at.unwrap_or(0)).map(|p| p.open).sum();
        let Some(p) = at.and_then(|i| self.pending.remove(i)) else { return };
        // A question asked in the conversation outlives its call: a message answers it.
        let ask = p.ask.filter(|a| failed || !a.via_message);
        if let Some(i) = ask.and_then(|ask| self.waiting.asks.iter().position(|a| *a == ask)) {
            self.waiting.asks.remove(i);
        }
        self.waiting.calls.drain(before..before + p.open);
        let Some(entry) = self.entries.get_mut(p.entry) else { return };
        let count: usize = entry.tools.iter().map(|t| t.images.len()).sum();
        let Some(t) = entry.tools.get_mut(p.tool) else { return };
        t.state = if failed { ToolState::Failed } else { ToolState::Done };
        let said = if t.asks { answered(out) } else { None };
        let out = said.as_deref().unwrap_or(out).trim();
        // "Script error:" says what failed on the next line.
        let why = || out.lines().find(|l| !l.trim_end().ends_with(':')).or(out.lines().next()).unwrap_or("Failed");
        t.result = if failed { clip(why(), 60) } else { gist(out) };
        if !failed && t.name == "apply_patch" {
            let count = |c| t.args.lines().filter(|l| l.starts_with(c)).count();
            t.result = changes(count('+'), count('-'));
        }
        if let Some((state, words)) = p.end {
            (t.state, t.result) = (state, words);
        }
        // After what it gave while it still ran (hold()).
        t.out = clip(format!("{}\n{out}", t.out).trim(), MAX_TEXT);
        t.t1 = self.now.filter(|_| t.t0.is_some());
        t.images.extend(parts(content).filter_map(picture).take(8usize.saturating_sub(count)));
        self.settled = Some((p.entry, p.tool));
        changed.push(p.entry);
    }

    /// The call that settled last gave this, in a few words.
    pub fn gave(&mut self, words: &str) {
        if let Some(t) = self.settled.and_then(|(e, n)| self.entries.get_mut(e)?.tools.get_mut(n)) {
            words.clone_into(&mut t.result);
        }
    }

    /// The call that settled last didn't fail: the person said no ("Declined"), or stopped it.
    pub fn stopped(&mut self, words: &str) {
        let t = self.settled.and_then(|(e, n)| self.entries.get_mut(e)?.tools.get_mut(n));
        if let Some(t) = t.filter(|t| t.state != ToolState::Stopped) {
            t.state = ToolState::Stopped;
            words.clone_into(&mut t.result);
        }
    }

    /// The call goes on in the background, under this name; `out` is what it gave so far.
    pub fn hold(&mut self, id: &str, cell: &str, out: &str, changed: &mut Vec<usize>) {
        let Some(p) = self.pending.iter_mut().find(|p| p.id.as_deref() == Some(id)) else { return };
        p.id = Some(cell.to_owned());
        if let Some(t) = self.entries.get_mut(p.entry).and_then(|e| e.tools.get_mut(p.tool)) {
            t.out = clip(format!("{}\n{}", t.out, out.trim()).trim(), MAX_TEXT);
        }
        changed.push(p.entry);
    }

    /// Whether the call `id` waits for one that goes on in the background: its result is that one's.
    pub fn resume(&mut self, cell: &str, id: Option<&str>) -> bool {
        let held = self.pending.iter_mut().find(|p| p.id.as_deref() == Some(cell));
        held.map(|p| p.id = id.map(str::to_owned)).is_some()
    }

    /// The call before this one only ran it.
    pub fn inside(&mut self, wrapper: &str) {
        let e = self.entries.last_mut().filter(|e| e.kind == Kind::Tools);
        if let Some(t) = e.and_then(|e| e.tools.iter_mut().rev().find(|t| t.name == wrapper)) {
            t.wraps = true;
        }
    }

    /// The turn was stopped, and what still ran in it.
    pub fn stop(&mut self, changed: &mut Vec<usize>) {
        self.halt(changed);
        // Without a call that says so, what was written so far would look like all of it.
        let cut = |e: &Entry| e.kind != Kind::Note && e.tools.iter().all(|t| t.state != ToolState::Stopped);
        if self.entries.last().is_some_and(cut) {
            self.push(Kind::Note, "Interrupted", changed);
        }
    }

    /// The agent is gone, in the middle of a turn or after one.
    pub fn gone(&mut self, changed: &mut Vec<usize>) {
        if self.turn_open { self.stop(changed) } else { self.halt(changed) }
    }

    fn halt(&mut self, changed: &mut Vec<usize>) {
        for p in &mut self.pending {
            if let Some(t) = self.entries.get_mut(p.entry).and_then(|e| e.tools.get_mut(p.tool)) {
                t.state = ToolState::Stopped;
                t.result = p.end.take().map_or("Interrupted".into(), |(_, words)| words);
            }
        }
        self.settle_all(changed);
        self.turn_open = false;
    }

    /// Tool calls still waiting when a new turn starts were cut short.
    pub fn settle_all(&mut self, changed: &mut Vec<usize>) {
        self.waiting = Waiting::default();
        while let Some(p) = self.pending.pop_front() {
            if let Some(t) = self.entries.get_mut(p.entry).and_then(|e| e.tools.get_mut(p.tool)) {
                if t.state == ToolState::Running {
                    t.state = ToolState::Done;
                }
                changed.push(p.entry);
            }
        }
    }
}

/// The answers in what a question tool gave back, which is written for the model.
fn answered(out: &str) -> Option<String> {
    fn text(v: &Value) -> Vec<String> {
        match v {
            Value::String(s) => vec![s.clone()],
            // Codex: ["None of the above", "user_note: Teal"]
            Value::Array(a) => {
                let note = a.iter().filter_map(Value::as_str).find_map(|s| s.strip_prefix("user_note: "));
                note.map_or_else(|| a.iter().flat_map(text).collect(), |note| vec![note.to_owned()])
            }
            Value::Object(o) => match o.get("answer").or(o.get("answers")) {
                Some(v) => text(v),
                None => o.values().flat_map(text).collect(),
            },
            _ => Vec::new(),
        }
    }
    let said = match serde_json::from_str::<Value>(out) {
        // A script that prints what it got as JSON.
        Ok(Value::String(inner)) if inner.starts_with('{') => return answered(&inner),
        Ok(v) if v.is_object() => text(&v["answers"]),
        // "Color: user selected: 1. Red", "Color: user wrote: my own"
        _ => out
            .lines()
            .filter_map(|l| {
                let picked = l.split_once(": user selected: ").map(|(_, a)| crate::parse::strip_number(a));
                picked.or(l.split_once(": user wrote: ").map(|(_, a)| a)).map(str::to_owned)
            })
            .collect(),
    };
    (!said.is_empty()).then(|| said.join("; "))
}

/// The lines an edit added and took, in a few words.
pub fn changes(more: usize, less: usize) -> String {
    match (more, less) {
        (0, 0) => String::new(),
        (more, 0) => format!("+{more}"),
        (0, less) => format!("-{less}"),
        (more, less) => format!("+{more} -{less}"),
    }
}

/// What a search looks for, and where: "fn main in src/".
pub fn searched(args: &Value, what: &[&str], places: &[&str], home: &str) -> String {
    let get =
        |keys: &[&str]| keys.iter().find_map(|k| args[*k].as_str()).filter(|s| !s.is_empty()).map(|s| short(s, home));
    match (get(what), get(places)) {
        (Some(what), Some(place)) => format!("{what} in {place}"),
        (what, place) => what.or(place).unwrap_or_default(),
    }
}

/// The text of a string, or of the text parts of a content array; other parts are left out.
pub fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(|x| x.as_str().or(x["text"].as_str()))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The argument a person knows a call by: the first of keys that is set, else
/// the first string argument not in skip. One line, home as "~".
pub fn detail(args: &Value, keys: &[&str], skip: &[&str], home: &str) -> String {
    let mut s = keys.iter().find_map(|k| arg_text(&args[*k]));
    if s.is_none()
        && let Some(o) = args.as_object()
    {
        s = o.iter().filter(|(k, _)| !skip.contains(&k.as_str())).find_map(|(_, v)| v.as_str().map(str::to_string));
    }
    short(&s.unwrap_or_default(), home)
}

/// A string, or a command given as argv (["bash", "-lc", "ls"] reads "ls").
pub fn arg_text(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        return Some(s.to_string());
    }
    let words: Vec<&str> = v.as_array()?.iter().map(Value::as_str).collect::<Option<_>>()?;
    match words.as_slice() {
        [_, flag, cmd] if matches!(*flag, "-c" | "-lc") => Some(cmd.to_string()),
        [] => None,
        w => Some(w.join(" ")),
    }
}

/// The first line, clipped, with the home folder as "~".
pub fn short(s: &str, home: &str) -> String {
    let s = match in_home(s, home) {
        Some(rest) => format!("~{rest}"),
        None => s.to_string(),
    };
    clip(s.trim().lines().next().unwrap_or(""), 240)
}

/// What follows home in s, where s is in it: a Windows home in any case, with either slash.
fn in_home<'a>(s: &'a str, home: &str) -> Option<&'a str> {
    let home = crate::host::plain(home);
    let home = home.trim_end_matches(['/', '\\']);
    if home.is_empty() {
        return None;
    }
    let windows = crate::host::windows_path(home);
    let head = s.get(..home.len())?;
    let rest = &s[home.len()..];
    let same =
        if windows { head.replace('\\', "/").eq_ignore_ascii_case(&home.replace('\\', "/")) } else { head == home };
    let next = rest.chars().next();
    (same && (next.is_none() || next == Some('/') || (windows && next == Some('\\')))).then_some(rest)
}

/// The text between <tag> and </tag>.
pub fn tag<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let a = s.find(&open)? + open.len();
    let b = s[a..].find(&format!("</{name}>"))? + a;
    Some(&s[a..b])
}

/// The first line of a file, as JSON. Reads at most 1 MiB.
pub fn first_line(path: &Path) -> Option<Value> {
    let f = std::fs::File::open(path).ok()?;
    let mut line = Vec::new();
    BufReader::new(f.take(1 << 20)).read_until(b'\n', &mut line).ok()?;
    serde_json::from_slice(&line).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_settle_by_id_or_in_order() {
        let mut log = Log::default();
        let mut ch = Vec::new();
        log.tool(Some("a"), "Read", "x", &mut ch);
        log.tool(Some("b"), "Bash", "ls", &mut ch);
        log.settle(Some("b"), true, " boom ", &mut ch);
        log.settle(Some("nope"), false, "", &mut ch);
        let tools = &log.entries[0].tools;
        assert_eq!((tools[0].state, tools[1].state), (ToolState::Running, ToolState::Failed));
        assert_eq!(tools[1].out, "boom");
        log.settle(None, false, "ok", &mut ch);
        assert_eq!(log.entries[0].tools[0].state, ToolState::Done);
        assert_eq!(log.entries.len(), 1, "calls in a row share one entry");
    }

    #[test]
    fn a_message_settles_what_still_runs_and_opens_the_turn() {
        let mut log = Log::default();
        let mut ch = Vec::new();
        log.tool(None, "x", "", &mut ch);
        log.user("next", &mut ch);
        assert_eq!(log.entries[0].tools[0].state, ToolState::Done);
        assert_eq!(log.entries[1].kind, Kind::User);
        assert!(log.turn_open);
    }

    #[test]
    fn a_call_to_approve_reads_alike_in_every_harness() {
        let of = |v: Value| OpenCall::of(&v).unwrap();
        for v in
            [json!({"command": "ls -la"}), json!({"cmd": ["bash", "-lc", "ls -la"]}), json!({"CommandLine": "ls -la"})]
        {
            assert_eq!(of(v).command.as_deref(), Some("ls -la"));
        }
        let (old, new) = ("a\nb\nc", "a\nB\nB2\nc");
        for v in [
            json!({"file_path": "/x", "old_string": old, "new_string": new}),
            json!({"path": "/x", "edits": [{"oldText": old, "newText": new}]}),
            json!({"Path": "/x", "Target": old, "Replacement": new}),
            json!({"Path": "/x", "Edits": [{"Target": old, "Replacement": new}]}),
            json!({"TargetFile": "/x", "TargetContent": old, "ReplacementContent": new}),
        ] {
            let call = of(v);
            assert_eq!((call.path.as_deref(), call.text()), (Some("/x"), Some(" a\n-b\n+B\n+B2\n c")));
        }
        for v in [json!({"path": "/x", "content": "t"}), json!({"Path": "/x", "Content": "t", "Overwrite": true})] {
            assert_eq!((of(v.clone()).path.as_deref(), of(v).text()), (Some("/x"), Some("t")));
        }
        assert_eq!(difference("a\na", "a"), " a\n-a");
        assert_eq!(OpenCall::of(&json!({"questions": []})), None);
    }

    #[test]
    fn the_rows_on_the_screen_name_their_call() {
        let (mut log, mut ch) = (Log::default(), Vec::new());
        let mut open = |id: &str, args: Value| {
            log.tool(Some(id), "Bash", "", &mut ch);
            log.args(&args);
        };
        open("a", json!({"command": "echo one\necho two   && curl -s https://example.com/a/long/path"}));
        open("b", json!({"command": "rm -rf build"}));
        open("c", json!({"command": "ls"}));
        open("d", json!({"file_path": "/w/src/data.rs", "old_string": "a", "new_string": "b"}));
        let w = &log.waiting;
        assert_eq!(w.request(&["echo two && curl -s https://example.com/a/lo", "ng/path"]), w.calls.first());
        assert_eq!(w.request(&["  rm -rf bui…"]), w.calls.get(1));
        assert_eq!(w.request(&["ls"]), w.calls.get(2));
        for rows in [
            &["src/data.rs"][..],
            &["/w/src/da", "ta.rs"],
            &["data.rs", "-a"],
            &["C:\\w\\src\\data.rs"][..0],
            &["/w/src/data.rs", "- a", "+ b"],
        ] {
            assert_eq!(w.request(rows), w.calls.get(3).filter(|_| !rows.is_empty()), "{rows:?}");
        }
        assert_eq!(w.request(&["rm -rf /"]), None);
        assert_eq!(w.request(&["curl -s https://example.com/a/long/path", "echo one"]), None, "in another order");
        assert_eq!(w.request(&["rm -rf"]), None, "too little");
        assert_eq!(w.request(&["a.rs"]), None, "another file");
        assert_eq!(w.request(&["/w/src/data.rs", "- c"]), None, "another edit");
    }

    /// Bug: the first of two calls that both have the rows was shown, and the other one ran.
    #[test]
    fn rows_that_can_be_from_two_calls_are_from_none() {
        let run = |s: &str| OpenCall { command: Some(s.into()), ..OpenCall::default() };
        let of = |calls: Vec<OpenCall>| Waiting { calls, ..Waiting::default() };
        let head = "python3 - <<'EOF'\nimport os";
        let two = of(vec![run(&format!("{head}\nprint(1)\nEOF")), run(&format!("{head}\nprint(2)\nEOF"))]);
        assert_eq!(two.request(&["python3 - <<'EOF'", "import os"]), None);
        assert_eq!(two.request(&["import os", "print(2)"]), two.calls.get(1));
        let same = of(vec![run("cargo test"), run("cargo test")]);
        assert!(same.request(&["cargo test"]).is_some(), "whichever it is");
        // One that only its script knows can begin like any other.
        let hidden = of(vec![run("cargo test --all"), OpenCall::default()]);
        assert_eq!(hidden.request(&["cargo test"]), None);
        assert_eq!(hidden.request(&["cargo test --all"]), hidden.calls.first());
        assert_eq!(of(vec![run("cargo test")]).request(&[]), None, "it can be a call that isn't here");
    }

    #[test]
    fn a_command_goes_on_where_whole_lines_are_missing() {
        let w = Waiting {
            calls: vec![OpenCall { command: Some("cat <<EOF\n\na\nEOF\nls".into()), ..OpenCall::default() }],
            ..Waiting::default()
        };
        for (rows, want) in [
            ("cat <<EOF", true),
            ("a\nEOF", true),
            ("ls", true),
            ("cat <<EOF\na\nEOF\nls", false),
            ("cat", false),
            ("l", false),
            ("", false),
        ] {
            assert_eq!(w.goes_on(rows), want, "{rows}");
        }
    }

    /// Bug: every call copied all the open ones: 8,000 of them took 13 seconds.
    #[test]
    fn many_calls_can_be_open_at_once() {
        let (mut log, mut ch) = (Log::default(), Vec::new());
        let start = std::time::Instant::now();
        for i in 0..8000 {
            log.tool(Some(&i.to_string()), "Bash", "", &mut ch);
            log.args(&json!({"command": format!("echo {i}")}));
        }
        assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
        log.settle(Some("7000"), false, "", &mut ch);
        log.ran(|c| c.command.as_deref() == Some("echo 7001"), None);
        log.settle(Some("7001"), false, "", &mut ch);
        let left: Vec<&str> = log.waiting.calls[6999..7001].iter().filter_map(|c| c.text()).collect();
        assert_eq!((left, log.waiting.calls.len()), (vec!["echo 6999", "echo 7002"], 7998));
    }

    #[test]
    fn json_is_no_result_to_read() {
        assert_eq!(
            [gist("[]"), gist("{ }"), gist(r#"{"exit_code":1}"#), gist("[ok] done")],
            ["", "", "1 line", "[ok] done"]
        );
    }

    #[test]
    fn append_merges_into_the_last_entry_of_its_kind() {
        let mut log = Log::default();
        let mut ch = Vec::new();
        log.append(Kind::Thinking, "a", &mut ch);
        log.append(Kind::Thinking, "b", &mut ch);
        log.append(Kind::Thinking, "b", &mut ch);
        log.append(Kind::Assistant, "c", &mut ch);
        assert_eq!(log.entries.len(), 2);
        assert_eq!(log.entries[0].text, "a\n\nb");
    }

    #[test]
    fn usage_leaves_out_what_it_doesnt_know() {
        assert_eq!(Usage { ctx: Some(5), ..Default::default() }.json(), json!({"ctx": 5}));
        assert_eq!(Usage { ctx: Some(1), win: Some(2) }.json(), json!({"ctx": 1, "win": 2}));
    }

    #[test]
    fn times_read_both_ways() {
        assert_eq!(utc_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(utc_ms("2026-12-08T15:07:19.275Z"), Some(1_796_742_439_275));
        assert_eq!(utc_ms("2026-12-08T15-07-19-275Z"), Some(1_796_742_439_275));
        assert_eq!(utc_ms("not a time"), None);
        assert_eq!(utc_ms("2000-02-29T00:00:00Z"), Some(951_782_400_000));
    }

    #[test]
    fn details_read_commands_and_paths() {
        assert_eq!(detail(&json!({"command": ["bash", "-lc", "ls -la"]}), &["command"], &[], ""), "ls -la");
        assert_eq!(detail(&json!({"file_path": "/Users/me/a.rs"}), &["file_path"], &[], "/Users/me"), "~/a.rs");
        assert_eq!(detail(&json!({"x": 1, "code": "a\nb"}), &["command"], &[], ""), "a");
        assert_eq!(short("/Users/meow/x", "/Users/me"), "/Users/meow/x");
    }

    /// Bug: a Windows path never showed under ~: home is "C:\\Users\\me", in any case and either slash.
    #[test]
    fn a_windows_path_in_home_is_shown_under_it() {
        let home = r"C:\Users\me";
        assert_eq!(short(r"C:\Users\me\proj\a.rs", home), r"~\proj\a.rs");
        assert_eq!(short("c:/users/ME/proj/a.rs", home), "~/proj/a.rs");
        assert_eq!(short(r"C:\Users\me", r"\\?\C:\Users\me\"), "~");
        assert_eq!(short(r"C:\Users\meow\x", home), r"C:\Users\meow\x");
        assert_eq!(short(r"D:\Users\me\x", home), r"D:\Users\me\x");
        assert_eq!(short("/home/Me/x", "/home/me"), "/home/Me/x", "elsewhere case counts");
        assert_eq!(short("/home/me/x", "/home/me/"), "~/x");
    }

    #[test]
    fn clip_counts_characters_not_bytes() {
        assert_eq!(clip("你好世界", 2), "你好…");
        assert_eq!(clip("abc", 3), "abc");
    }

    #[test]
    fn a_time_out_of_range_is_none_not_a_panic() {
        assert_eq!(utc_ms("1970-01-01T2562047788016:00:00Z"), None);
        assert_eq!(utc_ms("1970-01-01T24:00:00Z"), None);
        assert_eq!(utc_ms("1970-01-01T00:60:00Z"), None);
        assert_eq!(utc_ms("1970-01-01T00:00:61Z"), None);
        assert_eq!(utc_ms("1970-01-01T23:59:60Z"), Some(86_400_000), "a leap second");
    }

    #[test]
    fn a_block_that_only_ends_like_the_last_one_is_kept() {
        let mut log = Log::default();
        let mut ch = Vec::new();
        log.append(Kind::Assistant, "All done.", &mut ch);
        log.append(Kind::Assistant, "done.", &mut ch);
        assert_eq!(log.entries[0].text, "All done.\n\ndone.");
    }

    mod props {
        use super::*;
        use proptest::prelude::*;

        const WORDS: [&str; 12] =
            ["a", "b", "ab", "done.", "你好", "全形ＡＢＣ", "🙂", "e\u{301}", "\n", "\n\n", " ", "\t\u{7}"];

        fn text() -> impl Strategy<Value = String> {
            prop::collection::vec(prop::sample::select(&WORDS[..]), 0..6).prop_map(|w| w.concat())
        }

        fn days_in(y: i64, m: i64) -> i64 {
            match m {
                2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            }
        }

        /// Days since 1970-01-01, counted one year and one month at a time.
        fn days_counted(y: i64, m: i64, d: i64) -> i64 {
            let years: i64 = (1970..y).map(|y| if days_in(y, 2) == 29 { 366 } else { 365 }).sum();
            years + (1..m).map(|m| days_in(y, m)).sum::<i64>() + d - 1
        }

        #[derive(Clone, Debug)]
        enum Op {
            Push(u8, String),
            Append(u8, String),
            User(String),
            Tool(Option<u8>),
            Settle(Option<u8>, bool, String),
            SettleAll,
        }

        fn kind(k: u8) -> Kind {
            [Kind::User, Kind::Assistant, Kind::Thinking, Kind::Tools, Kind::Checkpoint, Kind::Error, Kind::Note]
                [k as usize % 7]
        }

        fn op() -> impl Strategy<Value = Op> {
            prop_oneof![
                (any::<u8>(), text()).prop_map(|(k, t)| Op::Push(k, t)),
                (any::<u8>(), text()).prop_map(|(k, t)| Op::Append(k, t)),
                text().prop_map(Op::User),
                prop::option::of(0u8..4).prop_map(Op::Tool),
                (prop::option::of(0u8..5), any::<bool>(), text()).prop_map(|(i, f, t)| Op::Settle(i, f, t)),
                Just(Op::SettleAll),
            ]
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(4096))]

            /// Every legal UTC time is the milliseconds counted from 1970, in each form it is written in.
            #[test]
            fn legal_times_count_from_1970(y in 1970i64..=9999, m in 1i64..=12, d0 in 0i64..31,
                                           h in 0i64..24, mi in 0i64..60, s in 0i64..60, ms in 0i64..1000) {
                let d = d0 % days_in(y, m) + 1;
                let want = ((days_counted(y, m, d) * 24 + h) * 60 + mi) * 60_000 + s * 1000 + ms;
                prop_assert_eq!(utc_ms(&format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{ms:03}Z")), Some(want as u64));
                prop_assert_eq!(utc_ms(&format!("{y:04}-{m:02}-{d:02}T{h:02}-{mi:02}-{s:02}-{ms:03}Z")), Some(want as u64));
            }

            /// Whatever the text, reading it as a time never panics.
            #[test]
            fn any_text_is_a_time_or_none(s in prop::collection::vec(prop::sample::select(&["0", "1", "9", "99999999999999", "-", ":", "T", "Z", ".", "+", "+08:00", "-05:30", " ", "年", "🙂"][..]), 0..24)) {
                let _ = utc_ms(&s.concat());
            }

            /// clip keeps whole characters: a prefix of at most n of them, and "…" when it cut.
            #[test]
            fn clip_cuts_between_characters(s in text(), n in 0usize..12) {
                let c = clip(&s, n);
                let kept = c.strip_suffix('…').filter(|_| s.chars().count() > n).unwrap_or(&c);
                prop_assert!(s.starts_with(kept));
                prop_assert_eq!(kept.chars().count(), s.chars().count().min(n));
            }

            /// Entries are only added at the end; an operation reports every entry it added or
            /// changed, and leaves the others as they were.
            #[test]
            fn entries_stay_in_place_and_changes_are_reported(ops in prop::collection::vec(op(), 0..40)) {
                let mut log = Log::default();
                for op in ops {
                    let before: Vec<Value> = log.entries.iter().enumerate().map(|(i, e)| e.json(i)).collect();
                    let mut ch = Vec::new();
                    match op {
                        Op::Push(k, t) => { log.push(kind(k), &t, &mut ch); }
                        Op::Append(k, t) => log.append(kind(k), &t, &mut ch),
                        Op::User(t) => log.user(&t, &mut ch),
                        Op::Tool(id) => log.tool(id.map(|i| i.to_string()).as_deref(), "n", "d", &mut ch),
                        Op::Settle(id, f, t) => log.settle(id.map(|i| i.to_string()).as_deref(), f, &t, &mut ch),
                        Op::SettleAll => log.settle_all(&mut ch),
                    }
                    let n = log.entries.len();
                    prop_assert!(n >= before.len());
                    prop_assert!(ch.iter().all(|&i| i < n), "a change names an entry that isn't there");
                    prop_assert!((before.len()..n).all(|i| ch.contains(&i)), "an added entry isn't reported");
                    for (i, old) in before.iter().enumerate() {
                        if !ch.contains(&i) {
                            prop_assert_eq!(&log.entries[i].json(i), old, "entry {} changed unreported", i);
                        }
                    }
                }
            }
        }
    }
}

/// Property tests: each guards a bug the transcript readers once had.
#[cfg(test)]
mod props {
    use super::*;
    use proptest::prelude::*;

    /// The civil time of a second since 1970, counted a day at a time: shares nothing with days_from_civil.
    fn civil(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
        let leap = |y: i64| (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let (mut days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
        let mut y = 1970;
        while days >= if leap(y) { 366 } else { 365 } {
            days -= if leap(y) { 366 } else { 365 };
            y += 1;
        }
        let months = [31, if leap(y) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let mut m = 0;
        while days >= months[m] {
            days -= months[m];
            m += 1;
        }
        (y, m as i64 + 1, days + 1, rest / 3600, rest / 60 % 60, rest % 60)
    }

    proptest! {
        /// Bug: pi names its files with "-" where ":" goes ("2026-12-08T15-07-19-275Z"). However
        /// a UTC instant is written, it reads as that instant.
        #[test]
        fn an_instant_reads_the_same_however_it_is_written(
            ms in 86_400_000i64..7_258_118_400_000,
            micros in 0..1000u32,
        ) {
            let (secs, frac) = (ms.div_euclid(1000), ms.rem_euclid(1000));
            let (y, mo, d, h, mi, s) = civil(secs);
            let date = format!("{y:04}-{mo:02}-{d:02}");
            let forms = [
                format!("{date}T{h:02}:{mi:02}:{s:02}.{frac:03}Z"),
                format!("{date}T{h:02}-{mi:02}-{s:02}-{frac:03}Z"),
                format!("{date}T{h:02}:{mi:02}:{s:02}.{frac:03}{micros:03}Z"),
            ];
            for f in &forms {
                prop_assert_eq!(utc_ms(f), Some(ms as u64), "{}", f);
            }
            prop_assert_eq!(utc_ms(&format!("{date}T{h:02}:{mi:02}:{s:02}Z")), Some(secs as u64 * 1000));
        }
    }
}
