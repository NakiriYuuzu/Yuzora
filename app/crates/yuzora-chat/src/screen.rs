//! What an agent's screen shows that its transcript doesn't: whether it is at work (the
//! line it animates while it works), a menu waiting for an answer, a panel it opened
//! (/usage, /status) and how full its footer says the context is. Read from the rows
//! herdr-core returns, for agy, Claude Code, Codex and pi alike.

use crate::parse::strip_number;
use serde_json::{Value, json};

mod agy;
mod claude;
mod codex;
#[cfg(test)]
pub(crate) mod corpus_tests;
pub(crate) mod dialog;
#[cfg(test)]
mod fuzz_tests;
mod pi;
#[cfg(test)]
mod picker_tests;

use crate::agent::Agent;
use crate::chat::Waiting;
use dialog::{Dialog, Form, outdent};
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

const SPINNER: &str = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏⣾⣽⣻⢿⡿⣟⣯⣷";
/// Claude Code's spinner glyphs; it keeps one on its last line after a turn too ("✻ Brewed for 4s").
const STARS: &str = "✻✳✢✶✽·*";
const MAX_PANEL: usize = 60;

fn is_rule(l: &str) -> bool {
    l.trim_start().chars().take_while(|&c| c == '─' || c == '━' || c == '▔').count() >= 10
}

/// Whether a line starts with one of glyphs and a space.
fn led_by(l: &str, glyphs: &str) -> bool {
    let mut c = l.chars();
    c.next().is_some_and(|f| glyphs.contains(f)) && c.as_str().starts_with(char::is_whitespace)
}

fn screen_lines(screen: &str) -> Vec<&str> {
    screen.lines().filter(|l| !l.starts_with("[hc]")).collect()
}

/// What starts an input line, or a menu's selected option.
const MARKS: [char; 4] = ['>', '❯', '›', '»'];

/// A row of dots an agent animates over its screen, or over a part of it (Codex as it starts with a
/// new model), as the empty cells it covers.
fn undotted(screen: &str) -> Cow<'_, str> {
    let dot = |c| ('\u{2800}'..='\u{28ff}').contains(&c);
    if screen.contains(dot) { screen.replace(dot, " ").into() } else { screen.into() }
}

/// Where the input box starts, near the bottom: a rule over a "> " / "❯ " line (agy,
/// Claude Code), a "›" line that isn't a numbered choice (Codex), or the upper of the
/// last two rules (pi). The screen's end when none is there, as while a menu replaces it.
fn input_box(lines: &[&str]) -> usize {
    let n = lines.len();
    let near = |k: usize| n.saturating_sub(k)..n;
    if let Some(i) = near(14).rev().find(|&i| {
        let marked = |i: usize| lines[i].trim_start().starts_with(MARKS);
        scrolled(lines[i]).is_some() || i + 1 < n && is_rule(lines[i]) && marked(i + 1)
    }) {
        return i;
    }
    if let Some((i, _)) = codex_box(lines) {
        return i;
    }
    if let Some(i) = near(8).rev().find(|&i| {
        // "»" at its ultra effort.
        let Some(rest) = lines[i].trim_start().strip_prefix(['›', '»']) else { return false };
        strip_number(rest) == rest.trim_start()
    }) {
        return i;
    }
    let rules: Vec<usize> = near(14).filter(|&i| is_rule(lines[i])).collect();
    if rules.len() >= 2 { rules[rules.len() - 2] } else { n }
}

/// Codex's input box: from its mark to the rows under it. Which rows those are is the person's choice
/// (their status line, or none) and the pane's width, so only the shape tells: the mark in the first
/// column, the box's other rows indented under it, an empty row, then rows that aren't a dialog's keys.
fn codex_box(lines: &[&str]) -> Option<(usize, usize)> {
    let end = lines.iter().rposition(|l| !l.trim().is_empty())? + 1;
    let top = lines[..end].iter().rposition(|l| l.starts_with(['›', '»']))?;
    if beside(lines).is_some() {
        return None;
    }
    let foot = last_block(&lines[..end]);
    // In a pane too low for the empty row its status line is what tells; a long draft takes that too.
    let foot = if top < foot {
        foot
    } else if let Some(i) = lines[top..end].iter().position(|l| l.contains(" window · ")) {
        top + i
    } else {
        let (_, text) = lines[top].split_at(lines[top].chars().next()?.len_utf8());
        Some(end).filter(|_| strip_number(text) == text.trim_start())?
    };
    // The row over a question is the message that led to it. "Question 1/3" is its heading; a message
    // that answers "Question 1: yes" isn't one.
    let asks = |l: &&str| {
        let count = l.trim_start().strip_prefix("Question ").and_then(|l| l.split_whitespace().next()?.split_once('/'));
        count.is_some_and(|(at, all)| [at, all].iter().all(|n| n.parse::<usize>().is_ok()))
    };
    if lines[top..end].iter().any(asks) && lines[top..end].iter().any(|l| dialog::numbered(l, 2).is_some()) {
        return None;
    }
    let own = lines[top + 1..end].iter().all(|l| l.trim().is_empty() || l.starts_with("  "));
    // Cut short, a panel's keys end in its way out: "↑/↓/j/k  c all  esc".
    let keys = codex::hints(&lines[..end]).is_some() || lines[end - 1].trim_end().ends_with(" esc");
    // The arrow at the end of its first row says that a draft has more over it; a dialog has none there.
    // In a pane that low it has no status line.
    if keys && lines[top].ends_with("  ↑") {
        return own.then_some((top, end));
    }
    (own && !keys).then_some((top, foot))
}

/// The column of the line Codex draws between its conversation and a view beside it (/diff), which has
/// the keys then. The line crosses the input box and what is under it.
fn beside(lines: &[&str]) -> Option<usize> {
    let top = lines.iter().rposition(|l| l.starts_with(['›', '»']))?;
    let cols = |l: &str| l.match_indices('│').map(|(i, _)| dialog::width(&l[..i])).collect::<Vec<_>>();
    let rows: Vec<Vec<usize>> = lines[top..].iter().map(|l| cols(l)).collect();
    let across = |col: &&usize| **col > 2 && rows.iter().all(|r| r.contains(col));
    rows.first()?.iter().find(across).copied().filter(|_| rows.len() > 2)
}

/// The rows of the agent's input box, when it is on the screen and nothing is in its place.
pub(crate) fn composer(agent: Agent, lines: &[&str]) -> Option<(usize, usize)> {
    match agent {
        Agent::Codex => return codex_box(lines),
        Agent::Pi => return pi::composer(lines),
        Agent::Claude | Agent::Agy => {}
    }
    let rules: Vec<usize> = (0..lines.len()).filter(|&i| full_rule(lines[i])).collect();
    // What scrolled out of a long draft has the mark with it.
    let marked = |i: usize| lines[i + 1].starts_with(['>', '❯', '!', '#', '&']) || scrolled(lines[i]) == Some('↑');
    // Under a message's own rule, shorter than the pane, "> " quotes something.
    let whole = |w: &[usize]| {
        agent != Agent::Agy || lines[w[0]].chars().count() >= lines[w[1]].chars().filter(|&c| c == '─').count()
    };
    let box_ = |w: &[usize]| w[0] + 1 < w[1] && marked(w[0]) && whole(w);
    let [.., last] = rules[..] else { return None };
    let bottom = lines.iter().rposition(|l| !l.is_empty());
    // In a pane too low for the box its lower rule is off the screen.
    let under = lines.get(last + 1).is_some_and(|l| l.starts_with(['❯', '!']));
    if scrolled(lines[last]) == Some('↑') || agent == Agent::Claude && under {
        return Some((last + 1, lines.len()));
    }
    let mut pairs = rules.windows(2).rev();
    let pair = pairs.next().filter(|w| box_(w));
    // A named session of Claude Code has one more rule under everything.
    let pair = pair.or_else(|| pairs.next().filter(|w| Some(last) == bottom && box_(w)));
    match pair {
        Some(pair) => Some((pair[0] + 1, pair[1])),
        // Over agy's status line there is always the box's lower rule: the upper one is off the screen.
        None => (agent == Agent::Agy && Some(last + 1) == bottom).then_some((0, last)),
    }
}

