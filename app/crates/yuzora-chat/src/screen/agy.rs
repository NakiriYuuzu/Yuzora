//! agy's dialogs. A question or an approval takes the place of its input box, under a heading and a
//! rule; in a low pane they scroll off first. Its panels are drawn between the input box and its last
//! row, the status line.

use super::dialog::*;
use super::{Shown, composer, full_rule, last_block, outdent, track};
use crate::agent::Agent;
use crate::ask::{Choice, Question, split_label};
use crate::chat::Waiting;

const OTHER: &str = "Write-in...";

pub(super) fn read(lines: &[&str], waiting: &Waiting) -> Shown {
    let foot = lines.len() - 1;
    let wide = lines.iter().map(|l| width(l)).max().unwrap_or(0);
    // A message in the conversation is under a rule too, a shorter one.
    if let Some((_, end)) = composer(Agent::Agy, lines).filter(|&(top, end)| {
        let wide = |i: usize| lines.get(i).map(|l| width(l));
        top.checked_sub(1).is_none_or(|i| wide(i) == wide(end))
    }) {
        // A list longer than the pane goes on under its last row, over the status line.
        let short = !status(lines[foot]);
        let under = lines.get(end + 1..foot + usize::from(short)).unwrap_or_default();
        // One row there is a remark on the box ("press esc again to rewind"), not a panel.
        let mut said = under.iter().map(|l| l.trim()).filter(|l| !l.is_empty());
        let remark = said.next().is_none_or(|l| {
            let l = l.to_lowercase();
            l.starts_with("press ") && l.contains(" to ") && said.next().is_none()
        });
        if !remark {
            let shown = panel(under, wide);
            let marked = matches!(&shown, Shown::Panel(p) if p["sel"].is_u64());
            return if short && !marked { shown.sel(None).set("cut", true.into()) } else { shown };
        }
        return match waiting.asks.first() {
            Some(ask) if lines[foot].contains("needs you") => {
                let mut d = Dialog::unseen(ask, Form::Unseen, Some(OTHER));
                d.stuck = Some(
                    "agy asked this and then didn't show it, so it can't be answered. Cancel stops the turn; then ask agy again.",
                );
                Shown::asked(d)
            }
            _ => Shown::Nothing,
        };
    }
    let rule = (0..lines.len()).rev().find(|&i| full_rule(lines[i]));
    if rule.is_none() && lines[0] == "Accessing workspace:" {
        let hint = last_block(lines);
        return trust(&lines[..hint]).map_or_else(|| Shown::raw(lines).asks(), Shown::asked);
    }
    if rule.is_some_and(|i| i + 1 >= foot) {
        // Under the end of a text in the input box that is longer than the pane.
        return Shown::Nothing;
    }
    let from = rule.map_or(0, |i| i + 1);
    let above = if status(lines[foot]) { &lines[..foot] } else { lines };
    let end = above.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
    let hint_at = last_block(&above[..end]);
    let keys = join(&above[hint_at..end]).to_lowercase();
    if keys.starts_with("keyboard:") {
        // Under an input box that has scrolled off.
        return panel(&above[from..], wide);
    }
    if !(keys.contains("navigate") || keys.contains("enter ")) {
        // Over the conversation it has the rows of its own block (the survey), else the whole screen.
        let talk = lines[from].starts_with('>') && rule.is_some();
        return panel(if talk { &above[hint_at..] } else { above }, wide);
    }
    let heading = rule.and_then(|i| i.checked_sub(1)).map_or("", |i| lines[i].trim());
    let asks = ["skip", "esc back", "enter select", "enter write-in", "space toggle"];
    let asked = if heading.is_empty() { asks.iter().any(|k| keys.contains(k)) } else { heading == "Question" };
    let amends = !keys.contains("navigate");
    if heading.is_empty() && !asked && amends && !above[from..hint_at.max(from)].iter().any(|l| amended(l)) {
        // The feedback page, without the input box over it.
        return panel(&above[from..], wide);
    }
    let room = rule.map_or(wide, |i| width(lines[i]));
    let dialog = above.get(from..hint_at).and_then(|body| {
        if asked {
            question(body, room, rule.is_some(), waiting)
        } else {
            approval(heading, body, amends, room, rule.is_some(), waiting)
        }
    });
    let start = if heading.is_empty() { from } else { from - 2 };
    let due = !heading.is_empty() || lines[foot].contains("needs you");
    dialog.map_or_else(
        || {
            let shown = panel(&above[start..], wide);
            if due { shown.asks() } else { shown }
        },
        Shown::asked,
    )
}

/// The line under an approval's last answer, to say what to do instead.
fn amended(l: &str) -> bool {
    l.starts_with("    >")
}

/// Its last row: what a key does on the left, the mode and the model on the right.
fn status(l: &str) -> bool {
    let own = ["? for shortcuts", "esc to canc"].iter().any(|k| l.trim_start().starts_with(k));
    let wide = |l: &str| !l.starts_with([' ', '>']) && l.split_once("    ").is_some_and(|(_, r)| r.contains(" · "));
    own || wide(l) || (l.starts_with("   ") && (l.contains(" · ") || depth(l) > 20) && !hinted(l))
}

/// Whether a row starts the key hints of a panel.
fn hinted(l: &str) -> bool {
    ["Keyboard:", "↑/↓ ", "←/→ ", "enter ", "esc ", "ctrl+"].iter().any(|k| l.trim_start().starts_with(k))
}

