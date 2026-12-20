//! The chat every agent's transcript is read into: entries, the open turn, and
//! how much of the context window is used.
//! Each agent module maps one transcript line into calls on [`Log`].

use crate::media::{Picture, parts, picture};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::sync::Arc;

pub const MAX_TEXT: usize = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    User,
    Assistant,
    Thinking,
    Tools,
    Checkpoint,
    Error,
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolState {
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub title: String,
    pub detail: String,
    pub state: ToolState,
    pub out: String,
    images: Vec<Arc<Picture>>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub kind: Kind,
    pub text: String,
    pub tools: Vec<Tool>,
    images: Vec<Arc<Picture>>,
}

impl Entry {
    pub fn json(&self, i: usize) -> Value {
        let mut v = json!({"i": i, "k": self.kind.word()});
        if !self.text.is_empty() {
            v["t"] = json!(self.text);
        }
        if !self.images.is_empty() {
            v["images"] = json!(self.images.iter().map(|p| &p.id).collect::<Vec<_>>());
        }
        if !self.tools.is_empty() {
            let tools: Vec<Value> = self
                .tools
                .iter()
                .map(|t| {
                    let s = match t.state {
                        ToolState::Running => "run",
                        ToolState::Done => "ok",
                        ToolState::Failed => "err",
                    };
                    let mut tool = json!({"name": t.name, "ti": t.title, "d": t.detail, "s": s, "o": t.out});
                    if !t.images.is_empty() {
                        tool["images"] = json!(t.images.iter().map(|p| &p.id).collect::<Vec<_>>());
                    }
                    tool
                })
                .collect();
            v["tools"] = Value::Array(tools);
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
    pending: VecDeque<Pending>,
}

impl Log {
    pub fn last_is(&self, kind: Kind) -> Option<usize> {
        self.entries.last().filter(|e| e.kind == kind).map(|_| self.entries.len() - 1)
    }

    pub fn push(&mut self, kind: Kind, text: &str, changed: &mut Vec<usize>) -> usize {
        self.entries.push(Entry { kind, text: clip(text, MAX_TEXT), tools: Vec::new(), images: Vec::new() });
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
    pub fn tool(&mut self, id: Option<&str>, name: &str, title: &str, detail: &str, changed: &mut Vec<usize>) {
        let entry = match self.last_is(Kind::Tools) {
            Some(i) => i,
            None => self.push(Kind::Tools, "", changed),
        };
        let e = &mut self.entries[entry];
        e.tools.push(Tool {
            name: name.to_string(),
            title: clip(title, 160),
            detail: detail.to_string(),
            state: ToolState::Running,
            out: String::new(),
            images: Vec::new(),
        });
        self.pending.push_back(Pending { entry, tool: e.tools.len() - 1, id: id.map(str::to_string) });
        changed.push(entry);
    }

    /// A tool's result: the call with this id, or without one the oldest still waiting.
    pub fn settle(&mut self, id: Option<&str>, failed: bool, out: &str, changed: &mut Vec<usize>) {
        self.result(id, failed, out, &Value::Null, changed);
    }

    pub fn result(&mut self, id: Option<&str>, failed: bool, out: &str, content: &Value, changed: &mut Vec<usize>) {
        let at = match id {
            Some(id) => self.pending.iter().position(|p| p.id.as_deref() == Some(id)),
            None => (!self.pending.is_empty()).then_some(0),
        };
        let Some(p) = at.and_then(|i| self.pending.remove(i)) else { return };
        let Some(entry) = self.entries.get_mut(p.entry) else { return };
        let count: usize = entry.tools.iter().map(|t| t.images.len()).sum();
        let Some(t) = entry.tools.get_mut(p.tool) else { return };
        t.state = if failed { ToolState::Failed } else { ToolState::Done };
        t.out = clip(out.trim(), MAX_TEXT);
        t.images.extend(parts(content).filter_map(picture).take(8usize.saturating_sub(count)));
        changed.push(p.entry);
    }

    /// Tool calls still waiting when a new turn starts were cut short.
    pub fn settle_all(&mut self, changed: &mut Vec<usize>) {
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
fn arg_text(v: &Value) -> Option<String> {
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
    let same = if windows {
        head.replace('\\', "/").eq_ignore_ascii_case(&home.replace('\\', "/"))
    } else {
        head == home
    };
    let next = rest.chars().next();
    (same && (next.is_none() || next == Some('/') || (windows && next == Some('\\')))).then_some(rest)
}

pub fn humanize(name: &str) -> String {
    let s = name.replace('_', " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn clip(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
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

/// Milliseconds since 1970 for a UTC "YYYY-MM-DDTHH:MM:SS[.fff]Z", any one-character
/// separators (pi names files "2026-12-08T15-07-19-275Z").
pub fn utc_ms(s: &str) -> Option<u64> {
    let groups: Vec<&str> = s.split(|c: char| !c.is_ascii_digit()).filter(|g| !g.is_empty()).collect();
    if groups.len() < 6 || groups[0].len() != 4 {
        return None;
    }
    let n: Vec<i64> = groups[..6].iter().map(|g| g.parse().ok()).collect::<Option<_>>()?;
    let frac_ms = groups.get(6).map_or(0, |g| {
        let g: String = g.chars().chain(std::iter::repeat('0')).take(3).collect();
        g.parse::<i64>().unwrap_or(0)
    });
    ms_since_1970(&n, frac_ms)
}

/// The milliseconds a time's fields (year, month, day, hour, minute, second) name.
pub(crate) fn ms_since_1970(n: &[i64], frac_ms: i64) -> Option<u64> {
    // Out of range is not a time, and would overflow the sum below.
    if !(1..=12).contains(&n[1]) || !(1..=31).contains(&n[2]) || n[3] > 23 || n[4] > 59 || n[5] > 60 {
        return None;
    }
    let days = days_from_civil(n[0], n[1], n[2]);
    let secs = days * 86_400 + n[3] * 3600 + n[4] * 60 + n[5];
    u64::try_from(secs * 1000 + frac_ms).ok()
}

// Howard Hinnant's days_from_civil.
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_settle_by_id_or_in_order() {
        let mut log = Log::default();
        let mut ch = Vec::new();
        log.tool(Some("a"), "Read", "Read file", "x", &mut ch);
        log.tool(Some("b"), "Bash", "Run", "ls", &mut ch);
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
        log.tool(None, "x", "X", "", &mut ch);
        log.user("next", &mut ch);
        assert_eq!(log.entries[0].tools[0].state, ToolState::Done);
        assert_eq!(log.entries[1].kind, Kind::User);
        assert!(log.turn_open);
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
            [Kind::User, Kind::Assistant, Kind::Thinking, Kind::Tools, Kind::Checkpoint, Kind::Error][k as usize % 6]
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
                        Op::Tool(id) => log.tool(id.map(|i| i.to_string()).as_deref(), "n", "T", "d", &mut ch),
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