/// What the agent's input box holds, the rows of it that show; None where no box does. A hint the CLI
/// writes in an empty one is part of it, except those that are always the same.
pub(crate) fn typed(agent: Agent, screen: &str) -> Option<String> {
    let screen = undotted(screen);
    let lines: Vec<&str> = screen_lines(&screen).into_iter().map(str::trim_end).collect();
    let (top, end) = composer(agent, &lines)?;
    let rows = lines[top..end].iter().enumerate().map(|(i, l)| match (i, agent) {
        (0, Agent::Codex) => l.trim_start_matches(MARKS).trim_end_matches('↑').trim(),
        (0, Agent::Claude | Agent::Agy) => l.trim_start_matches(MARKS).trim(),
        _ => l.trim(),
    });
    let text = rows.collect::<Vec<_>>().join("\n").trim().to_owned();
    let hint = match agent {
        Agent::Codex => text == "Ask Codex to do anything",
        Agent::Agy => text.ends_with("(shift+tab to cycle)"),
        _ => false,
    };
    if hint {
        return Some(String::new());
    }
    // agy says it in the box, in the place of what was typed.
    let unknown = text.strip_prefix("Unknown command: ").filter(|_| agent == Agent::Agy);
    Some(unknown.map_or_else(|| text.clone(), str::to_owned))
}

/// A path pasted separately becomes an attachment in the CLI's own editor.
/// Only count markers in that editor (agy puts the count directly above it).
pub fn images(screen: &str) -> usize {
    let lines = screen_lines(screen);
    let top = input_box(&lines);
    if let Some(row) = top.checked_sub(1).and_then(|i| lines.get(i))
        && let Some((_, text)) = row.split_once("📎 ")
        && let Some((count, _)) = text.split_once(" media attached")
    {
        return count.trim().parse::<usize>().unwrap_or(0).min(100);
    }
    lines[top..].iter().map(|l| l.to_ascii_lowercase().matches("[image #").count()).sum()
}

/// Whether a line is the one an agent animates while it works.
fn animates(l: &str) -> bool {
    // pi draws it inside a rule: "── ⠋ Working ───".
    let t = l.trim().trim_matches(|c| c == '─' || c == '━').trim();
    // "✻ Brewing… (3s)" works; "✻ Brewed for 4s · done 11:09 PM" is a turn that ended. Codex:
    // "• Working (3s • esc to interrupt)", in the first column; a reply can quote it further in.
    let own = |s: &str| s.contains("esc to interrupt)") && s.starts_with(|c: char| c.is_ascii_digit() || c == 'e');
    if led_by(t, SPINNER)
        || (led_by(l, STARS) && t.contains('…'))
        || (led_by(l, "•◦") && t.split_once('(').is_some_and(|(_, s)| own(s)))
    {
        return true;
    }
    // Claude Code's tool line: "  Running curl to fetch the page · 9s".
    let Some((head, tail)) = t.rsplit_once(" · ") else { return false };
    let secs = tail.strip_suffix('s').unwrap_or("");
    let timed = !secs.is_empty() && secs.split(['m', 'h', ' ']).all(|p| p.chars().all(|c| c.is_ascii_digit()));
    timed && l.starts_with("  ") && !head.is_empty()
}

/// Whether the agent is at work. Only the lines just over the input box count;
/// a spinner higher up is history.
pub fn working(screen: &str) -> bool {
    let lines = screen_lines(screen);
    let end = input_box(&lines);
    lines[..end].iter().rev().filter(|l| !l.trim().is_empty() && !is_rule(l)).take(4).any(|l| animates(l))
}

/// What waits on the screen, over or in place of the input box.
#[derive(Debug)]
pub(crate) enum Shown {
    Nothing,
    Asked(Box<Dialog>),
    Panel(Value),
}

impl Shown {
    /// As the state the chat shows: (a dialog, a panel), at most one.
    pub fn json(self) -> (Value, Value) {
        match self {
            Shown::Nothing => (Value::Null, Value::Null),
            Shown::Asked(d) => (d.json(), Value::Null),
            Shown::Panel(p) => (Value::Null, p),
        }
    }

    fn asked(d: Dialog) -> Shown {
        Shown::Asked(Box::new(d))
    }

    /// A screen the CLI put over its input box and no grammar reads: its rows and its key hint. Its id
    /// is its title, which stays while the cursor, a counter or a search moves; without a title, none.
    fn panel(rows: &[&str], hint: &str) -> Shown {
        let title =
            rows.iter().find(|l| !l.trim().is_empty()).and_then(|l| dialog::cells(l.trim()).0.split(" (").next());
        let title = title.filter(|t| {
            t.starts_with(char::is_alphabetic) && dialog::cue(t).is_none() && dialog::searched(t).is_none()
        });
        let id = title.map(|t| {
            let mut h = DefaultHasher::new();
            t.chars().filter(|c| !c.is_ascii_digit()).collect::<String>().hash(&mut h);
            format!("{:016x}", h.finish())
        });
        let rows = outdent(&rows[rows.len().saturating_sub(MAX_PANEL)..]);
        if rows.is_empty() {
            return Shown::Nothing;
        }
        let mut panel = json!({"lines": rows, "hint": hint});
        if let Some(id) = id {
            panel["id"] = json!(id);
        }
        Shown::Panel(panel)
    }

    /// A screen no reader knows: its rows, with keys and a line to type in.
    pub(crate) fn raw(rows: &[&str]) -> Shown {
        let filled = rows.iter().filter(|l| !l.trim().is_empty()).count();
        let mut shown = Shown::panel(rows, "");
        if let Shown::Panel(p) = &mut shown {
            p["raw"] = json!(true);
            if p["lines"].as_array().map_or(0, |l| l.iter().filter(|l| **l != "").count()) < filled {
                p["cut"] = json!(true);
            }
        }
        shown
    }

    fn set(mut self, key: &str, value: Value) -> Shown {
        if let Shown::Panel(p) = &mut self {
            p[key] = value;
        }
        self
    }

    /// A panel with a line to type in, and what is in it.
    fn typing(self, text: &str) -> Shown {
        self.set("typing", json!({"text": text}))
    }

    /// It is, or may be, a request or a question: an empty Enter must not answer it.
    pub(crate) fn asks(self) -> Shown {
        self.set("asks", json!(true))
    }

    /// The row of its `lines` the CLI has marked; None when that one is out of view.
    pub(crate) fn sel(self, at: Option<usize>) -> Shown {
        self.set("sel", json!(at))
    }

    /// The same, found by how the CLI marks it: the last such row.
    pub(crate) fn cursor(self, marked: impl Fn(&str) -> bool) -> Shown {
        let Shown::Panel(p) = &self else { return self };
        let at = p["lines"].as_array().and_then(|l| l.iter().rposition(|l| l.as_str().is_some_and(&marked)));
        self.sel(at)
    }
}

/// What an agent's screen asks for, as the state the chat shows.
#[cfg(test)]
pub fn live(agent: Option<Agent>, screen: &str, waiting: &Waiting, blocked: bool) -> (Value, Value) {
    read(agent, screen, waiting, blocked).json()
}