/// Its first page in a folder it doesn't know: a title, text, and two rows without numbers.
fn trust(body: &[&str]) -> Option<Dialog> {
    let room = body.iter().map(|l| width(l)).max()?;
    let at = body.iter().rposition(|l| l.starts_with("> "))?;
    let first = last_block(&body[..=at]);
    let (options, sel) = listed(&body[first..], |l| Some(Start { cur: l.starts_with('>'), num: None, col: 2 }));
    let text = unwrap(&outdent(body.get(1..first)?), room, 0);
    let (about, rest) = text.trim().split_once("\n\n")?;
    let (q, more) = rest.split_once("\n\n").unwrap_or((rest, ""));
    let header = body[0].trim().trim_end_matches(':').to_owned();
    let detail = format!("{about}\n\n{more}").trim().to_owned();
    Some(Dialog { kind: "approval", header, q: q.to_owned(), detail, options, sel, ..Dialog::default() })
}

/// A numbered row: where it is, whether the cursor is on it, its number, the column its text is in and
/// the text.
#[derive(Clone, Copy)]
struct Row<'a> {
    at: usize,
    cur: bool,
    num: usize,
    col: usize,
    text: &'a str,
}

/// The rows the options start at. An option's own text may have numbered lines. With the call, only
/// a row with the text of its option is one; without it, only a row that goes on counting.
fn starts<'a>(body: &[&'a str], q: Option<&Question>) -> Vec<Row<'a>> {
    let row = |(at, l): (usize, &&'a str)| numbered(l, 0).map(|(cur, num, col, text)| Row { at, cur, num, col, text });
    let all: Vec<Row> = body.iter().enumerate().filter_map(row).collect();
    let mut out: Vec<Row> = Vec::new();
    if let Some(q) = q {
        let own = |r: &&Row| match q.options.get(r.num.wrapping_sub(1)) {
            Some(c) => begins(c, marked(r.text).1),
            None => r.num == q.options.len() + 1,
        };
        for r in all.iter().rev().filter(own) {
            if out.last().is_none_or(|below| below.num == r.num + 1) {
                out.push(*r);
            }
        }
        out.reverse();
        return out;
    }
    let Some(last) = all.last() else { return out };
    let block = last_block(&body[..last.at]);
    let counted = |from: usize| {
        let mut rows: Vec<Row> = Vec::new();
        for r in &all[from..] {
            match rows.last_mut() {
                Some(over) if r.num == over.num + 1 => rows.push(*r),
                // The one of the two that has the cursor is an option.
                Some(over) if r.num == over.num && r.cur => *over = *r,
                Some(_) => {}
                None => rows.push(*r),
            }
        }
        rows
    };
    let near = all.iter().position(|r| r.at >= block).unwrap_or(0);
    if all[near].num > 1
        // An option with an empty row in it.
        && let Some(first) = all.iter().rposition(|r| r.num == 1)
        && let rows = counted(first)
        && rows.last().is_some_and(|r| r.at == last.at)
    {
        return rows;
    }
    counted(near)
}

/// Whether a row has the start of this option, whatever stands between its label and the rest.
fn begins(c: &Choice, row: &str) -> bool {
    let solid = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    (solid(&c.label) + &solid(&c.desc)).starts_with(&solid(row))
}

/// The tick box of an option, or the "✓" of the one that is the answer, and its text.
fn marked(text: &str) -> (Option<bool>, &str) {
    let given = || text.strip_prefix("✓ ").map(|t| (true, t));
    tick(text).or_else(given).map_or((None, text), |(on, t)| (Some(on), t))
}

/// The options that start at these rows, wrapped to the first column, and the one under the cursor.
fn choices(body: &[&str], starts: &[Row], room: usize) -> (Vec<Opt>, Option<usize>) {
    let opt = |(i, r): (usize, &Row)| {
        let end = starts.get(i + 1).map_or(body.len(), |next| next.at);
        let more = body[r.at + 1..end].iter().copied().filter(|l| !l.is_empty());
        let rows: Vec<&str> = std::iter::once(r.text).chain(more).collect();
        // Wrapped before the cursor's two columns go in front of the first row.
        let label = unwrap(&rows, room.saturating_sub(2), r.col.saturating_sub(2));
        Opt { label, num: Some(r.num), ..Opt::default() }
    };
    (starts.iter().enumerate().map(opt).collect(), starts.iter().position(|r| r.cur))
}

/// The rows over a list. One that doesn't start at its first option has the rest of another there.
fn over<'a, 'b>(body: &'b [&'a str], first: &Row) -> &'b [&'a str] {
    &body[..if first.num > 1 { last_block(&body[..first.at]) } else { first.at }]
}

fn question(body: &[&str], room: usize, top: bool, waiting: &Waiting) -> Option<Dialog> {
    let line = body.iter().rposition(|l| l.trim() == "Your answer:");
    let typing =
        line.map(|at| body[at + 1..].iter().map(|l| l.trim()).collect::<Vec<_>>().join("\n").trim().to_owned());
    let (body, cue) = uncued(&body[..line.unwrap_or(body.len())]);
    let read = |q: Option<&Question>| page(&body, cue, room, top, typing.clone(), q);
    let asked = waiting.asks.iter().flat_map(|ask| &ask.questions);
    let sole = asked.clone().count() == 1;
    let known = asked.clone().find_map(|q| {
        let mut d = read(Some(q))?;
        // Nothing of the question is left over the line to write in.
        let blank = d.q.is_empty() && d.options.iter().all(|o| o.role.is_some());
        if !(blank && sole) {
            let Told { ask, at, .. } = d.told(waiting).filter(|t| t.q == q)?;
            let total = ask.questions.len();
            d.page = (total > 1).then(|| Page { at, total, ..Page::default() });
        }
        d.fill(q, Some(OTHER), false);
        Some(d)
    });
    known.or_else(|| read(None))
}