/// The dialog an agent's screen shows. `waiting` is what its transcript has open: the question's
/// text comes from it, the screen gives the cursor, the ticks and the page. `blocked` is herdr-core's word
/// that the agent waits. Nothing means that its input box is there and free: any other screen that no
/// reader knows shows as it is.
pub(crate) fn read(agent: Option<Agent>, screen: &str, waiting: &Waiting, blocked: bool) -> Shown {
    let Some(agent) = agent else { return Shown::Nothing };
    let screen = &*match agent {
        Agent::Codex => undotted(screen),
        _ => screen.into(),
    };
    let lines: Vec<&str> = screen_lines(screen).into_iter().map(str::trim_end).collect();
    let lines = &lines[..lines.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1)];
    if lines.is_empty() {
        return Shown::Nothing;
    }
    let shown = match agent {
        Agent::Claude => claude::read(lines, waiting),
        Agent::Codex => codex::read(lines, waiting),
        Agent::Pi => pi::read(lines, waiting),
        Agent::Agy => match context(agent, screen) {
            Some((remaining, _)) => Shown::Panel(json!({"remaining": remaining})),
            None => agy::read(lines, waiting),
        },
    };
    let shown = match shown {
        // A list with nothing over it may be a draft of one, in a pane too low for Codex's status line.
        Shown::Asked(d) if agent == Agent::Codex && d.kind == "menu" && d.q.is_empty() && d.header.is_empty() => {
            Shown::Nothing
        }
        shown => shown,
    };
    let open = !waiting.asks.is_empty() || !waiting.calls.is_empty();
    if !open && signs_in(agent, &shown, lines) {
        // A list of ways to sign in can be left; a CLI that can't start without one can't.
        let closes = agent == Agent::Pi || lines.iter().rev().take(8).any(|l| l.to_lowercase().contains("esc"));
        return Shown::Panel(if closes { json!({"auth": true, "closes": true}) } else { json!({"auth": true}) });
    }
    // A free input box is where the answer goes: agy is "blocked" on every plan it finished.
    let free = || {
        let held = agent == Agent::Agy && lines.last().is_some_and(|l| l.contains("needs you"));
        composer(agent, lines).is_some() && !held
    };
    let shown = match (shown, waiting.asks.iter().rfind(|a| a.via_message)) {
        (Shown::Nothing, _) if !free() => match beside(lines).filter(|_| agent == Agent::Codex) {
            Some(col) => {
                let view: Vec<String> = lines.iter().map(|l| dialog::cut(l, col + 1, usize::MAX)).collect();
                Shown::raw(&view.iter().map(String::as_str).collect::<Vec<_>>())
            }
            None => Shown::raw(lines),
        },
        (Shown::Nothing, Some(ask)) => Shown::asked(Dialog::unseen(ask, Form::Message, None)),
        (shown, _) => shown,
    };
    match shown {
        Shown::Panel(p) if (open || blocked) && p["raw"] == true => Shown::Panel(p).asks(),
        shown => shown,
    }
}

/// Whether what shows is the CLI's own sign-in, by its title: a question or a list may have an answer
/// or a row that names one.
fn signs_in(agent: Agent, shown: &Shown, lines: &[&str]) -> bool {
    const TITLES: [&str; 4] = [
        "Select login method",
        "Choose a login method",
        "Select authentication method",
        "Choose how you want to use Codex",
    ];
    let title = |l: &str| TITLES.contains(&l.trim().trim_end_matches([':', '.']));
    // Codex asks before there is a conversation, on a page of its own.
    let page = || !lines.iter().any(|l| l.starts_with(['•', '›', '»'])) && lines.iter().any(|l| title(l));
    match shown {
        _ if agent == Agent::Codex => page(),
        Shown::Nothing => lines.last().is_some_and(|l| l.trim() == "Not logged in · run /login"),
        Shown::Asked(d) => title(&d.q),
        Shown::Panel(p) => p["lines"][0].as_str().is_some_and(|l| l == "Login" || title(l)),
    }
}

/// Whether a row is a rule the CLI drew from the first column, not one inside a panel or a reply.
fn full_rule(l: &str) -> bool {
    l.starts_with(['─', '▔']) && is_rule(l) || scrolled(l).is_some()
}

/// "─── ↑ 3 more ───": the rule of an input box that holds more than it shows, and which way.
fn scrolled(l: &str) -> Option<char> {
    let inner = l.strip_prefix("───")?.strip_suffix('─')?.trim_matches('─').trim();
    scroll_marker(inner).filter(|_| inner.ends_with(" more"))
}

/// The rows of `rows` at its end that are not empty.
fn last_block(rows: &[&str]) -> usize {
    rows.iter().rposition(|l| l.trim().is_empty()).map_or(0, |i| i + 1)
}

/// "(3/14)" under a list: the cursor's place and how many there are.
fn counter(line: &str) -> Option<(usize, usize)> {
    let (pos, total) = line.trim().strip_prefix('(')?.strip_suffix(')')?.split_once('/')?;
    let (pos, total) = (pos.parse().ok()?, total.parse().ok()?);
    // "(0/0)" is a list with nothing in it.
    ((pos > 0 || total == 0) && pos <= total).then_some((pos, total))
}

/// "↑ 3 more", or the arrow alone: rows a list has out of view.
fn scroll_marker(line: &str) -> Option<char> {
    let line = line.trim();
    let arrow = line.chars().next()?;
    (matches!(arrow, '↑' | '↓') && (line.len() == arrow.len_utf8() || line.ends_with(" more"))).then_some(arrow)
}

/// A scale with a marker over the active one of its labels: the labels, and which.
fn track(lines: &[&str]) -> Option<(Vec<String>, usize)> {
    let (bar, labels) = lines.windows(2).find_map(|w| {
        let col = w[0].chars().position(|c| matches!(c, '◉' | '▲'))?;
        Some((col, w[1]))
    })?;
    let mut options: Vec<(usize, String)> = Vec::new();
    let mut word = false;
    for (col, c) in labels.chars().enumerate() {
        match (c.is_whitespace(), word) {
            (false, true) => options.last_mut()?.1.push(c),
            (false, false) => options.push((col, c.to_string())),
            _ => {}
        }
        word = !c.is_whitespace();
    }
    // On a wide screen the hint of a second control shares the row: "tab to toggle".
    let end = options.iter().position(|(_, s)| s.eq_ignore_ascii_case("tab")).unwrap_or(options.len());
    options.truncate(end);
    let sel = (0..options.len()).min_by_key(|&i| bar.abs_diff(options[i].0 + options[i].1.chars().count() / 2))?;
    Some((options.into_iter().map(|(_, s)| s).collect(), sel))
}

// Claude reserves an auto-compact buffer, so prefer the reported free space
// over subtracting tokens from a presumed model limit. agy uses a scrollable
// panel. Never read an unrelated percentage in a reply or the plan quota.
fn context(agent: Agent, screen: &str) -> Option<(f64, f64)> {
    let block = match agent {
        Agent::Agy => {
            let (_, rest) = screen.rsplit_once("└ Context Usage")?;
            // With the input box under it, it is quoted.
            let quoted = rest.lines().any(|l| full_rule(l.trim_end()));
            Some(rest).filter(|r| r.to_lowercase().contains("esc close") && !quoted)?
        }
        Agent::Claude => {
            let block = screen.rsplit_once("❯ /context")?.1.split("──────────").next()?;
            Some(block).filter(|b| b.contains("Context usage") && !b.contains("\n❯ "))?
        }
        Agent::Codex | Agent::Pi => return None,
    };
    let limit = block.split_whitespace().find_map(|token| {
        let (used, win) = token.split_once('/')?;
        if used != "0" {
            number(used)?;
        }
        number(win)
    })?;
    let free = block.lines().find_map(|l| l.split_once("Free space:").map(|(_, rest)| rest))?;
    let pct = free.rsplit_once('(')?.1.split_once('%')?.0.trim().parse::<f64>().ok()?;
    (0.0..=100.0).contains(&pct).then_some((pct, limit))
}

fn number(s: &str) -> Option<f64> {
    let (num, mul) = match s.chars().last()? {
        'k' | 'K' => (&s[..s.len() - 1], 1e3),
        'm' | 'M' => (&s[..s.len() - 1], 1e6),
        _ => (s, 1.0),
    };
    num.parse::<f64>().ok().map(|v| v * mul).filter(|v| v.is_finite() && *v > 0.0)
}

/// pi's "6.7%/400k", or "?/400k" right after a compaction: the share in use, if it is known, and the window.
fn share(tok: &str) -> Option<(Option<f64>, f64)> {
    let (used, win) = tok.split_once('/')?;
    let used = match used {
        "?" => None,
        _ => Some(used.strip_suffix('%')?.parse::<f64>().ok().filter(|p| p.is_finite() && *p >= 0.0)?),
    };
    Some((used, number(win)?))
}

/// The context window as the agent's own footer shows it: {ctxPct, win}.
/// pi: "6.7%/400k (auto)". Codex: "451K window · Context 100% left · weekly 0% left".
pub fn usage(screen: &str) -> Value {
    let screen = undotted(screen);
    let lines = screen_lines(&screen);
    let mut out = serde_json::Map::new();
    // Footers only: the input box and the rows under it, so a percentage in a reply never reads as one.
    let footer = &lines[input_box(&lines)..];
    let l = footer[footer.len().saturating_sub(7)..].iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
    for (used, win) in l.split_whitespace().filter_map(share) {
        if let Some(used) = used {
            out.insert("ctxPct".into(), json!(used));
        }
        out.insert("win".into(), json!(win));
    }
    if (l.contains(" window · ") && l.contains("% left")) || codex_box(&lines).is_some() {
        for part in l.split('·').map(str::trim) {
            if let Some(w) = part.strip_suffix(" window").and_then(|w| w.split_whitespace().last()).and_then(number) {
                out.insert("win".into(), json!(w));
            } else if let Some(left) = part
                .strip_prefix("Context ")
                .and_then(|p| p.strip_suffix("% left"))
                .or(part.strip_suffix("% context left"))
                && let Ok(pct) = left.trim().parse::<f64>()
                && (0.0..=100.0).contains(&pct)
            {
                out.insert("ctxPct".into(), json!(100.0 - pct));
            }
        }
    }
    if out.is_empty() { Value::Null } else { Value::Object(out) }
}

fn percentage(s: &str) -> Option<f64> {
    let pct = s.strip_suffix('%')?.parse::<f64>().ok()?;
    (0.0..=100.0).contains(&pct).then_some(pct)
}

/// agy draws *used* context inside the lower prompt divider. Claude status
/// lines may instead show remaining context beside separate 5h and 7d quotas.
/// Ignore the answer, the prompt itself and unlabelled percentages.
fn status_context(lines: &[&str]) -> Option<(f64, Option<f64>)> {
    let divider = lines.iter().rposition(|line| is_rule(line))?;
    if divider == 0 || !is_rule(lines.first()?) {
        return None;
    }
    if let Some((_, tail)) = lines[divider].rsplit_once(" ctx ")
        && let Some(used) = tail.split_whitespace().next().and_then(percentage)
    {
        return Some((100.0 - used, None));
    }
    for part in lines[divider + 1..].iter().flat_map(|line| line.split('·')).map(str::trim) {
        if let Some(rest) = part.strip_prefix("◕ ")
            && let Some(token) = rest.split_whitespace().next_back()
        {
            let (pct, limit) = token.split_once('|').unwrap_or((token, ""));
            if let Some(left) = percentage(pct) {
                return Some((left, number(limit)));
            }
        }
        let lower = part.to_ascii_lowercase();
        let mut words = lower.split_whitespace();
        let label = |s: &str| matches!(s.trim_end_matches(':'), "context" | "ctx");
        if let (Some(a), Some(b), Some(direction)) = (words.next(), words.next(), words.next()) {
            let pct = if label(a) {
                percentage(b)
            } else if label(b) {
                percentage(a)
            } else {
                None
            };
            if let Some(pct) = pct {
                match direction {
                    "left" | "remaining" => return Some((pct, None)),
                    "used" => return Some((100.0 - pct, None)),
                    _ => {}
                }
            }
        }
    }
    None
}

/// The effort levels the CLIs know.
pub(crate) const LEVELS: [&str; 10] =
    ["off", "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra", "persistent"];

/// A model change can update the footer before it reaches the transcript.
/// Read only labelled footer fields, each where its CLI has them. In particular the account quota and
/// context window on the same line are different numbers.
pub fn footer(agent: Option<Agent>, screen: &str) -> Value {
    let Some(agent) = agent else { return Value::Null };
    let screen = &*undotted(screen);
    let lines = screen_lines(screen);
    let mut info = usage(screen);
    if let Some((remaining, win)) = context(agent, screen) {
        info["remaining"] = json!(remaining);
        info["win"] = json!(win);
    } else if let Some((left, win)) = status_context(&lines[input_box(&lines)..]) {
        info["statusLeft"] = json!(left);
        if let Some(win) = win {
            info["win"] = json!(win);
        }
    }
    let (model, effort) = match agent {
        Agent::Agy => agy_status(&lines),
        Agent::Claude => claude_status(&lines),
        Agent::Codex => codex_status(&lines),
        Agent::Pi => pi_status(&lines[input_box(&lines)..]),
    };
    if let Some(model) = model.filter(|m| !m.is_empty() && m.len() <= 80) {
        info["model"] = json!(model);
    }
    if let Some(effort) = effort {
        info["effort"] = json!(effort);
    }
    info
}

type Status = (Option<String>, Option<&'static str>);

/// A level, or as much of it as the pane's edge leaves.
fn level(word: &str) -> Option<&'static str> {
    LEVELS.into_iter().find(|&l| l == word || word.len() >= 4 && l.starts_with(word))
}

/// agy's last row: "? for shortcuts      plan · Orchestrator · Gemini Neon · high · ⚑ 1 needs you". The
/// mode, the level and what waits are there or not; one of the first two tells it from another row.
fn agy_status(lines: &[&str]) -> Status {
    const MODES: [&str; 5] = ["plan", "auto", "accept edits", "accept-edits", "normal"];
    let own = lines.iter().rev().find(|l| !l.trim().is_empty()).and_then(|l| l.trim().rsplit("  ").next());
    let mut parts: Vec<&str> = own.unwrap_or("").split(" · ").map(str::trim).collect();
    parts.retain(|p| !p.starts_with('⚑'));
    let effort = parts.last().and_then(|l| level(l)).filter(|_| parts.len() > 1);
    parts.truncate(parts.len() - usize::from(effort.is_some()));
    let mode = parts.first().is_some_and(|p| MODES.contains(p));
    let name = parts[usize::from(mode)..].join(" · ");
    let keys = ["enter ", "esc ", "tab "].iter().any(|k| name.contains(k));
    if !keys && (mode || effort.is_some()) { (Some(name), effort) } else { (None, None) }
}