/// A page of a question as the screen has it, its options told apart by the call's.
fn page(
    body: &[&str],
    mut cue: Cue,
    room: usize,
    top: bool,
    typing: Option<String>,
    q: Option<&Question>,
) -> Option<Dialog> {
    let mut d = Dialog { form: Form::Question, kind: "question", typing, ..Dialog::default() };
    let starts = starts(body, q);
    let Some(first) = starts.first() else {
        d.typing.as_ref()?;
        d.options = vec![Opt { label: OTHER.into(), role: Some("other"), ..Opt::default() }];
        d.sel = Some(0);
        d.hide(cue, false);
        return Some(d);
    };
    d.q = unwrap(over(body, first), room, 0);
    let page = d.q.strip_prefix("Question ").and_then(|h| h.split_once(':')).and_then(|(page, q)| {
        let (at, total) = page.split_once('/')?;
        Some((at.parse::<usize>().ok()?, total.parse::<usize>().ok()?, q.trim_start().to_owned()))
    });
    let top = top || page.is_some();
    if let Some((at, total, q)) = page {
        d.q = q;
        d.page = (total > 1).then(|| Page { at: at.max(1) - 1, total, ..Page::default() });
    }
    (d.options, d.sel) = choices(body, &starts, room);
    let last = d.options.len() - 1;
    for (i, o) in d.options.iter_mut().enumerate() {
        d.multi |= tick(&o.label).is_some();
        let (on, text) = marked(&o.label);
        // What was written stands in the place of its own row, the last.
        let own = text == OTHER
            || match q {
                Some(q) => o.num == Some(q.options.len() + 1),
                None => i == last && i > 0 && o.label.starts_with("✓ "),
            };
        (o.checked, o.label) = (on, text.to_owned());
        if own {
            let text = std::mem::replace(&mut o.label, OTHER.into());
            o.desc = if text == OTHER { String::new() } else { text };
            o.role = Some("other");
        } else if q.is_none() {
            let said = split_label(&o.label);
            (o.label, o.desc) = (said.label, said.desc);
        }
    }
    // In a low pane it draws the option under the cursor alone, and doesn't say so.
    cue.options.above = cue.options.above.max(first.num.saturating_sub(1));
    if d.options[last].role.is_none() {
        cue.options.below = if cue.options.below == 0 { SOME } else { cue.options.below };
    }
    d.hide(cue, top);
    if q.is_none() {
        d.doubt(body, first.at, 0);
    }
    Some(d)
}

fn approval(heading: &str, body: &[&str], amends: bool, room: usize, top: bool, waiting: &Waiting) -> Option<Dialog> {
    let mut d = Dialog { kind: "approval", header: heading.to_owned(), ..Dialog::default() };
    let mut body = body;
    if amends && let Some(at) = body.iter().rposition(|l| amended(l)) {
        d.typing = Some(body[at..].iter().map(|l| tail(l, 6)).collect::<Vec<_>>().join("\n").trim_end().to_owned());
        body = &body[..at];
    }
    // Of what looks like a cue only the lines out of view are agy's: the rest is the request's.
    let own = |l: &&str| cue(l).is_some_and(|c| c == Cue { lines: c.lines, ..Cue::default() });
    let (hidden, body): (Vec<&str>, Vec<&str>) = body.iter().partition(|l| own(l));
    let mut out = uncued(&hidden).1;
    let starts = starts(&body, None);
    let first = starts.first()?;
    (d.options, d.sel) = choices(&body, &starts, room);
    out.options.above = first.num.saturating_sub(1);
    let filled = |rows: &[&str]| rows.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
    let head = over(&body, first);
    let head = &head[..filled(head)];
    let last = last_block(head);
    // What its key does has no place on a card without it. A command's rows are further in, or go on
    // right under one that is.
    let key = |l: &str| depth(l) < 3 && l.trim_start().starts_with("shift+tab to ");
    let asks = last + usize::from(key(head.get(last).unwrap_or(&"")));
    d.q = unwrap(&head[asks..], room, 0).trim().to_owned();
    let asked = head.iter().position(|l| l.starts_with("Requesting permission"));
    let mut about = &head[asked.map_or(0, |i| i + 1).min(last)..last];
    about = &about[..filled(about)];
    if let [.., "", hint] | [hint] = about
        && key(hint)
    {
        about = &about[..about.len() - 1];
    }
    let command = asked.is_some() || d.q.contains("command");
    if command {
        d.detail = lines_of(about, room);
    } else {
        // It is under the file, which the call has without it.
        if let Some(at) = about.iter().rposition(|l| l.starts_with("Reason: ")) {
            d.q = format!("{}\n{}", unwrap(&about[at..], room, 0), d.q);
            about = &about[..at];
        }
        let rows = outdent(about);
        let rows = rows.chunk_by(|_, next| !changed(next)).map(|r| unwrap(r, room.saturating_sub(6), 0));
        d.detail = rows.collect::<Vec<_>>().join("\n");
    }
    d.detail = d.detail.trim_matches('\n').trim_end().to_owned();
    d.hide(out, top || asked.is_some());
    // The end of a command it cut to fit; one may end that way itself.
    if command && let Some(text) = d.detail.strip_suffix("...") {
        d.detail = format!("{text}…");
        d.cut = d.cut.or(Some(Cut::Unknown));
    }
    d.doubt(&body, first.at, 0);
    if command {
        d.request(waiting);
    } else if d.cut.is_some() {
        file(&mut d, waiting);
    }
    Some(d)
}

/// A row of a file: its number, "+" or "-", its text.
fn changed(row: &str) -> bool {
    let row = row.trim_start();
    let text = row.trim_start_matches(|c: char| c.is_ascii_digit());
    text.len() < row.len() && (text.is_empty() || text.starts_with(' '))
}