/// Claude Code's "◐ medium · /effort", beside its input box, and a status line of the person's own that
/// names the model: "✦ Haiku 5.5 · …". A panel in the place of the box has rows that look like either.
fn claude_status(lines: &[&str]) -> Status {
    let trimmed: Vec<&str> = lines.iter().map(|l| l.trim_end()).collect();
    let Some((top, end)) = composer(Agent::Claude, &trimmed) else { return (None, None) };
    let model = lines[end..].iter().find_map(|l| l.trim().strip_prefix("✦ ")?.split('·').next());
    let near = lines[top.saturating_sub(5)..top].iter().chain(&lines[end..]);
    let word = near.filter_map(|l| l.split_once(" · /effort")?.0.split_whitespace().next_back()).next();
    (model.map(|m| m.trim().to_owned()), word.and_then(level))
}

/// Codex's status line has what the person put there, in their order, wrapped anywhere: "GPT-6.1 Terra
/// low fast", where a name may have a space in it.
fn codex_status(lines: &[&str]) -> Status {
    let Some((_, foot)) = codex_box(lines) else { return (None, None) };
    let rows = lines[foot..].iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
    let named = rows.split(" · ").find_map(|part| {
        let (name, word) = part.trim().trim_end_matches(" fast").rsplit_once(' ')?;
        let level = LEVELS.into_iter().find(|&l| l == word)?;
        let own = name.starts_with(char::is_alphanumeric) && name.contains(|c: char| c.is_ascii_digit());
        own.then(|| (name.to_owned(), level))
    });
    named.map_or((None, None), |(name, level)| (Some(name), Some(level)))
}

/// pi's row with the share of the context in use: "0.4%/428k (auto)    model • medium". A model that
/// doesn't think has no level.
fn pi_status(foot: &[&str]) -> Status {
    let shared = |l: &&&str| l.split_whitespace().any(|t| share(t).is_some());
    let Some(line) = foot.iter().rev().take(6).find(shared).map(|l| l.trim()) else { return (None, None) };
    let own = line.rsplit("  ").next().filter(|c| c.len() < line.len()).unwrap_or_default();
    let (name, word) = line.rsplit_once(" • ").unwrap_or((own, ""));
    let word = word.trim();
    let name = name.split_whitespace().next_back().map(str::to_owned);
    (name, level(word.strip_prefix("thinking ").unwrap_or(word)))
}

/// The model and effort Claude Code starts with, beside its picture: "Haiku 5.5 with low effort · Claude Max".
pub fn opening(screen: &str) -> Option<(String, Option<String>)> {
    let row = screen.lines().find_map(|l| {
        let text = l.trim_start_matches(|c| " ▝▜█▀▐▛▘".contains(c));
        (l.trim_start().starts_with(['▝', '▐']) && !text.is_empty() && !text.starts_with("Claude Code")).then_some(text)
    })?;
    // Snow falls on the rows behind it in the holidays.
    let said = row.split("  ").next()?.split(" · ").next()?;
    let (name, effort) = match said.strip_suffix(" effort").and_then(|s| s.rsplit_once(" with ")) {
        Some((name, level)) => (name, Some(level.to_owned())),
        None => (said, None),
    };
    (name.contains(|c: char| c.is_ascii_digit()) && !name.contains('/')).then(|| (name.to_owned(), effort))
}

/// The menu can cover the footer. Carry a queried limit and remaining
/// share back to the same model until a turn or a model switch changes it.
pub fn keep_context(mut next: Value, last: &Value) -> Value {
    if next.is_null() {
        return last.clone();
    }
    if (!next["remaining"].is_null() || !next["statusLeft"].is_null()) && next["model"].is_null() {
        for key in ["model", "effort"] {
            if let Some(v) = last.get(key) {
                next[key] = v.clone();
            }
        }
    }
    if last["model"].is_null() || next["model"] == last["model"] {
        for key in ["win", "remaining", "statusLeft"] {
            if next[key].is_null() && !last[key].is_null() {
                next[key] = last[key].clone();
            }
        }
    }
    next
}

/// The same while a dialog or a panel is up: what it leaves of the footer is no footer. Only a report
/// of the context is news.
pub fn keep_covered(next: Value, last: &Value) -> Value {
    if last.is_null() {
        return next;
    }
    let mut kept = last.clone();
    if !next["remaining"].is_null() {
        for key in ["remaining", "win"] {
            kept[key] = next[key].clone();
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::dialog::{Cut, Hidden};
    use super::*;

    fn prompt(agent: Agent, screen: &str) -> Value {
        live(Some(agent), screen, &Waiting::default(), false).0
    }

    fn panel(agent: Agent, screen: &str) -> Value {
        live(Some(agent), screen, &Waiting::default(), false).1
    }

    const ALL: [Agent; 4] = [Agent::Agy, Agent::Claude, Agent::Codex, Agent::Pi];

    const AGY_WORKING: &str = "\
> fix the tests
  in app/

▸ Thought for 3s
● Read src/main.rs
⠹ Thinking (3s · esc to interrupt)
● Ran cargo test
I found the failing assertion.
⠹ Editing src/parser.rs (esc to interrupt)
──────────────────────────────────────────
> 
──────────────────────────────────────────
  ? for shortcuts";

    #[test]
    fn agy_works_while_a_spinner_is_over_its_input_box() {
        assert!(working(AGY_WORKING));
    }

    #[test]
    fn a_spinner_above_later_lines_is_history() {
        assert!(!working("> go\n⠹ Thinking (1s)\n● Read a.rs\nDone reading.\nmore\nand more\nlast line\n"));
    }

    #[test]
    fn pi_s_spinner_is_drawn_inside_a_rule() {
        let screen = "\
 Running exact command with bash
── ⠋ Working ──────────────────────────────
──────────────────────────────────────────
 
──────────────────────────────────────────
~/proj (main)                    Prompts 1
6.7%/400k (auto)              gpt-6 • medium";
        assert!(working(screen));
        let u = usage(screen);
        assert_eq!(u["ctxPct"], 6.7);
        assert_eq!(u["win"], 400000.0);
    }

    #[test]
    fn claude_works_while_its_star_or_a_timed_tool_line_shows() {
        let base = "❯ run it\n⏺ Running curl to fetch the page\n";
        let tool = format!(
            "{base}  Running curl to fetch the page · 9s\n  ⎿  $ curl -sI x\n──────────────\n❯ \n──────────────\n  footer"
        );
        assert!(working(&tool));
        let think = "❯ run it\n✻ Brewing… (3s · esc to interrupt)\n──────────────\n❯ \n──────────────\n  footer";
        assert!(working(think));
        let done =
            "❯ run it\n⏺ HTTP/2 200\n✻ Brewed for 4s · done 11:09 PM\n──────────────\n❯ \n──────────────\n  footer";
        assert!(!working(done));
    }

    #[test]
    fn codex_s_input_line_and_footer() {
        let screen = "\
› Run the shell command
• Working (3s • esc to interrupt)
› Ask Codex to do anything
  GPT-6.2 xhigh · 451K window · Context 88% left · 5h 70% left · weekly 0% left
  ← for agents · ? for shortcuts";
        assert!(working(screen));
        let u = usage(screen);
        assert_eq!(u["win"], 451000.0);
        assert_eq!(u["ctxPct"], 12.0);
        assert_eq!(u.as_object().map(|o| o.len()), Some(2), "only the context window");
    }

    #[test]
    fn a_percentage_in_a_reply_is_not_usage() {
        let screen = "● Done\nCoverage went from 50%/100 to 80%/100.\nline\nline\nline\nline\nline\nline";
        assert_eq!(usage(screen), Value::Null);
    }

    #[test]
    fn agy_s_usage_panel_under_its_input_box() {
        let screen = "\
──────────────────────────────────────────
>
──────────────────────────────────────────
└ Models & Quota
  GEMINI MODELS
  Weekly Limit Remaining
    [███░░░] 23.69%
    Refreshes in 4d 10h
  ↑/↓ Scroll · pgup/pgdown Page · esc Close
  ? for shortcuts";
        let p = panel(Agent::Agy, screen);
        assert_eq!(p["lines"][0], "└ Models & Quota");
        assert_eq!(p["lines"][3], "    [███░░░] 23.69%");
        assert_eq!(p["hint"], "↑/↓ Scroll · pgup/pgdown Page · esc Close");
    }

    #[test]
    fn claude_s_panel_starts_under_its_bar_and_codex_s_after_blank_rows() {
        let claude = "⚠ note\n▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n  Settings  Usage\n\n  Current week\n  44% used\n\n  ←/→ to switch · Esc to close";
        assert_eq!(panel(Agent::Claude, claude)["lines"], json!(["Settings  Usage", "", "Current week", "44% used"]));
        // Bug: its holiday lights over a panel drew it eight times a second. Braille without them is a chart.
        let lights = "▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n  Settings  Usage\n\n  ⠉⠒⠢⡤⠤⢄⣀\n   ⡰⢏●⡦⠣ ⣂⠶●⡴⣠\n   ⠈⠋⠙⠥⠂ ⠐⠙⠚⠥\n\n  Current week\n\n  ⡰⢏⡦⠣\n  44% used";
        let p = panel(Agent::Claude, lights);
        assert_eq!(p["lines"], json!(["Settings  Usage", "", "Current week", "", "⡰⢏⡦⠣", "44% used"]));
        let codex = "  >_ OpenAI Codex\n\n\n\n\n  >_ Session status\n\n  Model: x\n  ←/→ tabs · esc close";
        assert_eq!(panel(Agent::Codex, codex)["lines"], json!([">_ Session status", "", "Model: x"]));
        assert_eq!(panel(Agent::Agy, AGY_WORKING), Value::Null);
    }

    #[test]
    fn claude_s_approval_replaces_its_input_box() {
        let screen = "\
❯ Run the shell command
  Running curl · 9s
────────────────────────────────
 Bash command
 curl -sI https://example.com
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again
   3. No

 Tab to amend · Esc to cancel";
        let v = prompt(Agent::Claude, screen);
        assert_eq!(
            v["options"],
            json!([{"label": "Yes", "n": 1}, {"label": "Yes, and don't ask again", "n": 2}, {"label": "No", "n": 3}])
        );
        assert_eq!(panel(Agent::Claude, screen), Value::Null);
    }

    #[test]
    fn what_is_out_of_view_and_what_one_message_answers_reach_the_chat() {
        let choice = |label: &str, desc: &str| crate::ask::Choice { label: label.into(), desc: desc.into() };
        let one = crate::ask::Question {
            q: "Which?".into(),
            header: "Pick".into(),
            options: vec![choice("A", "first"), choice("B", "")],
            multi: true,
        };
        let two = crate::ask::Question { q: "Why?".into(), ..Default::default() };
        let ask = crate::ask::Ask { call: None, questions: vec![one, two], via_message: true };
        let mut d = Dialog::unseen(&ask, Form::Message, None);
        let v = d.json();
        assert_eq!(v["cut"], Value::Null);
        assert_eq!(v["more"], Value::Null);
        assert_eq!(
            v["questions"],
            json!([
                {"q": "Which?", "header": "Pick", "multi": true,
                 "options": [{"label": "A", "desc": "first"}, {"label": "B"}]},
                {"q": "Why?", "header": "", "multi": false, "options": []},
            ])
        );
        d.cut = Some(Cut::Lines(Hidden { above: 67, below: 0 }));
        d.more = Some(Hidden { above: 0, below: 3 });
        d.picker.below = true;
        let cut = d.json();
        assert_eq!(cut["cut"], json!({"above": 67, "below": 0}));
        assert_eq!(cut["more"], json!({"above": 0, "below": 3}));
        assert_eq!((&cut["above"], &cut["below"]), (&json!(false), &json!(true)));
        assert_eq!(cut["id"], v["id"], "a longer pane is the same dialog");
        d.cut = Some(Cut::Unknown);
        assert_eq!(d.json()["cut"], json!(true));
        let panel = Shown::panel(&["Search settings"], "Esc to close").typing("abc").json().1;
        assert_eq!(panel["typing"], json!({"text": "abc"}));
    }

    #[test]
    fn a_list_in_a_reply_is_not_a_prompt() {
        for agent in ALL {
            assert_eq!(prompt(agent, "Options:\n> 1. one\n  2. two\nThat's all."), Value::Null);
        }
        assert_eq!(prompt(Agent::Agy, AGY_WORKING), Value::Null);
    }

    /// Claude Code's /config (v2.1), as a 38-row terminal shows it.
    fn claude_config(selected: &str, hint: &str) -> String {
        let rows = [
            "Time format                                 auto ›",
            "Default permission mode                     Bypass Permissions",
            "Worktree base ref                           fresh",
            "Use auto mode during plan                   on",
            "Respect .gitignore in file picker           off",
            "Skip the /copy picker                       off",
            "Copy on select                              on",
            "Auto-scroll                                 on",
            "Open agents view by default                 off",
            "Theme                                       Dark mode ›",
            "Language                                    繁體中文 ›",
            "Model                                       opus ›",
        ];
        let list: String = rows
            .iter()
            .map(|r| if r.starts_with(selected) { format!("  ❯ {r}\n") } else { format!("    {r}\n") })
            .collect();
        format!(
            "✻ Cooked for 2s · done 1:45 PM\n▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n  Settings  Status   Config   Usage   Stats\n  ⌕ Search settings…\n    ↑ 20 more\n{list}    ↓ 22 more\n\n  {hint}"
        )
    }

    /// Bug: /config's list of settings read as a question with 50 answers, so the chat showed
    /// a card taller than the window, each setting a numbered answer. It is a panel.
    #[test]
    fn claude_s_config_is_a_panel_not_a_question() {
        for hint in [
            "↓ to navigate · ↑ to switch tabs · esc to go back",
            "↑/↓ to navigate · / to search · enter to open · esc to close",
            "↓ to navigate · ↑ to switch tabs · esc to clear",
        ] {
            let screen = claude_config("Theme", hint);
            let (asked, shown) = live(Some(Agent::Claude), &screen, &Waiting::default(), false);
            assert_eq!(asked, Value::Null, "{hint}");
            assert_eq!(shown["hint"], hint);
            let lines = shown["lines"].as_array().unwrap();
            assert_eq!(lines[0], "Settings  Status   Config   Usage   Stats");
            assert!(lines.iter().any(|l| l.as_str().unwrap().starts_with("❯ Theme")), "{lines:?}");
        }
    }

    #[test]
    fn a_percentage_in_a_reply_just_over_the_input_box_is_not_usage() {
        let screen = "\
● Done
Coverage went from 50%/100 to 80%/100.
──────────────────────────────────────────
> 
──────────────────────────────────────────
  ? for shortcuts";
        assert_eq!(usage(screen), Value::Null);
    }

    mod props {
        use super::*;
        use proptest::prelude::*;

        const PIECES: [&str; 66] = [
            "──────────────",
            "▔▔▔▔▔▔▔▔▔▔▔▔",
            "❯ ",
            "› ",
            "> ",
            "1. ",
            "2) ",
            "10. ",
            "esc to interrupt",
            "Esc to cancel",
            "Enter to confirm",
            "esc close",
            "Esc to go back",
            "↑/↓",
            "⠋ ",
            "✻ ",
            "Working…",
            "(",
            ")",
            " · ",
            "9s",
            "6.7%/400k",
            "NaN%/1k",
            "-5%/2M",
            "%/",
            "k",
            "451K window · Context 88% left",
            "Context 120% left",
            " window · ",
            "│",
            "╭",
            "\n",
            "\n",
            "\n",
            "  ",
            " ",
            "a",
            "全形",
            "🙂",
            "\t",
            "\u{7}",
            "\r",
            "[hc]",
            "e\u{301}",
            "Ask  A   Submit",
            "Ask · A",
            "[ ] ",
            " ✔",
            "Submit",
            "Select model",
            "Effort",
            "Question 1/2",
            "Your answer:",
            "enter submit answer",
            "→ ",
            "(3/14)",
            " ←  □ A   ✓ Submit  →",
            "┗━━━",
            "┃",
            "╰───",
            "╭───",
            "↑↓ navigate • enter select • esc cancel",
            "Enter to select · Ctrl+S to set as default",
            "Switch Model",
            "Search:",
            "Chat about this",
        ];

        fn screen() -> impl Strategy<Value = String> {
            prop::collection::vec(prop::sample::select(&PIECES[..]), 0..60).prop_map(|p| p.concat())
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(20_000))]

            /// Any screen reads without a panic, and what it reads is in range: a share of the
            /// context that is a number from 0, a window above 0, a selected option that is one
            /// of the options.
            #[test]
            fn any_screen_reads_in_range(s in screen()) {
                let _ = crate::screen::working(&s);
                let u = usage(&s);
                if let Some(p) = u.get("ctxPct") {
                    let p = p.as_f64();
                    prop_assert!(p.is_some_and(|p| p.is_finite() && p >= 0.0), "ctxPct {:?}", u);
                }
                if let Some(w) = u.get("win") {
                    prop_assert!(w.as_f64().is_some_and(|w| w.is_finite() && w > 0.0), "win {:?}", u);
                }
                for agent in ALL {
                    let (p, shown) = live(Some(agent), &s, &Waiting::default(), false);
                    prop_assert!(p.is_null() || shown.is_null());
                    let n = p["options"].as_array().map_or(0, Vec::len);
                    prop_assert!(p["sel"].as_u64().is_none_or(|i| (i as usize) < n), "{:?}", p);
                }
            }
        }
    }
}