/// The whole of a file or an edit of which only a part shows, from the call that has that part.
fn file(d: &mut Dialog, waiting: &Waiting) {
    let new = d.options.iter().any(|o| o.label.contains("creation"));
    let rows: Vec<&str> = d.detail.lines().collect();
    let text = |l: &&'_ str| l.trim_start_matches(|c: char| c == ' ' || c.is_ascii_digit()).len();
    let texts = rows.iter().filter(|l| changed(l)).map(|l| &l[l.len() - text(l)..]);
    let texts: Vec<&str> = texts.filter_map(|l| if new { l.strip_prefix('+') } else { Some(l) }).collect();
    let texts = texts.into_iter().filter(|l| new || l.starts_with(['+', '-']));
    let name = rows.first().filter(|l| !changed(l)).map(|l| cells(l).0);
    // macOS has /tmp in /private.
    let names = [name, name.map(|n| n.strip_prefix("/private").unwrap_or(n))];
    let call = names.iter().find_map(|n| waiting.request(&n.iter().copied().chain(texts.clone()).collect::<Vec<_>>()));
    let Some(call) = call else { return };
    let (Some(path), Some(text)) = (&call.path, if new { &call.content } else { &call.edit }) else { return };
    let sign = if new { "+" } else { "" };
    let rows = text.trim_end().lines().map(|l| format!("{sign}{l}"));
    d.detail = std::iter::once(path.clone()).chain(rows).collect::<Vec<_>>().join("\n");
    d.cut = None;
}