/// Property tests: each guards a bug the screen reader once had. A screen is built from
/// the bottom each agent draws (input box, footer), status lines in each agent's form,
/// and prose that is never a key hint, a status, a rule or a footer.
#[cfg(test)]
mod props {
    use super::*;
    use proptest::collection::vec;
    use proptest::prelude::*;
    use proptest::sample::select;

    const RULE: &str = "──────────────────────────────────────────";
    /// What replies are made of.
    const PROSE: &str = "the build passes now parser tests file all good coverage went up changed two lines in app/ done see below next fixed it and cargo src/main.rs is ok I";
    /// What steps are made of; no word of it is in PROSE.
    const STEP: &str = "Editing Reading Thinking Running Searching Writing parser.rs config docs";
    const SPIN: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    /// Words a step can share with a menu's key hint ("Waiting for CI to confirm").
    const HINTISH: &[&str] = &["to confirm", "to select", "to navigate", "enter to"];

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Face {
        Agy,
        Claude,
        Codex,
        Pi,
    }

    impl Face {
        fn prompt(self, screen: &str) -> Value {
            live(Some(self.agent()), screen, &Waiting::default(), false).0
        }

        fn agent(self) -> Agent {
            match self {
                Face::Agy => Agent::Agy,
                Face::Claude => Agent::Claude,
                Face::Codex => Agent::Codex,
                Face::Pi => Agent::Pi,
            }
        }
    }

    fn face() -> impl Strategy<Value = Face> {
        select(vec![Face::Agy, Face::Claude, Face::Codex, Face::Pi])
    }

    /// Bug: Claude's "✻ …", Codex's "• …" and pi's "── ⠋ … ──" status lines read as a key hint
    /// when the step named one, so a list in the reply over it turned into a question.
    #[test]
    fn a_status_line_naming_a_key_is_not_a_key_hint() {
        for (f, line) in [
            (Face::Claude, "✻ Waiting for CI to confirm… (3s · esc to interrupt)"),
            (Face::Codex, "• Waiting for CI to confirm (3s • esc to interrupt)"),
            (Face::Pi, "── ⠋ Waiting for CI to confirm ──────"),
        ] {
            let screen = format!("> 1. alpha\n  2. beta\n{line}\n{}", bottom(f));
            assert_eq!(f.prompt(&screen), Value::Null, "{line}");
        }
    }

    /// The input box and footer each agent draws under everything else.
    fn bottom(f: Face) -> String {
        match f {
            Face::Agy => format!("{RULE}\n> \n{RULE}\n  ? for shortcuts"),
            Face::Claude => format!("{RULE}\n❯ \n{RULE}\n  ? for shortcuts"),
            Face::Codex => "› Ask Codex to do anything\n  ? for shortcuts".to_string(),
            Face::Pi => format!("{RULE}\n \n{RULE}\n~/proj (main)"),
        }
    }

    /// Some words of vocab.
    fn words(vocab: &'static str, n: std::ops::Range<usize>) -> impl Strategy<Value = String> {
        vec(select(vocab.split(' ').collect::<Vec<_>>()), n).prop_map(|w| w.join(" "))
    }

    /// A line of a reply.
    fn prose() -> impl Strategy<Value = String> {
        (select(&["", "● ", "- ", "  "][..]), words(PROSE, 1..8)).prop_map(|(lead, w)| format!("{lead}{w}"))
    }

    fn lines(v: &[String]) -> String {
        v.iter().map(|l| format!("{l}\n")).collect()
    }

    /// The line an agent animates while it works, and the status it reads as.
    fn working(f: Face) -> impl Strategy<Value = (String, String)> {
        let time = prop::option::of((select(&["3s", "12s", "1m 5s", "2h 3m"][..]), select(&["·", "•"][..])));
        (words(STEP, 1..4), time, select(SPIN)).prop_map(move |(step, time, spin)| {
            let (hint, after) = match time {
                Some((t, sep)) => (format!("({t} {sep} esc to interrupt)"), format!(" ({t})")),
                None => ("(esc to interrupt)".to_string(), String::new()),
            };
            match f {
                Face::Agy => (format!("{spin} {step} {hint}"), format!("{step}{after}")),
                Face::Claude => (format!("✻ {step}… {hint}"), format!("{step}…{after}")),
                Face::Codex => (format!("• {step} {hint}"), format!("{step}{after}")),
                Face::Pi => (format!("── {spin} {step} {hint} ──────"), format!("{step}{after}")),
            }
        })
    }

    fn agent_working() -> impl Strategy<Value = (Face, (String, String))> {
        face().prop_flat_map(|f| (Just(f), working(f)))
    }

    /// A numbered list as a reply shows it; one row may carry a quote or selection mark.
    fn reply_list(marked: bool) -> impl Strategy<Value = Vec<String>> {
        let mark = if marked { Just(true).boxed() } else { any::<bool>().boxed() };
        (vec(words(PROSE, 1..5), 2..6), mark, any::<prop::sample::Index>(), select(&['>', '❯', '›'][..])).prop_map(
            |(items, mark, at, c)| {
                let at = at.index(items.len());
                let row = |(i, t): (usize, &String)| {
                    if mark && i == at { format!("{c} {}. {t}", i + 1) } else { format!("  {}. {t}", i + 1) }
                };
                items.iter().enumerate().map(row).collect()
            },
        )
    }

    proptest! {
        /// Each agent's status line just over its input box reads as work, Codex's "•" form too.
        #[test]
        fn a_status_over_the_input_box_is_work(
            (f, (line, _)) in agent_working(),
            above in vec(prose(), 0..5),
            blank in 0..3usize,
        ) {
            let screen = format!("{}{line}\n{}{}", lines(&above), "\n".repeat(blank), bottom(f));
            prop_assert!(super::working(&screen));
        }

        /// Bug: a spinner that had scrolled up into the history read as the step the agent is on.
        #[test]
        fn a_status_with_lines_under_it_is_history((f, (line, _)) in agent_working(), under in vec(prose(), 4..10)) {
            let screen = format!("{line}\n{}{}", lines(&under), bottom(f));
            prop_assert!(!super::working(&screen));
        }

        /// Bug: "50%/100" in a reply read as how full the context window is. Only the footer counts.
        #[test]
        fn a_percentage_in_a_reply_is_not_the_context(
            (f, pct, k, tenth) in (face(), 0..=100u32, 1..=2000u32, 0..10u32),
            said in (0..=100u32, 1..=999u32, select(&["k", "K", "", "M"][..]), any::<bool>()).prop_map(|(p, w, unit, codex)| {
                if codex { format!("the {w}K window · Context {p}% left now") } else { format!("coverage went from {p}%/{w}{unit} to done") }
            }),
            under in vec(prose(), 6..10),
        ) {
            let (foot, want) = match f {
                Face::Codex => (
                    format!("› Ask Codex to do anything\n  GPT-6 xhigh · {k}K window · Context {}% left · weekly 0% left\n  ? for shortcuts", 100 - pct),
                    json!({"ctxPct": pct as f64, "win": k as f64 * 1000.0}),
                ),
                Face::Pi => (
                    format!("{RULE}\n \n{RULE}\n~/proj (main)\n{pct}.{tenth}%/{k}k (auto)   gpt-6 • medium"),
                    json!({"ctxPct": format!("{pct}.{tenth}").parse::<f64>().unwrap(), "win": k as f64 * 1000.0}),
                ),
                _ => (bottom(f), Value::Null),
            };
            let screen = format!("{said}\n{}{foot}", lines(&under));
            prop_assert_eq!(usage(&screen), want);
        }

        /// Bug: a panel (/usage) kept the indent of the screen it was drawn on, or lost the
        /// indent of its own rows. The common indent goes; the rest stays.
        #[test]
        fn a_panel_loses_its_common_indent_and_keeps_the_rest(
            (f, head, hint) in select(vec![
                (Face::Agy, format!("{RULE}\n>\n{RULE}\n"), "  ↑/↓ Scroll · pgup/pgdown Page · esc Close\n  ? for shortcuts"),
                (Face::Claude, "⚠ note\n▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n".to_string(), "  ←/→ to switch · Esc to close"),
                (Face::Codex, "  >_ OpenAI Codex\n\n\n\n\n".to_string(), "  ←/→ tabs · esc close"),
            ]),
            base in 0..6usize,
            rows in vec(prop::option::weighted(0.8, (0..6usize, words(PROSE, 1..6))), 1..20).prop_filter(
                "text first and last, never three blank rows in a row",
                |r| r[0].is_some() && r[r.len() - 1].is_some() && r.windows(3).all(|w| w.iter().any(Option::is_some)),
            ),
        ) {
            // Codex keeps the first two columns for its cursor.
            let base = if f == Face::Codex { base + 2 } else { base };
            let least = rows.iter().flatten().map(|(r, _)| *r).min().unwrap_or(0);
            let body: String = rows
                .iter()
                .map(|r| r.as_ref().map_or("\n".to_string(), |(r, t)| format!("{}{t}\n", " ".repeat(base + r))))
                .collect();
            let want: Vec<String> =
                rows.iter().map(|r| r.as_ref().map_or(String::new(), |(r, t)| format!("{}{t}", " ".repeat(r - least)))).collect();
            let shown = live(Some(f.agent()), &format!("{head}{body}\n{hint}"), &Waiting::default(), false).1;
            prop_assert_eq!(&shown["lines"], &json!(want));
        }

        /// Bug: a numbered list in a reply read as a menu waiting for an answer.
        #[test]
        fn a_numbered_list_in_a_reply_is_not_a_menu(
            f in face(),
            before in vec(prose(), 0..4),
            list in reply_list(false),
            after in vec(prose(), 0..4),
        ) {
            let screen = format!("{}{}{}{}", lines(&before), lines(&list), lines(&after), bottom(f));
            prop_assert_eq!(f.prompt(&screen), Value::Null);
        }

        /// Bug: the line an agent animates ("⠹ Thinking (3s · esc to interrupt)") read as a
        /// menu's key hint, so a list in the reply over it turned into a question. agy's step
        /// can name anything, words a key hint uses too.
        #[test]
        fn a_status_line_is_not_a_key_hint(
            (f, (line, _)) in agent_working(),
            agy in (select(SPIN), words(STEP, 1..3), select(HINTISH), words(STEP, 0..2))
                .prop_map(|(spin, a, h, b)| format!("{spin} {a} {h} {b} (esc to interrupt)")),
            agy_says_more in any::<bool>(),
            list in reply_list(true),
        ) {
            let line = if f == Face::Agy && agy_says_more { agy } else { line };
            let screen = format!("{}{line}\n{}", lines(&list), bottom(f));
            prop_assert_eq!(f.prompt(&screen), Value::Null);
        }

        /// Bugs: Claude's approval menu takes the place of its input box, and Codex marks the
        /// chosen row with "›", the mark of its input line; either way the menu was lost.
        /// A menu reads as its question, its options and the one selected.
        #[test]
        fn a_menu_reads_as_its_question_options_and_selection(
            f in select(vec![Face::Agy, Face::Claude, Face::Codex]),
            question in vec(words(PROSE, 1..6), 1..3),
            (options, sel) in vec(words(PROSE, 1..5), 2..6).prop_flat_map(|o| { let n = o.len(); (Just(o), 0..n) }),
            before in vec(prose(), 0..4),
        ) {
            let rows = |indent: &str, mark: &str| -> String {
                let row = |(i, o)| format!("{indent}{} {}. {o}\n", if i == sel { mark } else { " " }, i + 1);
                options.iter().enumerate().map(row).collect()
            };
            let asked = |indent: &str| question.iter().map(|q| format!("{indent}{q}\n")).collect::<String>();
            let screen = match f {
                // Under a rule, in place of its input box.
                Face::Claude => format!(
                    "{}❯ run it\n  Running curl · 9s\n{RULE}\n Bash command\n\n   curl\n\n{}{}\n Esc to cancel · Tab to amend",
                    lines(&before), asked(" "), rows(" ", "❯"),
                ),
                // Two empty rows part it from the conversation.
                Face::Codex => format!(
                    "{}\n\n{}\n{}\n  Press enter to confirm or esc to cancel",
                    lines(&before), asked("  "), rows("", "›"),
                ),
                _ => format!(
                    "{}\nRun a command\n{RULE}\nRequesting permission for:\ncurl\n\n{}{}\n↑/↓ Navigate · enter Select\n  ? for shortcuts",
                    lines(&before), asked(""), rows("", ">"),
                ),
            };
            let v = f.prompt(&screen);
            let labels: Vec<&Value> = v["options"].as_array().into_iter().flatten().map(|o| &o["label"]).collect();
            prop_assert_eq!(labels, options.iter().collect::<Vec<_>>(), "{}", screen);
            prop_assert_eq!(&v["sel"], &json!(sel));
            let all = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
            prop_assert_eq!(all(v["q"].as_str().unwrap_or("")), all(&question.join(" ")), "{}", screen);
        }
    }
}