/// The lines of a command. Each starts at the fourth column and goes on at the first.
fn lines_of(rows: &[&str], room: usize) -> String {
    let mut lines: Vec<Vec<&str>> = Vec::new();
    for row in rows {
        match (row.strip_prefix("   "), lines.last_mut()) {
            (None, Some(line)) if !row.is_empty() => line.push(row),
            (text, _) => lines.push(vec![text.unwrap_or(row)]),
        }
    }
    let line = |rows: &Vec<&str>| unwrap(rows, room.saturating_sub(6), 0).replace('\n', " ");
    lines.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// A picker, or another panel: its rows, without the status line. Rows that start with "/" are the
/// completion of the command in the input box over them, which stays free. `wide`: the pane's width.
fn panel(rows: &[&str], wide: usize) -> Shown {
    let first = rows.iter().find(|l| !l.is_empty());
    if first.is_some_and(|l| l.strip_prefix("> ").unwrap_or(l).trim_start().starts_with('/')) {
        return Shown::Nothing;
    }
    let end = rows.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
    let foot = (end.saturating_sub(3)..end).find(|&i| hinted(rows[i])).unwrap_or(end);
    let (body, hint) = (&rows[..foot], join(&rows[foot..end]));
    let title = body.iter().find(|l| !l.is_empty()).map_or("", |l| l.trim());
    // The title may have scrolled off; only these two set an effort.
    let dialog = match title {
        "Switch Model" => model(body, wide),
        "Set Effort" => effort(body, wide),
        _ if hint.contains("←/→ Effort") => {
            if hint.contains("↑/↓") {
                model(body, wide)
            } else {
                effort(body, wide)
            }
        }
        _ => None,
    };
    if let Some(d) = dialog {
        return Shown::asked(d);
    }
    let cursor = |l: &str| l.trim_start().starts_with(['>', '›']);
    let mut shown = Shown::panel(body, &hint);
    if body.iter().any(|l| cursor(l)) || hint.contains("↑/↓ Navigate") {
        shown = shown.cursor(cursor);
    }
    // "Details (optional):" with a key that sends what is under it.
    if hint.contains("ctrl+s Submit")
        && let Some(at) = (0..body.len()).rfind(|&i| body[i].ends_with(':') && (i == 0 || body[i - 1].is_empty()))
    {
        return shown.typing(outdent(&body[at + 1..]).join("\n").trim());
    }
    let asked = body.iter().position(|l| l.starts_with("Enter ") && l.ends_with(':'));
    let line = asked.and_then(|at| body[at + 1..].iter().map(|l| l.trim()).find(|l| !l.is_empty()));
    let line = line.map(|l| if l.starts_with("Format:") { "" } else { l });
    match line.or_else(|| body.iter().find_map(|l| searched(cells(l.trim()).0))) {
        Some(text) => shown.typing(text),
        None => shown,
    }
}

/// "[4-9 of 24 items]" under a list: its first and last row that show, and how many there are.
fn window(l: &str) -> Option<(usize, usize, usize)> {
    let (shown, total) = l.trim().strip_prefix('[')?.strip_suffix(" items]")?.split_once(" of ")?;
    let (first, last) = shown.split_once('-')?;
    Some((first.parse().ok()?, last.parse().ok()?, total.parse().ok()?))
}

/// A scale of levels. The pane's edge cuts the last one: as much of it as only one level starts with is
/// that one, less is none.
fn levels(rows: &[&str], wide: usize) -> Option<(Vec<String>, usize)> {
    const LEVELS: [&str; 6] = ["none", "low", "medium", "high", "xhigh", "max"];
    let (mut levels, at) = track(rows)?;
    let last = levels.last()?.clone();
    let cut = rows.iter().any(|l| width(l) >= wide && l.ends_with(&last));
    if cut && !LEVELS.contains(&last.as_str()) {
        levels.pop();
        if let [level] = LEVELS.iter().filter(|l| l.starts_with(&last)).collect::<Vec<_>>()[..] {
            levels.push((*level).to_owned());
        }
    }
    Some((levels, at))
}

fn model(body: &[&str], wide: usize) -> Option<Dialog> {
    let (body, mut cue) = uncued(body);
    let at = body.iter().position(|l| l.starts_with("> "))?;
    let first = last_block(&body[..at]);
    let end = |l: &&str| l.is_empty() || window(l).is_some();
    let end = body[at..].iter().position(end).map_or(body.len(), |i| at + i);
    let (mut options, sel) = listed(&body[first..end], |l| Some(Start { cur: l.starts_with('>'), num: None, col: 2 }));
    for o in &mut options {
        // Under a longer name than the column has room for, right behind it.
        o.current(&["(current)"]);
        if o.desc == "(current)" {
            o.desc.clear();
            o.checked = Some(true);
        }
    }
    let typed = body[..at].iter().find_map(|l| searched(cells(l.trim()).0)).unwrap_or_default();
    let mut d = Dialog { kind: "model", q: "Switch Model".into(), options, sel, ..Dialog::default() };
    d.typing = (!typed.is_empty()).then(|| typed.to_owned());
    d.picker.selector = Some("model");
    if let Some((from, to, total)) = body[end..].iter().find_map(|l| window(l)) {
        d.picker.position = sel.map(|i| (from + i, total));
        cue.options = Hidden { above: from.saturating_sub(1), below: total.saturating_sub(to) };
    }
    d.hide(cue, true);
    // Not of a model that is two of them (Orchestrator), each with a scale beside its name.
    let scale = body[end..].iter().position(|l| l.trim_start().starts_with("Effort")).map(|i| &body[end + i..]);
    if let Some((levels, at)) = scale.and_then(|rows| self::levels(rows, wide)) {
        d.picker.effort = levels.get(at).cloned();
        d.picker.efforts = levels;
    }
    Some(d)
}

fn effort(body: &[&str], wide: usize) -> Option<Dialog> {
    let (levels, sel) = levels(body, wide)?;
    let options: Vec<Opt> = levels.into_iter().map(|label| Opt { label, ..Opt::default() }).collect();
    let sel = Some(sel).filter(|&i| i < options.len());
    let picker = Picker { selector: Some("effort"), track: true, ..Picker::default() };
    Some(Dialog { kind: "effort", q: "Set Effort".into(), options, sel, picker, ..Dialog::default() })
}

#[cfg(test)]
mod tests {
    use crate::agent::Agent;
    use crate::ask::Ask;
    use crate::chat::{OpenCall, Waiting};
    use serde_json::{Value, json};

    const RULE: &str = "────────────────────────────────────────────────────────────";
    const FOOT: &str = "esc to cancel          Gemini Hydrogen · low · ⚑ 1 needs you";

    fn show(s: &str, waiting: &Waiting) -> (Value, Value) {
        crate::screen::live(Some(Agent::Agy), s, waiting, true)
    }

    fn bare(s: &str) -> (Value, Value) {
        show(s, &Waiting::default())
    }

    fn of_call(call: OpenCall) -> Waiting {
        Waiting { calls: vec![call], ..Waiting::default() }
    }

    fn asked(questions: Value) -> Waiting {
        let ask = Ask::of(Some("call"), &json!({ "questions": questions })).unwrap();
        Waiting { asks: vec![ask], ..Waiting::default() }
    }

    fn labels(d: &Value) -> Vec<&str> {
        d["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap()).collect()
    }

    /// The question of two that a low pane has no room for.
    fn release() -> Waiting {
        asked(json!([
            {"question": "The release is ready.\n\nThings to weigh:\n1. Users wait\n2. A bad one costs a day\n\nWhat should happen with it today?",
             "options": ["Ship now:\n1. tag\n2. push", "Wait - until the tests are green", "Neither"]},
            {"question": "Whom to tell?", "options": ["Nobody", "Everybody"]},
        ]))
    }

    /// Bug: without its heading and rule an approval was a panel of rows, which nothing could answer.
    #[test]
    fn an_approval_in_a_low_pane_is_one() {
        let keys = "  ↑/↓ Navigate · tab Amend · ctrl+g edit/expand command";
        let list = "Run this command?\n> 1. Yes, run command\n  2. Yes, and always allow in this conversation for commands\nthat start with 'curl -s'\n  3. No, cancel";
        let answers = [
            "Yes, run command",
            "Yes, and always allow in this conversation for commands that start with 'curl -s'",
            "No, cancel",
        ];
        let command =
            "curl -s https://example.net/a > a.txt && curl -s https://example.net/b > b.txt && wc -c a.txt b.txt";
        let waiting = of_call(OpenCall { command: Some(command.into()), ..OpenCall::default() });

        let low = format!("https://example.net/b > b.txt && wc -c a.txt b.txt\n\n{list}\n\n{keys}\n{FOOT}");
        let (d, panel) = bare(&low);
        assert_eq!((&d["kind"], &panel, labels(&d)), (&json!("approval"), &Value::Null, answers.to_vec()));
        assert_eq!((&d["q"], &d["sel"], &d["cut"]), (&json!("Run this command?"), &json!(0), &json!(true)));
        let d = show(&low, &waiting).0;
        assert_eq!((&d["detail"], &d["cut"]), (&json!(command), &Value::Null));

        // Not even its first answers.
        let lower = format!("that start with 'curl -s'\n> 3. No, cancel\n\n{keys}\n{FOOT}");
        let d = bare(&lower).0;
        assert_eq!((labels(&d), &d["more"]["above"], &d["sel"]), (vec!["No, cancel"], &json!(2), &json!(0)));
    }

    /// Bug: a part of a command, and of a file, looked like all of it, with agy's own keys in the text.
    #[test]
    fn a_request_it_cut_is_the_call_s() {
        let list = "> 1. Yes, run command\n  2. No, cancel\n\n  ↑/↓ Navigate · tab Amend";
        let s = format!(
            "Command\n{RULE}\n\nRequesting permission for:\n   cat <<EOF\n   one\n   ⋯ (28 lines hidden)\n\nshift+tab to auto-approve\n\nRun this command?\n{list}\n{FOOT}"
        );
        let d = bare(&s).0;
        assert_eq!((&d["detail"], &d["cut"]["below"]), (&json!("cat <<EOF\none"), &json!(28)), "{d}");
        let command = format!("cat <<EOF\none\n{}EOF", "more\n".repeat(27));
        let d = show(&s, &of_call(OpenCall { command: Some(command.clone()), ..OpenCall::default() })).0;
        assert_eq!((&d["detail"], &d["cut"]), (&json!(command), &Value::Null));

        let s = format!(
            "Create file\n{RULE}\n\n/w/notes.txt  +3\n   1  +  the first\n  … 2 more lines (f for full diff)\n\nAllow creation of this file?\n> 1. Yes, allow creation\n  2. No, deny creation\n\n  ↑/↓ Navigate · f full diff\n{FOOT}"
        );
        let d = bare(&s).0;
        assert_eq!(d["cut"]["below"], 2, "{d}");
        assert!(!d["detail"].as_str().unwrap().contains("full diff"), "{d}");
        let low = s.split_once("+3\n").unwrap().1;
        assert_eq!(bare(low).0["detail"], "1  +  the first");
        let write = OpenCall {
            path: Some("/w/notes.txt".into()),
            content: Some("the first\ntwo\nthree\n".into()),
            ..OpenCall::default()
        };
        let d = show(&s, &of_call(write.clone())).0;
        assert_eq!((&d["detail"], &d["cut"]), (&json!("/w/notes.txt\n+the first\n+two\n+three"), &Value::Null));
        assert_eq!(show(low, &of_call(write)).0["detail"], "/w/notes.txt\n+the first\n+two\n+three");
    }

    /// Bug: a row of a command that ends like agy's cue lost its end, and one like its hint was left out.
    #[test]
    fn any_row_can_be_of_a_command() {
        let read = |rows: &str| {
            bare(&format!(
                "Command\n{RULE}\n\nRequesting permission for:\n{rows}\n\nRun this command?\n> 1. Yes, run command\n  2. No, cancel\n\n  ↑/↓ Navigate · tab Amend\n{FOOT}"
            ))
            .0
        };
        let rows = "   echo a (f for full diff) && rm -rf ./old\n   shift+tab to see\n   ↓ 3 more";
        let d = read(rows);
        assert_eq!(d["detail"], "echo a (f for full diff) && rm -rf ./old\nshift+tab to see\n↓ 3 more", "{d}");
        assert_eq!(d["cut"], Value::Null);
    }

    /// Bug: a file's reason was a row of it, its hint a part of the question; and with one of two calls
    /// open, the text of the other one came with the path of this one.
    #[test]
    fn a_file_is_asked_about_with_its_reason_and_its_own_call() {
        let file = |under: &str| {
            format!(
                "Create file\n{RULE}\n\n/private/tmp/y.txt  +3\n  1  +  a\n{under}\n\nAllow creation of this file?\n> 1. Yes, allow creation\n  2. No, deny creation\n\n  ↑/↓ Navigate · f full diff\n{FOOT}"
            )
        };
        let d = bare(&file("  2  +  b\n  3  +  c\nReason: outside workspace")).0;
        assert_eq!(d["q"], "Reason: outside workspace\nAllow creation of this file?");
        assert_eq!(d["detail"], "/private/tmp/y.txt  +3\n  1  +  a\n  2  +  b\n  3  +  c");
        let write =
            |path: &str| OpenCall { path: Some(path.into()), content: Some("a\nb\nc\n".into()), ..OpenCall::default() };
        let cut = file("  … 2 more lines (f for full diff)\nReason: outside workspace");
        let d = show(&cut, &of_call(write("/tmp/y.txt"))).0;
        assert_eq!((&d["detail"], &d["cut"]), (&json!("/tmp/y.txt\n+a\n+b\n+c"), &Value::Null));
        let d = show(&cut, &of_call(write("/tmp/x.txt"))).0;
        assert_eq!((&d["detail"], d["cut"].is_null()), (&json!("/private/tmp/y.txt  +3\n  1  +  a"), false));

        let edit = format!(
            "Pending edit\n{RULE}\n\n/w/notes.txt  +1 -1\n  1  -  three\n  1  +  four\n\n  shift+tab to auto-approve file edits\nAccept this file edit?\n> 1. Yes, accept this change\n  2. No, reject this change\n\n  ↑/↓ Navigate · f full diff\n{FOOT}"
        );
        for s in [&*edit, edit.split_once("  1  +  four\n").unwrap().1] {
            assert_eq!(bare(s).0["q"], "Accept this file edit?");
        }
        assert_eq!(bare(&edit).0["detail"], "/w/notes.txt  +1 -1\n  1  -  three\n  1  +  four");
    }

    /// Bug: in a narrow pane its last key is cut, and the list under a command being typed was a panel
    /// over the input box.
    #[test]
    fn the_completion_of_a_command_is_no_panel() {
        for keys in
            ["↑/↓ Navigate · enter Select · tab Comple", "↑/↓ Navigate · enter Select · tab Complete", "↑/↓ Nav"]
        {
            for list in ["> /skills  List available skills", "  /model   Switch\n> /skills  List available skills"] {
                let s = format!("{RULE}\n> /s\n{RULE}\n{list}\n\n  {keys}\nesc to cance   auto · Gemini Helium · low");
                assert_eq!(bare(&s), (Value::Null, Value::Null), "{s}");
            }
        }
    }

    /// Bug: the text beside a report couldn't be written, and in a low pane its first page was an approval.
    #[test]
    fn a_report_is_a_panel_with_a_line_to_type_in() {
        let status = "                              auto · Gemini Helium · low";
        let page = |text: &str| {
            format!(
                "{RULE}\n>\n{RULE}\nReview Submission Data  (or later)\n\nFeedback: Code doesn't work\n\nAdditional Details (optional):\n{text}\n ctrl+s Submit Feedback   esc Back\n\n{status}"
            )
        };
        for (text, typed) in [("", ""), ("abc\n", "abc"), ("abc\nd: e\n", "abc\nd: e")] {
            let p = bare(&page(text)).1;
            assert_eq!(
                (&p["typing"]["text"], &p["hint"]),
                (&json!(typed), &json!("ctrl+s Submit Feedback   esc Back")),
                "{p}"
            );
        }
        let first = format!(
            "What went wrong? Select a category to assist your report:\n\n> 1. Code doesn't work\n  2. Other\n\n  esc Cancel · 1-6 Select & Continue · enter Continue\n\n{status}"
        );
        for s in [first.clone(), format!("{RULE}\n>\n{RULE}\nSubmit Feedback\n\n{first}")] {
            let (d, p) = bare(&s);
            assert_eq!(d, Value::Null, "{s}");
            assert_eq!(p["lines"][p["sel"].as_u64().unwrap() as usize], "> 1. Code doesn't work");
        }
        // The cursor of /skills is another one, and in a low pane it is out of view.
        let skills = |rows: &str| bare(&format!("{RULE}\n>\n{RULE}\nSkills\n8 skills\n\nCreate new skills\n{rows}")).1;
        let p = skills(&format!(
            "  one: a · built-in\n› two: b · built-in\n\nKeyboard: ↑/↓ Navigate  enter View  esc Cancel\n\n{status}"
        ));
        assert_eq!(p["lines"][p["sel"].as_u64().unwrap() as usize], "› two: b · built-in", "{p}");
        let p = skills("  Workspace: /w/.agents/skills/{skill_name}/SKILL.md");
        assert_eq!((p.get("sel"), &p["cut"]), (Some(&Value::Null), &json!(true)), "{p}");
    }

    /// Bug: beside a long name "(current)" was a part of it, and the pane's edge cut the last level.
    #[test]
    fn a_narrow_model_list_keeps_its_names_and_levels() {
        let rule = "─".repeat(42);
        let read = |levels: &str| {
            let s = format!(
                "{rule}\n>\n{rule}\nSwitch Model\n\n  Search:\n          ────────────────────\n\n  Gemini Neon\n> Gemini Helium Preview (current)\n\n  Effort  ◂     ◉────────○────────○───────\n               {levels}\n\nKeyboard: ↑/↓ Navigate  ←/→ Effort\n  enter Select  esc Go Back\n\n                auto · Gemini Helium · low"
            );
            bare(&s).0
        };
        let d = read("low    medium    high     x");
        assert_eq!(
            (labels(&d), &d["options"][1]["checked"]),
            (vec!["Gemini Neon", "Gemini Helium Preview"], &json!(true))
        );
        assert_eq!((&d["efforts"], &d["effort"]), (&json!(["low", "medium", "high", "xhigh"]), &json!("low")));
    }

    /// Bug: its first page with nothing over the two rows ended the reader.
    #[test]
    fn a_first_page_with_no_text_is_no_crash() {
        for s in
            ["> Yes, I trust this folder\n  No, exit", "Accessing workspace:\n> Yes, I trust this folder\n  No, exit"]
        {
            bare(&format!("{s}\n\n  ↑/↓ Navigate · enter Confirm"));
        }
    }

    /// Bug: only "Skip" told a question from an approval, and the line for an own answer has "Back".
    #[test]
    fn an_own_answer_in_a_low_pane_can_be_sent() {
        let s = format!(
            "Which steps should the job run?\n\n> 5. Write-in...\n\n  Your answer:\n  the first\n\n  enter Submit · esc Back\n{FOOT}"
        );
        let d = bare(&s).0;
        assert_eq!(
            (&d["kind"], &d["typing"]["text"], &d["more"]["above"]),
            (&json!("question"), &json!("the first"), &json!(4))
        );
        assert_eq!((&d["options"][0]["role"], &d["sel"]), (&json!("other"), &json!(0)));

        let s = format!("  Your answer:\n  the first\n\n  enter Submit · esc Back\n{FOOT}");
        assert_eq!(bare(&s).0["typing"]["text"], "the first");
        let steps = asked(json!([{"question": "Which steps?", "options": ["Lint", "Test"]}]));
        let d = show(&s, &steps).0;
        assert_eq!((&d["q"], labels(&d)), (&json!("Which steps?"), vec!["Lint", "Test", "Write-in..."]));
    }

    /// Bug: a question taller than the pane lost its pages, and the lines of an option were options.
    #[test]
    fn a_question_taller_than_the_pane_is_the_call_s() {
        let keys = "  ↑/↓ Navigate · → Next · enter Select · esc Skip";
        let s = format!(
            "2. A bad one costs a day\n\nWhat should happen with it today?\n\n> 1. Ship now:\n\n{keys}\n{FOOT}"
        );
        let d = show(&s, &release()).0;
        assert_eq!(d["page"], json!({"at": 0, "total": 2}));
        assert_eq!((labels(&d), &d["cut"]), (vec!["Ship now:", "Wait", "Neither", "Write-in..."], &Value::Null), "{d}");
        assert!(d["q"].as_str().unwrap().starts_with("The release is ready."), "{d}");
        let d = bare(&s).0;
        assert_eq!((labels(&d), &d["cut"]), (vec!["Ship now:"], &json!(true)));
        assert_ne!(d["more"]["below"], 0);

        let whole = format!(
            "Question\n{RULE}\n\nQuestion 1/2: The release is ready.\n\nThings to weigh:\n1. Users wait\n2. A bad one costs a day\n\nWhat should happen with it today?\n\n  1. Ship now:\n  1. tag\n  2. push\n> 2. Wait - until the tests are green\n  3. Neither\n  4. Write-in...\n\n{keys}\n{FOOT}"
        );
        for waiting in [release(), Waiting::default()] {
            let d = show(&whole, &waiting).0;
            assert_eq!(
                (labels(&d), &d["sel"]),
                (vec!["Ship now:", "Wait", "Neither", "Write-in..."], &json!(1)),
                "{d}"
            );
        }
        // The answer to another question of the call is not this one's.
        let second = whole.replace("1/2: The release is ready.", "2/2: Something else").replace("Neither", "Both");
        assert!(show(&second, &release()).0["q"].as_str().unwrap().starts_with("Something else"));
    }

    /// Bug: its first word had no room beside "Question 1/1:", which became a part of the question.
    #[test]
    fn a_question_under_its_number_is_without_it() {
        let s = format!(
            "Question\n{RULE}\n\nQuestion 1/1:\n這個功能應該怎麼處理？\n\n> 1. 保留\n  2. Write-in...\n\n  ↑/↓ Navigate · enter Select · esc Skip\n{FOOT}"
        );
        let d = bare(&s).0;
        assert_eq!((&d["q"], &d["page"]), (&json!("這個功能應該怎麼處理？"), &Value::Null));
    }

    #[test]
    fn a_low_model_list_says_where_it_is() {
        let s = "  Search:\n          ────────────────────\n\n> Gemini Neon\n\n  Effort  ◂  ●━━━━◉────○  ▸\n            low medium high\n  [3-3 of 7 items]\n\nKeyboard: ↑/↓ Navigate  ←/→ Effort  enter Select  esc Go Back\n\n                    auto · Gemini Hydrogen · low";
        let d = bare(s).0;
        assert_eq!(
            (&d["kind"], labels(&d), &d["position"], &d["total"]),
            (&json!("model"), vec!["Gemini Neon"], &json!(3), &json!(7))
        );
        assert_eq!((&d["above"], &d["below"], &d["effort"]), (&json!(true), &json!(true), &json!("medium")));
        // With no scale under it.
        let s = "Switch Model\n\n  Search:\n          ────────────────────\n\n> Orchestrator\n  [5-5 of 7 items]\n\nKeyboard: ↑/↓ Navigate  enter Select  esc Go Back\n\n                    auto · Gemini Hydrogen · low";
        let d = bare(s).0;
        assert_eq!((labels(&d), &d["position"]), (vec!["Orchestrator"], &json!(5)), "{d}");
    }

    /// Bug: the status line and the keys were rows of the panel.
    #[test]
    fn a_panel_is_without_its_keys_and_the_status_line() {
        let status = "                    auto · Gemini Hydrogen · low";
        let diff = format!(
            " Diff  All Changes  Per Turn\n\n   no changes in /w\n\n   ←/→ switch view · esc dismiss\n{status}"
        );
        let hooks = format!(
            "{RULE}\n>\n{RULE}\n Hooks\n   5 hook types\n\n > Stop   When it exits\n\n   ↑/↓ Navigate · enter Select\n{status}"
        );
        for (s, hint) in [(diff, "←/→ switch view · esc dismiss"), (hooks, "↑/↓ Navigate · enter Select")] {
            let (d, panel) = bare(&s);
            assert_eq!((&d, &panel["hint"]), (&Value::Null, &json!(hint)));
            let rows = panel["lines"].to_string();
            assert!(
                !rows.contains("Gemini") && !rows.contains("esc dismiss") && !rows.contains("enter Select"),
                "{rows}"
            );
        }
    }

    /// Bug: the survey came with the conversation over it.
    #[test]
    fn a_survey_is_its_own_rows() {
        let s = format!(
            "{RULE}\n> Run this\n\n● Bash(curl -s x)\n\n How's the CLI experience so far?\n [1] Good  [2] Fine  [3] Bad  [0] Skip\n\n? for shortcuts      auto · Gemini Hydrogen · low"
        );
        let lines = bare(&s).1["lines"].clone();
        assert_eq!(lines, json!(["How's the CLI experience so far?", "[1] Good  [2] Fine  [3] Bad  [0] Skip"]));
    }

    #[test]
    fn a_panel_with_a_line_to_type_in_says_what_is_in_it() {
        let on = |rows: &str| {
            format!(
                "{RULE}\n>\n{RULE}\n{rows}\n\nKeyboard: ↑/↓ Navigate  enter Select  esc Close\n\n                    auto · Gemini Hydrogen · low"
            )
        };
        let rule =
            |text: &str| on(&format!("Add Rule\n\nEnter a permission rule:\n\n{text}\n\nFormat: action(target)"));
        let cases = [
            (rule("command(ls)"), json!("command(ls)")),
            (rule(""), json!("")),
            (on("  Projects\n  Type to search projects...\n> + New project..."), json!("")),
            (on("  Plugins\n  Search: sw   (enter to search)\n> swarm"), json!("sw")),
            (on("Rewind Conversation\n\n> (current)"), Value::Null),
        ];
        for (s, text) in cases {
            assert_eq!(bare(&s).1["typing"]["text"], text, "{s}");
        }
    }

    /// Bug: agy is "blocked" after every plan, and the old conversation became a panel over a free box.
    #[test]
    fn a_free_input_box_is_nothing_unless_a_question_was_not_drawn() {
        let plan = format!(
            "  I have created plan.md. Reply to approve.\n{RULE}\n>\n{RULE}\n? for shortcuts      plan · Gemini Hydrogen · low"
        );
        assert_eq!(bare(&plan), (Value::Null, Value::Null));
        let held = plan.replace("low", "low · ⚑ 1 needs you");
        let ship = asked(json!([{"question": "When do we ship?", "options": ["Now", "Later"]}]));
        let d = show(&held, &ship).0;
        assert!(d["stuck"].is_string() && d["q"].as_str().unwrap().starts_with("When do we ship?"), "{d}");
    }

    /// A message in the conversation is under a shorter rule, and any CLI's screen may be quoted there.
    #[test]
    fn a_rule_in_the_conversation_is_not_an_input_box() {
        let list = "Run this command?\n> 1. Yes, run command\n  2. No, cancel\n\n  ↑/↓ Navigate · tab Amend";
        let short = "─".repeat(50);
        let s = format!("{short}\n> run ls\n\nCommand\n{RULE}\n\nRequesting permission for:\n   ls\n\n{list}\n{FOOT}");
        let d = bare(&s).0;
        assert_eq!((&d["kind"], &d["detail"]), (&json!("approval"), &json!("ls")));
        bare(&format!("● Claude shows\n  it so:\n──────── ↑ 3 more ────────\n> 1. a\n{FOOT}"));
    }
}
