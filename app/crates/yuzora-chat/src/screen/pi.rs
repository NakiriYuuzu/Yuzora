//! pi's dialogs: its own selector, input and editor, its pickers, and the question tools its
//! extensions add, each with a look of its own. They are drawn between the two rules of its input
//! box, or (questions.ts) in a heavy box in its place. A pane too low for one shows its first rows
//! over pi's footer; in pi's scrollback its last ones.

use super::dialog::*;
use super::{Shown, counter, full_rule, last_block, scrolled};
use crate::ask::{Ask, Question, split_label};
use crate::chat::Waiting;

const OTHER: &str = "Type something.";
/// pstack's own rows, and what it writes behind a question with several answers.
const WRITTEN: &str = "Other (type an answer)";
const SEVERAL: &str = "(one at a time; Done when finished)";
const ELSE: &str = "Something else";
const EDIT: &str = "edit custom response";
const LOW: &str = "The terminal is too low to show the choices. Make its pane taller.";
const PREFILLED: &str = "pi put text in its editor to change. Edit it in the terminal.";

pub(super) fn read(lines: &[&str], waiting: &Waiting) -> Shown {
    if let Some(shown) = boxed(lines, waiting).or_else(|| overlay(lines)) {
        return shown;
    }
    let foot = footer(lines);
    let rules: Vec<usize> = (0..foot).filter(|&i| rule(lines[i])).collect();
    let Some(&last) = rules.last() else {
        if bare(lines, foot) {
            return Shown::Nothing;
        }
        // The rule went up out of the pane: only a call can say that all of this is the question.
        let room = lines.iter().map(|l| width(l)).max().unwrap_or(0);
        let area = Area { body: &lines[..foot], room, top: false, end: false };
        return match area.read(waiting) {
            Shown::Asked(d) if d.cut.is_none() => Shown::Asked(d),
            _ => {
                let hint = lines[last_block(lines)..].join(" ").trim().to_owned();
                unread(Shown::panel(lines, &hint), waiting)
            }
        };
    };
    let (under, room) = (&lines[last + 1..], width(lines[last]));
    let over = rules.len().checked_sub(2).map(|i| rules[i]);
    // In a low pane its review has no rule over its answers.
    let answers = under.iter().position(|l| l.trim_start_matches(['❯', ' ']) == "1. Submit answers");
    let (page, own) = match answers.filter(|_| tabs(under).0.is_some()) {
        Some(at) => under.split_at(at),
        None => (&lines[over.map_or(0, |i| i + 1)..last], under),
    };
    if let Some(shown) = rpiv(page, own, room, waiting) {
        return shown;
    }
    if let Some(shown) = titled(lines, &rules, foot).or_else(|| editor(lines, &rules, foot)) {
        return shown;
    }
    let below = &lines[last + 1..foot];
    let area = if opens(below, over.is_none(), waiting) {
        Area { body: below, room, top: true, end: false }
    } else {
        Area { body: &lines[over.map_or(0, |i| i + 1)..last], room, top: over.is_some(), end: true }
    };
    area.read(waiting)
}

/// The rows of pi's input box. Its dialogs have the same two rules, so it is there when no reader finds
/// one; a pane too low for its lower rule has one row over the box.
pub(super) fn composer(lines: &[&str]) -> Option<(usize, usize)> {
    if !matches!(read(lines, &Waiting::default()), Shown::Nothing) {
        return None;
    }
    let foot = footer(lines);
    let rules: Vec<usize> = (0..foot).filter(|&i| rule(lines[i])).collect();
    match rules[..] {
        [.., last] if scrolled(lines[last]) == Some('↑') => Some((last + 1, foot)),
        [.., top, end] => (top + 1 < end).then_some((top + 1, end)),
        [top] => (top < 2 && !trimmed(&lines[top + 1..foot]).is_empty()).then_some((top + 1, foot)),
        [] => bare(lines, foot).then_some((1, foot)),
    }
}

/// Whether a pane has room for neither rule of the input box. What else pi writes starts further in.
fn bare(lines: &[&str], foot: usize) -> bool {
    foot < lines.len()
        && lines.len() < 8
        && lines[..foot].get(1).is_some_and(|l| !l.starts_with(' ') && !l.is_empty())
        && !lines[..foot].contains(&">")
}

/// A rule of pi's own, which it writes in while it works: "── ⠋ Working ───".
fn rule(l: &str) -> bool {
    full_rule(l) || l.starts_with("──") && l.ends_with('─')
}

/// What no grammar reads: with something open in the transcript it may be about that.
fn unread(shown: Shown, waiting: &Waiting) -> Shown {
    if waiting.asks.is_empty() && waiting.calls.is_empty() { shown } else { shown.asks() }
}

/// The rows a dialog has: those between two rules, or as many as the pane has room for.
struct Area<'a> {
    body: &'a [&'a str],
    room: usize,
    /// Whether the screen has its first row, and its last.
    top: bool,
    end: bool,
}

impl Area<'_> {
    fn read(&self, waiting: &Waiting) -> Shown {
        let asked = |mut d: Dialog| {
            // Its cursor is under the pane's edge, and so is an unknown number of rows.
            if d.sel.is_none() && d.typing.is_none() && d.more.is_some() {
                d.stuck = Some(LOW);
            }
            Shown::asked(d)
        };
        let body = trimmed(self.body);
        let foot = last_block(body);
        let hint = join(&body[foot..]);
        // Between the rules it can be a draft that only ends like a dialog.
        let own = !self.end
            || body[..foot].iter().any(|l| marked(l) || numbered(l, 0).is_some() || searching(l).is_some())
            || body.iter().all(|l| l.is_empty() || depth(l) > 0)
            || tabs(body).0.is_some();
        if own && (leaves(&hint) || body[foot..].iter().any(|l| leaves(l))) {
            let (shown, keys) = (&body[..foot], hint.to_lowercase());
            let has = |list: &[&str]| list.iter().any(|k| keys.contains(k));
            let dialog = if has(&["enter submit"]) {
                self.input(shown, waiting)
            } else if has(&["to set as default"]) {
                picker(shown, self.room, false)
            } else if has(&["•", "enter to submit"]) {
                self.tabbed(shown, waiting)
            } else if has(&["enter select", "enter save", "enter to confirm"]) {
                self.select(shown, &keys, waiting)
            } else {
                None
            };
            return dialog.map_or_else(|| unread(listing(shown, &hint), waiting), asked);
        }
        if !self.end {
            let known =
                |d: &Dialog| ["Thinking Level", "Only showing models", "Scope: "].iter().any(|t| d.q.starts_with(t));
            let dialog = self
                .gate(body, waiting)
                .or_else(|| picker(body, self.room, true).filter(known))
                .or_else(|| self.tabbed(body, waiting))
                .or_else(|| self.select(body, "", waiting))
                .or_else(|| self.input(body, waiting))
                .or_else(|| self.words(body, waiting));
            return dialog.map_or_else(|| unread(listing(body, ""), waiting), asked);
        }
        let list = body.last().is_some_and(|l| l.starts_with("  (") && counter(l).is_some())
            || body.iter().find(|l| !l.is_empty()).is_some_and(|l| sessions(l))
            || tabs(body).0.is_some();
        if list { unread(listing(body, ""), waiting) } else { Shown::Nothing }
    }

    /// What a list asks to allow, in a pane too low for its cursor: its title, and rows only one open call
    /// has.
    fn gate(&self, body: &[&str], waiting: &Waiting) -> Option<Dialog> {
        if body.iter().any(|l| marked(l)) {
            return None;
        }
        let text = outdent(body);
        let blocks: Vec<&[String]> = text.split(|l| l.is_empty()).filter(|b| !b.is_empty()).collect();
        // As much of it as is the call's; under that is what it asks, then its first choices.
        let of_call = |n: &usize| {
            let rows: Vec<&str> = blocks[1..*n].iter().flat_map(|b| b.iter().map(String::as_str)).collect();
            waiting.request(&rows).is_some()
        };
        let n = (2..=blocks.len()).rev().find(of_call)?;
        let mut d = Dialog { kind: "approval", cut: Some(Cut::Unknown), ..Dialog::default() };
        let asks = blocks.get(n).filter(|b| b[b.len() - 1].ends_with('?'));
        self.about(&mut d, blocks[0], &blocks[1..n], asks.copied());
        d.request(waiting);
        d.options = blocks[n + usize::from(asks.is_some())..]
            .concat()
            .iter()
            .filter(|l| depth(l) == 2)
            .map(|l| Opt { label: l.trim().to_owned(), ..Opt::default() })
            .collect();
        d.more = Some(Hidden { above: 0, below: SOME });
        Some(d)
    }

    /// The title of a request, what it is about, and what it asks.
    fn about(&self, d: &mut Dialog, title: &[String], blocks: &[&[String]], asks: Option<&[String]>) {
        let room = self.room.saturating_sub(2);
        d.header = title.join(" ").trim_start_matches(['⚠', '\u{fe0f}', ' ']).trim_end_matches(':').to_owned();
        d.q = asks.map_or_else(String::new, |b| unwrap(b, room, 0));
        let text = |b: &&[String]| unwrap(&outdent(&b.iter().map(String::as_str).collect::<Vec<_>>()), room, 0);
        d.detail = blocks.iter().map(text).collect::<Vec<_>>().join("\n\n");
    }

    /// ctx.ui.select: a list under a question. pstack asks its questions one after another with it.
    fn select(&self, body: &[&str], keys: &str, waiting: &Waiting) -> Option<Dialog> {
        let arrow = body.iter().rposition(|l| l.trim_start().starts_with('→'));
        let first = last_block(&body[..arrow.unwrap_or(body.len())]);
        // The cursor can be under the pane's edge. The rows are a list all the same when a call has the question.
        if arrow.is_none()
            && (self.end || depth(body.get(first)?) != 3 || recalled(&body[..first], waiting, |_| true).is_none())
        {
            return None;
        }
        if !self.end
            && body[..first]
                .iter()
                .find(|l| !l.is_empty())
                .is_none_or(|l| searching(l).is_some() || *l == "Model Configuration")
        {
            return None;
        }
        let at = arrow.unwrap_or(first);
        let end = body[at..].iter().position(|l| l.is_empty() || counter(l).is_some()).map_or(body.len(), |i| at + i);
        let left = if arrow.is_some() { depth(body[at]) } else { 1 };
        let bare = |l: &str| l.trim_start().trim_start_matches('→').trim_start().chars().count();
        let mark = |l: &str| tail(l, l.chars().count() - bare(l)).starts_with("✓ ");
        let ticks = body[first..end].iter().any(|l| mark(l));
        // The current one has its mark in a column of its own.
        let col = if ticks { left + 4 } else { body[at].chars().count() - bare(body[at]) };
        let start = |l: &str| {
            let cur = l.trim_start().starts_with('→');
            (cur || depth(l) == col || mark(l)).then_some(Start { cur, num: None, col })
        };
        let own = keys.is_empty() || keys.contains("navigate");
        let (mut options, sel) = if own {
            let (mut rows, mut sel): (Vec<Vec<&str>>, _) = (Vec::new(), None);
            for l in &body[first..end] {
                match start(l) {
                    Some(s) => {
                        if s.cur {
                            sel = Some(rows.len());
                        }
                        rows.push(vec![tail(l, col)]);
                    }
                    None => rows.last_mut()?.push(l),
                }
            }
            (rows.iter().map(|r| Opt { label: join(r), ..Opt::default() }).collect(), sel)
        } else {
            listed(&body[first..end], start)
        };
        let starts = body[first..end].iter().filter(|l| !l.is_empty() && start(l).is_some());
        for (o, l) in options.iter_mut().zip(starts) {
            o.checked = mark(l).then_some(true);
        }
        let search = body[..first].iter().rposition(|l| searching(l).is_some());
        let head = &body[..search.unwrap_or(first)];
        let text = outdent(head);
        let room = self.room.saturating_sub(1 + left);
        let mut d = Dialog { kind: "question", sel, q: unwrap(&text, room, 0), ..Dialog::default() };
        // Under the last row that shows there may be more, until the keys or a counter say otherwise.
        let cut = !self.end && keys.is_empty() && end == body.len();
        d.hide(if cut { MORE } else { Cue::default() }, self.top);
        let pstack = options.iter().any(|o| o.label == WRITTEN);
        let numbers = options.iter().all(|o| crate::parse::strip_number(&o.label) != o.label);
        if pstack || cut && own && (numbers || recalled(head, waiting, |_| true).is_some()) {
            d.options = options;
            one_by_one(&mut d, head, waiting);
            return Some(d);
        }
        if let Some(i) = search {
            for o in &mut options {
                let said = split_label(&o.label);
                (o.label, o.desc) = (said.label, said.desc);
            }
            d.picker.note = searching(body[i]).filter(|s| !s.is_empty()).map(|s| format!("Search: {s}"));
        }
        let position = body.get(end).and_then(|l| counter(l));
        if let Some((pos, total)) = position {
            let above = pos.saturating_sub(sel? + 1);
            let hidden = Hidden { above, below: total.saturating_sub(above + options.len()) };
            (d.picker.position, d.more) = (Some((pos, total)), Some(hidden));
            (d.picker.above, d.picker.below) = (hidden.above > 0, hidden.below > 0);
        }
        d.options = options;
        if ["Yes", "No"].iter().eq(d.options.iter().map(|o| &o.label)) {
            d.more = None;
        }
        let names: Vec<&str> = d.options.iter().map(|o| o.label.as_str()).collect();
        let menu = position.is_some()
            || search.is_some()
            || !(keys.is_empty() || own && keys.contains("enter select"))
            || text.first().is_some_and(|l| l == "Project trust");
        // While a call waits, a list nothing else explains is about that call.
        let of_call = || !waiting.calls.is_empty() && recalled(head, waiting, |_| true).is_none();
        if names == ["Yes", "No"] || cut && names == ["Yes"] || !menu && of_call() {
            d.kind = "approval";
            let blocks: Vec<&[String]> = text.split(|l| l.is_empty()).filter(|b| !b.is_empty()).collect();
            match blocks[..] {
                [title, ref about @ .., asks] if asks[asks.len() - 1].ends_with('?') => {
                    self.about(&mut d, title, about, Some(asks));
                }
                _ if text.len() > 1 => (d.q, d.detail) = (text[0].clone(), unwrap(&text[1..], room, 0)),
                _ => {}
            }
            d.request(waiting);
        } else if menu {
            d.kind = "menu";
            if text.len() > 1 {
                (d.header, d.q) = (text[0].clone(), unwrap(&text[1..], room, 0));
            }
        }
        Some(d)
    }

    /// The question of a list the pane has no room for.
    fn words(&self, body: &[&str], waiting: &Waiting) -> Option<Dialog> {
        recalled(body, waiting, |_| true)?;
        // Its own answer goes to a line under the same rows.
        let mut d = Dialog { kind: "question", blind: true, ..Dialog::default() };
        one_by_one(&mut d, body, waiting);
        (!d.options.is_empty()).then_some(d)
    }

    /// ctx.ui.input.
    fn input(&self, body: &[&str], waiting: &Waiting) -> Option<Dialog> {
        let at = body.iter().rposition(|l| l.starts_with('>'))?;
        let text = outdent(&body[..at]);
        if text.is_empty() || body[..at].iter().any(|l| !l.is_empty() && depth(l) == 0) {
            return None;
        }
        let q = unwrap(&text, self.room.saturating_sub(2), 0);
        let typing = Some(tail(body[at], 2).to_owned());
        let mut d = Dialog { form: Form::Input, kind: "question", q, typing, ..Dialog::default() };
        d.hide(Cue::default(), self.top);
        recall(&mut d, &body[..at], waiting, |_| true);
        if let Some(Told { q, .. }) = d.told(waiting) {
            (d.q, d.header, d.cut) = (q.q.clone(), q.header.clone(), None);
        }
        Some(d)
    }

    /// questionnaire.ts. It cuts its rows at the pane's edge.
    fn tabbed(&self, body: &[&str], waiting: &Waiting) -> Option<Dialog> {
        let (page, body) = tabs(body);
        if let Some(page) = &page
            && let Some(at) = body.iter().position(|l| l.trim() == "Ready to submit")
        {
            let rows = body[at + 1..].iter().map(|l| l.trim());
            let rows: Vec<&str> = rows.filter(|l| !l.is_empty() && !l.starts_with("Press Enter")).collect();
            let mut d = review(page.clone(), rows.join("\n"), Some(0), Form::Tabbed, waiting);
            d.q = "Ready to submit".into();
            // It ignores Enter until each has its answer, and this row has those its tabs have no room for.
            let left = rows.iter().find_map(|l| l.strip_prefix("Unanswered: ")).unwrap_or("");
            let open = |label: &str| left.split(", ").any(|l| !l.is_empty() && label.starts_with(l));
            for (label, done) in d.page.iter_mut().flat_map(|p| &mut p.tabs[..p.at]) {
                *done = !open(label);
            }
            return Some(d);
        }
        // What is typed is under its own title.
        let own = body.iter().position(|l| l.trim() == "Your answer:");
        let list = &body[..own.unwrap_or(body.len())];
        let first = list_at(list);
        let head = &list[..first.unwrap_or(list.len())];
        // pstack has an empty row over its question, and this none.
        if first.is_none()
            && (page.is_none() && list.first().is_none_or(|l| l.is_empty())
                || recalled(head, waiting, |_| true).is_none())
        {
            return None;
        }
        let mut d = Dialog { form: Form::Tabbed, kind: "question", page, ..Dialog::default() };
        d.q = unwrap(&outdent(head), self.room.saturating_sub(1), 0);
        let end = head.len() + list[head.len()..].iter().position(|l| l.is_empty()).unwrap_or(list.len() - head.len());
        (d.options, d.sel, _) = numbered_rows(&list[head.len()..end]);
        let fits = recall(&mut d, head, waiting, |_| true);
        // The mark of an open line, which can be under the edge.
        let marked_open = d.options.last().is_some_and(|o| o.label.ends_with(" ✎"));
        if let Some(o) = d.options.last_mut()
            && (o.label.trim_end_matches(" ✎") == OTHER || past(&fits, o.num))
        {
            o.label = OTHER.into();
            o.role = Some("other");
        }
        if let Some(at) = own {
            let written = body[at + 1..].iter().filter(|l| !super::is_rule(l)).map(|l| l.trim());
            d.typing = Some(written.collect::<Vec<_>>().join("\n").trim().to_owned());
        } else if marked_open {
            d.typing = Some(String::new());
        }
        d.blind = !self.end && own.is_none_or(|at| body.len() < at + 3);
        let whole = self.end || own.is_some() || d.options.iter().any(|o| o.role.is_some());
        d.hide(if whole { Cue::default() } else { MORE }, self.top);
        if !told(&mut d, None, "Submit", waiting)
            && let Some(first) = first
        {
            d.doubt(list, first, 0);
        }
        Some(d)
    }
}

/// Answers may follow under the last row that shows.
const MORE: Cue = Cue { lines: Hidden { above: 0, below: 0 }, options: Hidden { above: 0, below: SOME }, others: 0 };

fn trimmed<'a, 'b>(rows: &'a [&'b str]) -> &'a [&'b str] {
    &rows[..rows.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1)]
}

/// Where pi's footer starts: the folder, or what an extension put in that row, over the row of the
/// context. The screen's end when there is none.
fn footer(lines: &[&str]) -> usize {
    let n = lines.len();
    let last = |fit: &dyn Fn(&str) -> bool| (n.saturating_sub(3)..n).rev().find(|&i| fit(lines[i]));
    let folder = |l: &str| l.starts_with(['/', '~']) || l.get(1..3) == Some(":\\") || l.contains(" · Session ");
    last(&folder).or_else(|| last(&|l| l.contains("%/"))).unwrap_or(n)
}

/// Whether the rows between a rule and the footer are a dialog the pane is too low for. Under the
/// input box, which has a rule over it too, there are the commands it completes, and what extensions
/// put there.
fn opens(below: &[&str], alone: bool, waiting: &Waiting) -> bool {
    let (page, below) = tabs(below);
    let Some(first) = below.first() else { return page.is_some() };
    if first.trim_start().starts_with('→') || first.starts_with("  ") {
        return false;
    }
    let arrow = |l: &&str| l.strip_prefix(' ').unwrap_or(l).starts_with("→ ") || numbered(l, 0).is_some_and(|n| n.0);
    let text = || recalled(below, waiting, |_| true).is_some() && letters(&below.concat()).chars().count() >= 12;
    let own = first.is_empty()
        || first.starts_with(' ')
        || searching(first).is_some_and(|t| t.is_empty() || below.iter().any(|l| marked(l)));
    page.is_some()
        || alone && own
        || !alone && below.iter().any(|l| arrow(l) || searching(l).is_some() || leaves(l))
        || !alone && below.iter().any(|l| sessions(l))
        || text()
}

/// The row its cursor is on.
fn marked(l: &str) -> bool {
    depth(l) < 3 && ["→ ", "› ", "❯ "].iter().any(|m| l.trim_start().starts_with(m))
}

/// Whether a row is a dialog's keys, not a draft: two or more, each with what it does.
fn leaves(row: &str) -> bool {
    if marked(row) {
        return false;
    }
    let key = |k: &str| {
        ["enter", "esc", "escape", "tab", "space"].contains(&k)
            || ["ctrl+", "shift+", "option+", "alt+"].iter().any(|m| k.starts_with(m))
            || !k.is_empty() && k.chars().all(|c| "↑↓←→⇆".contains(c))
    };
    let does = |p: &str| {
        let p = p.strip_prefix("press ").unwrap_or(p);
        p.starts_with("type to ") || p.split_once(' ').is_some_and(|(keys, _)| keys.split('/').all(key))
    };
    let row = row.trim().to_lowercase().replace(" • ", " · ").replace("  ", " · ");
    if row.starts_with("press ") && row.contains(" or esc to ") {
        return true;
    }
    let parts: Vec<&str> = row.split(" · ").map(str::trim).filter(|p| !p.is_empty()).collect();
    // The last may be cut at the edge, or be something else.
    parts.len() > 1 && parts[..parts.len() - 1].iter().all(|p| does(p))
}

/// The title of the session picker, which its scope and order are written over in a narrow pane.
fn sessions(l: &str) -> bool {
    l.starts_with("Resume Session (") || l.contains("Current Folder | ") && l.contains("Sort: ")
}

/// What is in the search row of a list, "" for an empty one.
fn searching(l: &str) -> Option<&str> {
    let text = l.strip_prefix('>').filter(|t| t.is_empty() || t.starts_with(' ') && numbered(l, 0).is_none());
    text.or_else(|| l.trim_start().strip_prefix("Type to search:")).map(str::trim).or_else(|| {
        let text = l.trim_start().strip_prefix("Search:")?.trim();
        Some(if text == "(type to filter)" { "" } else { text })
    })
}

/// A list no grammar reads: its search row is the panel's line to type in.
fn listing(rows: &[&str], hint: &str) -> Shown {
    let mut rows = rows.to_vec();
    let mut hint = hint.to_owned();
    if let Some(at) = rows.iter().position(|l| sessions(l)) {
        // Its keys are under its title.
        let end = rows[at..].iter().position(|l| l.is_empty()).map_or(rows.len(), |i| at + i);
        hint = rows.drain(at + 1..end).map(str::trim).collect::<Vec<_>>().join(" · ");
    }
    let search =
        rows.iter().position(|l| searching(l).is_some()).filter(|_| rows.iter().filter(|l| !l.is_empty()).count() > 1);
    let shown = match search {
        Some(at) => {
            let text = searching(rows.remove(at)).unwrap_or("");
            Shown::panel(&rows, &hint).typing(text)
        }
        None => Shown::panel(&rows, &hint),
    };
    shown.cursor(marked)
}

/// The session tree and the fork list: their title is over the rule their rows are under.
fn titled(lines: &[&str], rules: &[usize], foot: usize) -> Option<Shown> {
    let at = (0..foot).rev().find(|&i| matches!(lines[i].trim(), "Session Tree" | "Fork from Message"))?;
    let mut under = rules.iter().copied().filter(|&r| r > at);
    // A pane too low for the rule under the list has no room for its cursor either, or for the list.
    let (list, end) = match (under.next(), under.next()) {
        (Some(list), end) if (2..=7).contains(&(list - at)) => (list, end),
        (None, _) if at > 0 && rules.last() == Some(&(at - 1)) => (foot, None),
        _ => return None,
    };
    let body = trimmed(lines.get(list + 1..end.unwrap_or(foot)).unwrap_or(&[]));
    let listed = |l: &&str| l.starts_with("› ") || l.starts_with("  (") && counter(l).is_some();
    if under.next().is_some() || end.is_some() && !body.iter().any(listed) {
        return None;
    }
    let (keys, head): (Vec<&str>, Vec<&str>) = lines[at..list].iter().partition(|l| l.contains(" · "));
    let hint = keys.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" · ");
    Some(listing(&[&head[..], &[""], body].concat(), &hint))
}

/// ctx.ui.editor: the input box's rules around its text, and its own over and under it.
fn editor(lines: &[&str], rules: &[usize], foot: usize) -> Option<Shown> {
    let title = |a: usize, b: usize| {
        let rows = &lines[a + 1..b];
        let framed = rows.len() > 2 && rows[0].is_empty() && rows[rows.len() - 1].is_empty();
        let text = trimmed(&rows[framed.into()..]);
        (framed
            && !text.is_empty()
            && text.iter().all(|l| depth(l) == 1 || l.is_empty())
            && !leaves(text[text.len() - 1]))
        .then(|| text.iter().map(|l| l.trim()).collect::<Vec<_>>().join("\n"))
    };
    let submits = |from: usize| join(&lines[from + 1..foot]).to_lowercase().contains("enter submit");
    let (q, text) = match *rules {
        [.., a, b, c, d] if submits(c) && trimmed(&lines[d + 1..foot]).is_empty() => (title(a, b)?, &lines[b + 1..c]),
        [.., a, b, c] if submits(c) => (title(a, b)?, &lines[b + 1..c]),
        [.., a, b] if !trimmed(&lines[b + 1..foot]).is_empty() => (title(a, b)?, &lines[b + 1..foot]),
        // The input box has one row over it in a pane this low.
        // No room for its keys, and for one row of the footer only.
        [.., a, b, c] if trimmed(&lines[c + 1..foot]).is_empty() && (c + 1 < foot || foot + 1 == lines.len()) => {
            (title(a, b)?, &lines[b + 1..c])
        }
        [b] if b > 2 && foot < lines.len() && lines[b - 1].is_empty() && foot - b <= 3 => {
            let (rows, text) = (&lines[..b - 1], &lines[b + 1..foot]);
            let said = &rows[last_block(rows)..];
            let title = said.iter().all(|l| depth(l) == 1 && !leaves(l));
            if said.is_empty() || !title || text.iter().any(|l| depth(l) > 0) {
                return None;
            }
            (said.iter().map(|l| l.trim()).collect::<Vec<_>>().join("\n"), text)
        }
        _ => return None,
    };
    let text = text.join("\n").trim_end().to_owned();
    let mut d = Dialog { form: Form::Editor, kind: "question", q, ..Dialog::default() };
    d.hide(Cue::default(), rules.len() > 1);
    if text.trim().is_empty() {
        d.typing = Some(String::new());
    } else {
        (d.detail, d.stuck) = (text, Some(PREFILLED));
    }
    Some(Shown::asked(d))
}

/// A window an extension floats over the conversation, with the input box still under it.
fn overlay(lines: &[&str]) -> Option<Shown> {
    for (top, l) in lines.iter().enumerate().rev() {
        let Some(at) = ["Fusion models", "Choose model"].iter().find_map(|t| l.find(t)) else { continue };
        let left = width(&l[..at]);
        let right = lines.iter().map(|l| width(l)).max()?.saturating_sub(left);
        let rows: Vec<String> = lines[top..].iter().map(|l| cut(l, left, right)).collect();
        let rows: Vec<&str> = rows.iter().map(|l| l.trim_end_matches(['─', ' '])).collect();
        let keys = |l: &&str| l.starts_with("↑↓ ") && l.contains(" • ") && (l.contains("esc") || l.ends_with("..."));
        let keys = rows.iter().position(keys);
        // In the middle of the pane and in three quarters of it at most: anywhere else it is history.
        let most = lines.len() * 3 / 4;
        if top != (lines.len() - keys.map_or(most, |at| most.min(at + 1))) / 2 {
            continue;
        }
        if let Some(at) = keys {
            // It comes over an empty input box: with anything else under it, that is what is open.
            let under = &lines[top + at + 1..];
            let rules: Vec<usize> = (0..under.len()).filter(|&i| rule(under[i])).collect();
            let floats = match rules[..] {
                [a, b] => trimmed(&under[a + 1..b]).is_empty(),
                _ => rules.len() < 2,
            };
            if floats {
                return Some(listing(&rows[..at], rows[at]));
            }
            continue;
        }
        // A pane too low for its keys has it over the rules of the input box.
        let end = footer(lines).max(top);
        let ruled = lines[top..end].iter().any(|l| rule(&cut(l, left, right)));
        let rows = trimmed(&rows[..end - top]);
        if !ruled && rows.iter().any(|l| l.starts_with("› ")) {
            return Some(listing(rows, ""));
        }
    }
    let top = lines.iter().rposition(|l| l.contains("╭───"))?;
    let left = lines[top][..lines[top].find('╭')?].chars().count();
    let boxed = lines[top + 1..].iter().take_while(|l| tail(l, left).starts_with('│'));
    let inside: Vec<&str> = boxed
        .map(|l| {
            let l = tail(l, left).trim_start_matches('│');
            l.rfind('│').map_or(l, |i| &l[..i]).trim_end()
        })
        .collect();
    let under = &lines[top + 1 + inside.len()..];
    let closed = under.first().is_some_and(|l| tail(l, left).starts_with("╰───"));
    let keys = inside.last().filter(|l| l.contains("select") && l.contains('·'));
    // Without its lower edge it is over the input box, and goes on to the last row of the footer.
    match keys {
        Some(keys) if under.len() < if closed { 6 } else { 2 } => {
            Some(Shown::panel(&inside[..inside.len() - 1], keys.trim()).cursor(marked))
        }
        None if !closed && !inside.is_empty() && under.len() == 1 => Some(Shown::panel(&inside, "").cursor(marked)),
        _ => None,
    }
}

fn letters(s: &str) -> String {
    s.split_whitespace().collect()
}

/// The open questions every one of these rows is a part of, when they all ask the same: a pane shows
/// what it has room for, and some tools cut a row at its edge.
fn recalled<'a>(rows: &[&str], waiting: &'a Waiting, can: impl Fn(&Question) -> bool) -> Option<Vec<&'a Question>> {
    let seen: Vec<String> =
        rows.iter().map(|l| letters(l).trim_end_matches('…').to_owned()).filter(|l| !l.is_empty()).collect();
    let asked = |q: &Question| letters(&format!("{}: {} {SEVERAL}", q.header, q.q));
    let all = waiting.asks.iter().flat_map(|a| &a.questions).filter(|q| can(q));
    let mut fits: Vec<&Question> = all
        .filter(|q| {
            let text = asked(q);
            seen.iter().all(|l| text.contains(l))
        })
        .collect();
    let said = seen.concat();
    let whole = |q: &&Question| {
        [asked(q), letters(&q.q)]
            .iter()
            .any(|t| t.trim_end_matches(&letters(SEVERAL)) == said.trim_end_matches(&letters(SEVERAL)))
    };
    if fits.iter().any(whole) {
        fits.retain(whole);
    }
    let first = *fits.first()?;
    fits.iter().all(|q| q.q == first.q).then_some(fits)
}

/// The question as the call has it, for the rows of it that show.
fn recall<'a>(
    d: &mut Dialog,
    rows: &[&str],
    waiting: &'a Waiting,
    can: impl Fn(&Question) -> bool,
) -> Vec<&'a Question> {
    let named = |q: &Question| {
        d.options.iter().filter_map(|o| Some((o, q.options.get(o.num?.checked_sub(1)?)?))).all(|(o, c)| {
            let (label, seen) = (letters(&c.label), letters(&o.label));
            let part = seen.trim_end_matches('…');
            part.starts_with(&label) || format!("{label}{}", letters(&c.desc)).starts_with(part)
        })
    };
    let fits = recalled(rows, waiting, |q| can(q) && named(q)).unwrap_or_default();
    match fits[..] {
        [q, ref more @ ..] => {
            d.q.clone_from(&q.q);
            // Rows can say which header it is where the text is the same.
            if more.is_empty() {
                d.header.clone_from(&q.header);
            }
        }
        // "Header: question", as an extension with one line for both writes it.
        [] => {
            if let Some((name, q)) = d.q.split_once(": ")
                && waiting.asks.is_empty()
                && name.len() <= 40
                && !name.contains(['\n', '?', '.'])
            {
                (d.header, d.q) = (name.to_owned(), q.to_owned());
            }
        }
    }
    fits
}

/// Whether a row is the one for an answer of the person's own: the one past the call's options.
fn past(fits: &[&Question], num: Option<usize>) -> bool {
    !fits.is_empty() && fits.iter().all(|q| num == Some(q.options.len() + 1))
}

/// What the call says about a page of tabs, and which one it is.
fn told(d: &mut Dialog, other: Option<&str>, last: &str, waiting: &Waiting) -> bool {
    let Some(Told { ask, at, q }) = d.told(waiting) else { return false };
    d.fill(q, other, false);
    for (i, o) in d.options.iter_mut().filter(|o| o.role.is_none()).enumerate() {
        o.num = Some(i + 1);
    }
    if ask.questions.len() > 1 {
        d.page.get_or_insert_default();
    }
    if let Some(page) = &mut d.page {
        retab(page, ask, last);
        (page.at, page.guessed) = (at, false);
    }
    true
}

/// The tabs of a call: their row is cut at the edge of a narrow pane. The last one submits.
fn retab(page: &mut Page, ask: &Ask, last: &str) {
    let n = ask.questions.len();
    let was = std::mem::take(&mut page.tabs);
    let label = |i: usize| was.get(i).map_or("", |t| t.0.as_str());
    page.tabs = ask
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let name = if q.header.is_empty() { label(i) } else { &q.header };
            (name.to_owned(), was.get(i).is_some_and(|t| t.1))
        })
        .collect();
    let end = if last.starts_with(label(n)) { last } else { label(n) };
    page.tabs.push((end.to_owned(), false));
    page.total = n + 1;
}

/// pstack's: numbered rows that go once they are taken, then its own.
fn one_by_one(d: &mut Dialog, head: &[&str], waiting: &Waiting) {
    d.form = Form::OneByOne;
    if let Some(q) = d.q.strip_suffix(SEVERAL) {
        d.q = q.trim_end().to_owned();
        d.multi = true;
    }
    for o in &mut d.options {
        let text = crate::parse::strip_number(&o.label);
        o.num = o.label[..o.label.len() - text.len()].trim_end().trim_end_matches(['.', ')']).parse().ok();
        match o.label.as_str() {
            WRITTEN => o.role = Some("other"),
            "Done" if d.multi => o.role = Some("done"),
            _ => {
                let said = split_label(text);
                (o.label, o.desc) = (said.label.trim_end_matches(" -").to_owned(), said.desc);
                o.checked = d.multi.then_some(false);
            }
        }
    }
    recall(d, head, waiting, |_| true);
    let Some(Told { ask, q, at }) = d.told(waiting) else {
        // Those it took leave a gap.
        let drawn: Vec<Option<usize>> = d.options.iter().filter(|o| o.role.is_none()).map(|o| o.num).collect();
        if drawn.contains(&None) || drawn.windows(2).any(|n| n[0] >= n[1]) {
            d.stuck = Some(GUESS);
        }
        return;
    };
    let whole = d.options.iter().any(|o| o.role.is_some());
    let drawn = d.options.iter().filter_map(|o| o.num).max().unwrap_or(0);
    // A choice it took is no longer in its list; one under the pane's edge may be.
    d.fill(q, None, true);
    for (i, o) in d.options.iter_mut().filter(|o| o.role.is_none()).enumerate() {
        o.num = Some(i + 1);
        if !whole && i >= drawn {
            o.checked = None;
        }
    }
    let own = [(WRITTEN, "other", true), ("Done", "done", d.multi)];
    for (label, role, _) in own.into_iter().filter(|o| o.2) {
        if !d.options.iter().any(|o| o.role == Some(role)) {
            d.options.push(Opt { label: label.into(), role: Some(role), ..Opt::default() });
        }
    }
    let total = ask.questions.len();
    d.page = (total > 1).then(|| Page { at, total, ..Page::default() });
}

/// The model and thinking level pickers.
fn picker(body: &[&str], room: usize, cut: bool) -> Option<Dialog> {
    let at = body.iter().position(|l| l.starts_with('→'))?;
    let search = body[..at].iter().rposition(|l| l.starts_with('>'))?;
    let title = body[..search].split(|l| l.is_empty()).find(|b| !b.is_empty())?;
    let q = join(&title.iter().filter(|l| !l.starts_with("tab scope")).collect::<Vec<_>>());
    let kind = if q == "Thinking Level" { "effort" } else { "model" };
    let end = body[at..].iter().position(|l| counter(l).is_some() || l.trim_start().starts_with("Model Name:"));
    let end = end.map_or(body.len(), |i| at + i);
    let mut rows: Vec<(bool, Vec<&str>)> = Vec::new();
    let mut sel = None;
    let mut gap = false;
    for l in &body[search + 1..end] {
        if l.is_empty() {
            gap = true;
            continue;
        }
        let mark = |c| l.chars().take(4).any(|x| x == c);
        // A name too long for the row starts in the first column of the next one.
        if depth(l) == 4 || mark('→') || mark('✓') || (gap && depth(l) == 0) {
            if mark('→') {
                sel = Some(rows.len());
            }
            let text = if depth(l) == 0 && !mark('→') && !mark('✓') { l } else { tail(l, 4) };
            rows.push((mark('✓'), vec![text]));
        } else if let Some((_, r)) = rows.last_mut() {
            r.push(l);
        }
        gap = false;
    }
    let sel = sel?;
    let options = rows.iter().map(|(on, rows)| {
        let text = unwrap(rows, room.saturating_sub(1), 0).replace('\n', " ");
        let (label, desc) = match cells(&text) {
            (label, Some((_, desc))) => (label.to_owned(), desc.to_owned()),
            _ => text.split_once(" · ").map_or((text.clone(), String::new()), |(l, d)| (l.to_owned(), d.to_owned())),
        };
        Opt { label, desc, checked: on.then_some(true), ..Opt::default() }
    });
    let mut d = Dialog { kind, q, options: options.collect(), sel: Some(sel), ..Dialog::default() };
    d.picker.selector = Some(kind);
    d.picker.scope = body[..search].iter().any(|l| l.starts_with("tab scope"));
    // Under the last row of a pane too low for them there may be more.
    d.picker.below = cut && end == body.len();
    if let Some((pos, total)) = body.get(end).and_then(|l| counter(l)) {
        d.picker.position = Some((pos, total));
        d.picker.above = pos > sel + 1;
        d.picker.below = total - pos > d.options.len() - 1 - sel;
    }
    let typed = tail(body[search], 2).trim();
    d.typing = (!typed.is_empty()).then(|| typed.to_owned());
    Some(d)
}

/// " ←  ■ Color   □ Size   ✓ Submit  →" over a page, as far as there is room for it, and the rows
/// under it. Which one is open is a colour.
fn tabs<'a, 'b>(body: &'a [&'b str]) -> (Option<Page>, &'a [&'b str]) {
    let Some(inner) = body.first().and_then(|l| l.trim_start().strip_prefix('←')) else { return (None, body) };
    let tabs: Vec<(String, bool)> = inner
        .trim_end_matches(['→', ' '])
        .split("   ")
        .map(str::trim)
        .filter(|t| t.starts_with(['□', '■', '✓']))
        .map(|t| (t.trim_start_matches(['□', '■', '✓', ' ']).to_owned(), t.starts_with('■')))
        .collect();
    if tabs.is_empty() {
        return (None, body);
    }
    let at = tabs.iter().position(|(_, done)| !done).filter(|&i| i + 1 < tabs.len()).unwrap_or(0);
    (Some(Page { at, total: tabs.len(), tabs, guessed: true, ..Page::default() }), &body[1..])
}

/// Where the numbered rows at the end of a page start: with the first one, or as far up as they are
/// drawn. Those of the question are over them, and what an option means can have numbers too.
fn list_at(rows: &[&str]) -> Option<usize> {
    let mut found: Option<(usize, usize, bool)> = None;
    for (i, l) in rows.iter().enumerate().rev() {
        let Some((_, num, _, text)) = numbered(l, 0) else { continue };
        if found.is_none_or(|(_, n, box_)| num + 1 == n && tick(text).is_some() == box_) {
            found = Some((i, num, tick(text).is_some()));
        }
        if num <= 1 {
            break;
        }
    }
    found.map(|f| f.0)
}

/// Numbered rows with what each means under it.
fn numbered_rows(rows: &[&str]) -> (Vec<Opt>, Option<usize>, Vec<Vec<String>>) {
    let (mut options, mut sel, mut under): (Vec<Opt>, _, Vec<Vec<String>>) = (Vec::new(), None, Vec::new());
    for l in rows.iter().filter(|l| !l.is_empty()) {
        let next = options.last().and_then(|o| o.num).map(|n| n + 1);
        let row = numbered(l, 0).filter(|r| next.is_none_or(|n| n == r.1));
        if let Some((cur, num, _, text)) = row {
            let (checked, text) = tick(text).map_or((None, text), |(on, t)| (Some(on), t));
            if cur {
                sel = Some(options.len());
            }
            options.push(Opt { label: text.to_owned(), checked, num: Some(num), ..Opt::default() });
            under.push(Vec::new());
        } else if let Some(u) = under.last_mut() {
            u.push(l.trim().to_owned());
        }
    }
    for (o, u) in options.iter_mut().zip(&under) {
        o.desc = join(u);
    }
    (options, sel, under)
}

fn review(mut page: Page, detail: String, sel: Option<usize>, form: Form, waiting: &Waiting) -> Dialog {
    let options = vec![Opt { label: "Submit".into(), role: Some("submit"), ..Opt::default() }];
    let same =
        |a: &&Ask| page.tabs.iter().zip(&a.questions).all(|(t, q)| q.header.is_empty() || q.header.starts_with(&t.0));
    if let Some(ask) = waiting.asks.iter().find(same) {
        retab(&mut page, ask, if form == Form::Boxed { "Confirm" } else { "Submit" });
    }
    let page = Some(Page { at: page.total.max(1) - 1, total: page.total.max(1), review: true, guessed: false, ..page });
    let q = "Review your answers".into();
    Dialog { form, kind: "question", q, detail, options, sel, page, ..Dialog::default() }
}

/// The rpiv question tool: no footer under it, its way out of the questions under its lower rule.
/// It keeps to the pane's height itself, and says with an arrow where rows are missing.
fn rpiv(body: &[&str], under: &[&str], room: usize, waiting: &Waiting) -> Option<Shown> {
    let own: Vec<&str> = under.iter().filter(|l| numbered(l, 0).is_some()).copied().collect();
    let (own, own_sel, _) = numbered_rows(&own);
    let names: Vec<&str> = own.iter().map(|o| o.label.as_str()).collect();
    let all = body;
    let (page, body) = tabs(body);
    let both = body.iter().any(|l| l.trim() == "↕");
    let body: Vec<&str> = body.iter().filter(|l| l.trim() != "↕").copied().collect();
    let (body, mut cue) = uncued(&body);
    if both {
        cue.options = Hidden { above: SOME, below: SOME };
    }
    if names[..].starts_with(&["Submit answers"]) {
        let mut rows = Vec::new();
        for l in body.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && *l != "Review your answers") {
            match (l.strip_prefix("● "), l.strip_prefix("→ "), rows.last_mut()) {
                (Some(name), ..) => rows.push(name.to_owned()),
                (_, Some(said), Some(row)) => *row = format!("{row}: {said}"),
                _ => rows.push(l.to_owned()),
            }
        }
        let warned: Vec<&str> = under.iter().take_while(|l| numbered(l, 0).is_none()).copied().collect();
        rows.extend(Some(join(&warned).trim_start_matches("⚠ ").to_owned()).filter(|w| !w.is_empty()));
        let mut d = review(page.unwrap_or_default(), rows.join("\n"), own_sel, Form::Rpiv, waiting);
        d.options = own
            .into_iter()
            .zip(["submit", "cancel"])
            .map(|(o, role)| Opt { role: Some(role), num: None, ..o })
            .collect();
        return Some(Shown::asked(d));
    }
    let ([chat], ["Chat about this"]) = (&own[..], &names[..]) else { return None };
    let first = list_at(&body);
    let mut head = &body[..first.unwrap_or(body.len())];
    let mut d = Dialog { form: Form::Rpiv, kind: "question", page, ..Dialog::default() };
    if d.page.is_none()
        && let Some(i) = head.iter().position(|l| !l.is_empty())
        && depth(head[i]) == 2
    {
        d.header = head[i].trim().to_owned();
        head = &head[i + 1..];
    }
    if cue.options.above > 0 && recalled(head, waiting, |_| true).is_none() {
        // What is left over the first row is from the option before it.
        head = &[];
    }
    d.q = unwrap(&outdent(head), room.saturating_sub(2), 0);
    let mut list = trimmed(&body[first.unwrap_or(body.len())..]);
    // Under a list with ticks a row of its own goes on.
    let last = list.last().map(|l| (l.starts_with('❯'), l.trim_start_matches(['❯', ' '])));
    let on = last
        .filter(|(_, l)| matches!(*l, "Submit" | "Next") && numbered(list[0], 0).is_some_and(|n| tick(n.3).is_some()));
    list = &list[..list.len() - usize::from(on.is_some())];
    (d.options, d.sel, _) = numbered_rows(list);
    let (multi, none) = (d.options.iter().any(|o| o.checked.is_some()), d.options.is_empty());
    // The number of the row under the rule says how many there are over it: one for an own answer too,
    // but not with ticks or previews.
    let rows = chat.num.unwrap_or(1) - 1;
    let fits = recall(&mut d, head, waiting, |q| {
        let own = rows == q.options.len() + 1;
        (own && !q.multi || rows == q.options.len()) && (none || q.multi == multi)
    });
    let below = cue.options.below > 0;
    if let Some(at) = d.options.len().checked_sub(1).filter(|_| !multi)
        && let own = if fits.is_empty() { !below } else { past(&fits, d.options[at].num) }
        && own
    {
        let o = &mut d.options[at];
        let text = join(&[o.label.as_str(), o.desc.as_str()]);
        let text = if text == OTHER { "" } else { text.trim_end_matches(" ✔") };
        *o = Opt { label: OTHER.into(), desc: text.to_owned(), role: Some("other"), num: o.num, ..Opt::default() };
        if d.sel == Some(at) {
            d.typing = Some(std::mem::take(&mut o.desc));
        }
    }
    for o in d.options.iter_mut().filter(|o| o.role.is_none()) {
        o.current(&["✔"]);
    }
    d.multi = multi;
    d.hide(cue, cue.options.above == 0);
    let own = fits.first().is_some_and(|q| rows > q.options.len()).then_some(OTHER);
    let known = told(&mut d, own, "Submit", waiting);
    if !known {
        let Some(at) = first else { return Some(unread(Shown::panel(&[all, under].concat(), ""), waiting)) };
        d.doubt(&body, at, 0);
    }
    // With rows missing that the call doesn't have either, a step to the rows after them would end on
    // another one.
    if known || !below {
        if d.multi {
            if on.is_some_and(|o| o.0) {
                d.sel = Some(d.options.len());
            }
            let more = d.page.as_ref().is_some_and(|p| p.at + 2 < p.total);
            let (label, role) =
                if on.map_or(more, |o| o.1 == "Next") { ("Next", "next") } else { ("Submit", "submit") };
            d.options.push(Opt { label: label.into(), role: Some(role), ..Opt::default() });
        }
        if own_sel.is_some() {
            d.sel = Some(d.options.len());
        }
        d.options.push(Opt { role: Some("cancel"), ..chat.clone() });
    }
    if d.sel.is_none() {
        // Its cursor goes round, so there is no end to count from.
        d.stuck = Some(LOW);
        // The row it is on can be the one to write in.
        d.blind = true;
    }
    Some(Shown::asked(d))
}

/// questions.ts: a heavy box. Its cursor is a colour, which the screen's text doesn't have.
fn boxed(lines: &[&str], waiting: &Waiting) -> Option<Shown> {
    let foot = footer(lines);
    let edge = lines.iter().rposition(|l| l.starts_with("┗━")).filter(|&i| lines.len() - i <= 6);
    let end = edge.unwrap_or(foot);
    let top = lines[..end].iter().rposition(|l| !l.starts_with('┃')).map_or(0, |i| i + 1);
    // Without its lower edge it has to end at pi's footer: one in a reply has the input box under it.
    if top == end || edge.is_none() && foot == lines.len() {
        return None;
    }
    let room = width(lines[top]).saturating_sub(6);
    let inside: Vec<&str> =
        lines[top..end].iter().map(|l| l.trim_start_matches('┃').trim_end_matches('┃').trim_end()).collect();
    let inside = trimmed(&inside);
    let foot = last_block(inside);
    let keys = inside.get(foot).is_some_and(|l| leaves(l));
    let (all, hint) = if keys { (&inside[..foot], join(&inside[foot..])) } else { (inside, String::new()) };
    let raw = || Some(unread(Shown::panel(all, &hint), waiting));
    let mut d = Dialog { form: Form::Boxed, kind: "question", ..Dialog::default() };
    let mut body = all;
    if let Some(i) = body.iter().position(|l| !l.is_empty())
        && depth(body[i]) == 3
    {
        let tabs: Vec<(String, bool)> =
            body[i].split("   ").map(str::trim).filter(|t| !t.is_empty()).map(|t| (t.to_owned(), false)).collect();
        if tabs.len() > 1 {
            d.page = Some(Page { total: tabs.len(), tabs, guessed: true, ..Page::default() });
        } else {
            d.header = body[i].trim().to_owned();
        }
        body = &body[i + 1..];
    }
    if let Some(at) = body.iter().position(|l| l.trim().starts_with("Review answers")) {
        let rows = body[at + 1..].iter().map(|l| l.trim()).filter(|l| !l.is_empty());
        let detail = rows.map(|l| l.trim_start_matches("● ")).collect::<Vec<_>>().join("\n");
        return Some(Shown::asked(review(d.page.unwrap_or_default(), detail, Some(0), Form::Boxed, waiting)));
    }
    // Its rows have none empty among them, and may start past the first.
    let body = trimmed(body);
    let from = last_block(body);
    let first = if body.get(from).is_some_and(|l| numbered(l, 0).is_some()) { from } else { body.len() };
    let head = &body[..first];
    d.q = unwrap(&outdent(head), room, 0);
    let (options, _, under) = numbered_rows(&body[first..]);
    d.options = options;
    d.multi = d.options.iter().any(|o| o.checked.is_some());
    let fits = recall(&mut d, head, waiting, |_| true);
    if let Some(at) = d.options.len().checked_sub(1)
        && (d.options[at].label.starts_with(ELSE) || past(&fits, d.options[at].num))
    {
        let typed = under[at].last().and_then(|l| l.strip_prefix('>'));
        let o = &mut d.options[at];
        o.role = Some("other");
        let said = join(&[o.label.as_str(), o.desc.as_str()]);
        o.desc.clear();
        // What was written there before: "Something else: XXL".
        if let Some((label, text)) = said.split_once(": ").filter(|_| typed.is_some() || said.ends_with(EDIT)) {
            let text = text.strip_suffix(EDIT).filter(|_| typed.is_none()).unwrap_or("");
            (o.label, o.desc) = (label.to_owned(), text.trim_end().to_owned());
        }
        if let Some(text) = typed {
            d.typing = Some(text.trim().to_owned());
            d.sel = Some(at);
        }
    }
    let cut = edge.is_none() && !keys;
    let above = d.options.first().and_then(|o| o.num).unwrap_or(1) - 1;
    d.hide(Cue { options: Hidden { above, below: if cut { SOME } else { 0 } }, ..Cue::default() }, true);
    if !told(&mut d, Some(ELSE), "Confirm", waiting) && (cut || above > 0 || d.options.is_empty()) {
        // Its cursor is counted from the first row, and nothing says how many there are.
        return raw();
    }
    if fits.is_empty() {
        d.doubt(body, first, 0);
    }
    // The line for an own answer opens in the last row.
    d.blind = cut && d.typing.is_none();
    Some(Shown::asked(d))
}

#[cfg(test)]
mod tests {
    use crate::agent::Agent;
    use crate::ask::Ask;
    use crate::chat::{OpenCall, Waiting};
    use crate::screen::Shown;
    use serde_json::{Value, json};

    const R: &str = "────────────────────────────────────────────────────────────";
    const FOOT: &str = "/work\n1.2%/100k (auto)  mock • low";

    fn show(s: &str, asks: &Value) -> (Value, Value) {
        let ask = Ask::of(Some("call"), &json!({"questions": asks})).filter(|_| !asks.is_null());
        let waiting = Waiting { asks: ask.into_iter().collect(), ..Waiting::default() };
        crate::screen::live(Some(Agent::Pi), s, &waiting, false)
    }

    /// The dialog this body is between pi's rules.
    fn asked(body: &str, asks: &Value) -> Value {
        let (p, n) = show(&format!("{R}\n{body}\n{R}\n{FOOT}"), asks);
        assert_eq!(n, Value::Null, "{body}");
        p
    }

    /// The same in a pane that is too low for the end of it.
    fn low(body: &str, asks: &Value) -> (Value, Value) {
        show(&format!("{R}\n{body}\n/work"), asks)
    }

    fn panel(s: &str) -> Value {
        let (p, n) = show(s, &Value::Null);
        assert_eq!(p, Value::Null, "{s}");
        n
    }

    fn labels(p: &Value) -> Vec<&str> {
        p["options"].as_array().unwrap_or_else(|| panic!("{p}")).iter().map(|o| o["label"].as_str().unwrap()).collect()
    }

    fn roles(p: &Value) -> Vec<&str> {
        p["options"].as_array().unwrap().iter().filter_map(|o| o["role"].as_str()).collect()
    }

    fn colors(multi: bool) -> Value {
        let options = [("Red", "Warm"), ("Green", "Calm"), ("Blue", "Cool")];
        let options = options.map(|(label, desc)| json!({"label": label, "description": desc}));
        json!({"question": "Which color do you want?", "header": "Color", "multiSelect": multi, "options": options})
    }

    fn three() -> Value {
        let sizes = json!([{"label": "Small", "description": "S"}, {"label": "Large", "description": "L"}]);
        json!([
            colors(false),
            {"question": "Which size do you want?", "header": "Size", "options": sizes},
            {"question": "Which extras?", "header": "Extras", "multiSelect": true, "options": sizes},
        ])
    }

    #[test]
    fn a_question_the_pane_is_too_low_for_is_the_calls() {
        let ask = json!([colors(false)]);
        let own = ["Red", "Green", "Blue", "Other (type an answer)"];
        let (p, _) = low("\n Color: Which color do you want?\n\n → 1. Red - Warm\n   2. Green -", &ask);
        assert_eq!(
            (labels(&p), &p["cut"], &p["more"], &p["sel"]),
            (own.to_vec(), &Value::Null, &Value::Null, &json!(0))
        );
        // Not even its first answer.
        let (p, _) = low("\n Color: Which color", &ask);
        assert_eq!((labels(&p), &p["q"]), (own.to_vec(), &json!("Which color do you want?")));
        assert_eq!((&p["sel"], &p["stuck"]), (&Value::Null, &Value::Null));

        let (p, _) = low(" Which color do you want?\n\n> 1. Red\n     Warm\n  2. Green", &ask);
        // An own answer is up to the call there, and what it says of that isn't kept.
        assert_eq!(labels(&p), ["Red", "Green", "Blue"]);

        let boxed = "┏ Pick ━━━━━━━━━━━━━━━━━━━━━━━━━━┓\n┃                                ┃\n┃  Which color do you want?      ┃\n┃                                ┃\n┃  1. Red                        ┃\n┃     Warm                       ┃\n┃  2. Green                      ┃";
        let (p, _) = show(&format!("{boxed}\n{FOOT}"), &ask);
        assert_eq!(labels(&p), ["Red", "Green", "Blue", "Something else"]);
        // Its cursor is counted from the first row to the last, and only the call has them all.
        assert!(panel(&format!("{boxed}\n{FOOT}"))["lines"].as_array().unwrap().len() > 4);
        assert_eq!(show(&format!("{boxed}\n{R}\n\n{R}\n{FOOT}"), &ask), (Value::Null, Value::Null), "one in a reply");
    }

    #[test]
    fn without_the_call_a_low_pane_says_what_it_leaves_out() {
        let (p, _) = low("\n Which color?\n\n → 1. Red\n   2. Green", &Value::Null);
        assert_eq!((labels(&p), &p["more"]["below"]), (vec!["Red", "Green"], &json!(true)));
        assert!(low("\n Which color do you want, with all that has been said", &Value::Null).1["lines"].is_array());
        let (p, _) = low("\nThinking Level\n\n>\n\n→   off      No reasoning\n    low      Light", &Value::Null);
        assert_eq!((&p["kind"], labels(&p), &p["below"]), (&json!("effort"), vec!["off", "low"], &json!(true)));
        // Its first rows went up into the scrollback.
        let (p, _) = show(
            &format!(
                " and which color?\n\n → Red\n   Green\n\n ↑↓ navigate  enter select  escape/ctrl+c cancel\n\n{R}\n{FOOT}"
            ),
            &Value::Null,
        );
        assert_eq!((&p["q"], &p["cut"]), (&json!("and which color?"), &json!(true)));
        // What it says of itself, and the commands it completes, are no dialog.
        for under in
            ["  Prompts 3 · Session 5m", "→ help      Show help\n  model     Pick a model", " a widget of an extension"]
        {
            let s = format!("{R}\n/m\n{R}\n{under}\n{FOOT}");
            assert_eq!(show(&s, &json!([colors(false)])), (Value::Null, Value::Null), "{under}");
        }
    }

    #[test]
    fn a_message_that_ends_like_a_dialog_is_a_message() {
        for draft in
            ["1. yes\n2. no\n\nenter to select, esc to cancel", "a\n\ntab to go on and esc to leave", "enter select"]
        {
            let s = format!("{R}\n{draft}\n{R}\n{FOOT}");
            assert_eq!(show(&s, &Value::Null), (Value::Null, Value::Null), "{draft}");
        }
    }

    #[test]
    fn a_questionnaire_in_a_narrow_pane_is_whole() {
        let ask = three();
        let list = " ←  □ Color   □ Size   □ Ex\n Which size do you wan\n\n> 1. Small\n     S\n  2. Large\n     L\n  3. Type something.\n\n Tab/←→ navigate • ↑↓";
        let p = asked(list, &ask);
        assert_eq!((&p["q"], &p["header"]), (&json!("Which size do you want?"), &json!("Size")));
        assert_eq!((labels(&p), roles(&p)), (vec!["Small", "Large", "Type something."], vec!["other"]));
        let tabs: Vec<&str> =
            p["page"]["tabs"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap()).collect();
        assert_eq!(
            (tabs, &p["page"]["at"], &p["page"]["total"]),
            (vec!["Color", "Size", "Extras", "Submit"], &json!(1), &json!(4))
        );
    }

    #[test]
    fn a_review_says_which_questions_are_open() {
        let p = asked(
            " ←  ■ Color   □ Size   ■ Extras   ✓ Submit  →\n Ready to submit\n\n Color: Red\n\n Unanswered: Size\n\n Tab/←→ navigate • ↑↓ select • Enter confirm • Esc cancel",
            &three(),
        );
        let done: Vec<bool> =
            p["page"]["tabs"].as_array().unwrap().iter().map(|t| t["done"].as_bool().unwrap()).collect();
        assert_eq!((done, &p["page"]["review"]), (vec![true, false, true, false], &json!(true)));
        assert!(p["stuck"].is_null(), "{p}");
        // No room for the last two.
        let p = asked(
            " ←  ■ Color   ■ Si\n Ready to submit\n\n Color: Red\n\n Press Enter to sub\n\n Tab/←→ navigate • ↑",
            &three(),
        );
        let done: Vec<bool> =
            p["page"]["tabs"].as_array().unwrap().iter().map(|t| t["done"].as_bool().unwrap()).collect();
        assert_eq!((done, &p["page"]["at"]), (vec![true, true, true, false], &json!(3)));
    }

    #[test]
    fn an_rpiv_question_ends_where_it_says() {
        let page = "\n Which extras?\n\n❯ 1. [✔] Small\n         S\n  2. [ ] Large\n         L\n  Next\n";
        let s = |body: &str, chat: usize| {
            format!("{R}\n{body}\n{R}\n\n  {chat}. Chat about this\n\n Enter to select · Esc to cancel")
        };
        let mut ask = three();
        ask.as_array_mut().unwrap().rotate_right(1);
        let p = show(&s(&format!(" ←  □ Extras   □ Color   □ Size   ✓ Submit  →\n{page}"), 3), &ask).0;
        assert_eq!(
            (labels(&p), roles(&p)),
            (vec!["Small", "Large", "Next", "Chat about this"], vec!["next", "cancel"])
        );
        assert_eq!((&p["options"][0]["checked"], &p["sel"]), (&json!(true), &json!(0)));
        // A cut row of tabs is no part of the question.
        let p = show(&s(" ←  □ Color   □ Size   □ Ext\n\n Which color do you want?\n\n❯ 1. Red\n     Warm\n  2. Green\n     Calm\n  3. Blue\n     Cool\n  4. Type something.\n", 5), &three()).0;
        assert_eq!((&p["q"], &p["page"]["total"]), (&json!("Which color do you want?"), &json!(4)));
        // In a low pane the last row that shows is not the one to write in.
        let scrolled = s("\n Which color do you want?\n\n❯ 1. Red\n     Warm\n  2. Green\n↓", 5);
        let p = show(&scrolled, &json!([colors(false)])).0;
        assert_eq!(
            (labels(&p), roles(&p)),
            (vec!["Red", "Green", "Blue", "Type something.", "Chat about this"], vec!["other", "cancel"])
        );
        let review = format!(
            "{R}\n ←  □ Color   □ Size   □ Extras   ✓ Submit  →\n\n Review your answers\n↓\n ⚠ Answer remaining questions\n\n❯ 1. Submit answers\n  2. Cancel"
        );
        let p = show(&review, &three()).0;
        assert_eq!((roles(&p), &p["page"]["review"]), (vec!["submit", "cancel"], &json!(true)));
        let p = show(&scrolled, &Value::Null).0;
        assert_eq!((labels(&p), roles(&p), &p["more"]["below"]), (vec!["Red", "Green"], vec![], &json!(true)));
    }

    fn heavy(rows: &str) -> String {
        let rows: String = rows.lines().map(|l| format!("┃{l:<50}┃\n")).collect();
        let edge = "━".repeat(50);
        format!("┏{edge}┓\n{rows}┃{:50}┃\n┃  ⇆ tab  ↑↓ select  enter confirm  esc dismiss      ┃\n┗{edge}┛\n{FOOT}", "")
    }

    #[test]
    fn an_own_answer_in_the_heavy_box_is_still_one_when_it_is_back() {
        let page = |own: &str| {
            heavy(&format!(
                "\n   Color    Size    Extras    Confirm\n\n  Which size do you want?\n\n  1. Small\n     S\n  2. Large\n     L\n{own}"
            ))
        };
        let p = show(&page("  3. Something else: XXL\n     edit custom response"), &three()).0;
        assert_eq!((labels(&p), roles(&p)), (vec!["Small", "Large", "Something else"], vec!["other"]));
        assert_eq!((&p["options"][2]["desc"], &p["page"]["at"]), (&json!("XXL"), &json!(1)));
        let p = show(&page("  3. Something else: XXL\n     > XXL"), &three()).0;
        assert_eq!(
            (&p["options"][2]["label"], &p["typing"]["text"], &p["page"]["at"]),
            (&json!("Something else"), &json!("XXL"), &json!(1))
        );
        // The label can be the extension's own.
        let p = show(&page("  3. Another size\n     Type your answer, then press enter."), &three()).0;
        assert_eq!((labels(&p), roles(&p)), (vec!["Small", "Large", "Another size"], vec!["other"]));
    }

    #[test]
    fn a_heavy_box_scrolled_to_its_cursor_is_the_calls_list() {
        let options: Vec<Value> = (1..=14).map(|i| json!({"label": format!("Choice {i}")})).collect();
        let ask = json!([{"question": "Which ones?", "multiSelect": true, "options": options}]);
        let rows: Vec<String> =
            (4..=13).map(|i| format!("  {i}. [{}] Choice {i}", if i == 12 { "✓" } else { " " })).collect();
        let s = heavy(&format!("\n  Which ones?\n\n{}", rows.join("\n")));
        let p = show(&s, &ask).0;
        assert_eq!(
            (labels(&p).len(), &p["options"][11]["checked"], &p["options"][0]["checked"]),
            (15, &json!(true), &Value::Null)
        );
        assert_eq!((&p["options"][0]["n"], roles(&p)), (&json!(1), vec!["other"]));
        assert!(panel(&s)["lines"].is_array());
    }

    #[test]
    fn a_text_the_tool_cut_or_garbled_is_the_calls() {
        let url = "Is https://example.com/a/rather/long/path?with=a&query=in-it the one to use, or should it be the other one?";
        let ask = json!([{"question": url, "header": "Link", "options": [{"label": "Yes"}, {"label": "No"}]}]);
        let s = heavy(
            "\n  Is https://example.com/a/rather/long/path?with\n  =a&query=in-it the one to use, or should it…\n\n  1. Yes\n  2. No\n  3. Something else",
        );
        assert_eq!(show(&s, &ask).0["q"], url);
    }

    #[test]
    fn of_two_questions_with_one_text_none_is_picked() {
        let q = |header: &str| json!({"question": "Which one?", "header": header, "options": [{"label": "Red"}, {"label": "Green"}]});
        let ask = json!([q("Colour"), q("Trim")]);
        let p = asked(
            "\n Trim: Which one?\n\n → 1. Red\n   2. Green\n   Other (type an answer)\n\n ↑↓ navigate  enter select  escape/ctrl+c cancel\n",
            &ask,
        );
        assert_eq!((&p["header"], &p["q"], &p["page"]["at"]), (&json!("Trim"), &json!("Which one?"), &json!(1)));
        let p = asked(
            " ←  □ Colour   □ Trim   ✓ Submit  →\n Which one?\n\n> 1. Red\n  2. Green\n  3. Type something.\n\n Tab/←→ navigate • ↑↓ select • Enter confirm • Esc cancel",
            &ask,
        );
        assert_eq!(p["header"], Value::Null, "{p}");
    }

    #[test]
    fn an_empty_list_is_still_open() {
        let tree = |typed: &str, rows: &str| {
            format!(
                "{R}\n   Session Tree\n  ↑/↓ move · ←/→ page\n  filters ctrl+d/t · cycle ctrl+o\n  Type to search:{typed}\n{R}\n\n{rows}\n\n{R}\n{FOOT}"
            )
        };
        let n = panel(&tree("", "  No entries found\n  (0/0)"));
        assert_eq!((&n["lines"][0], &n["typing"]["text"]), (&json!(" Session Tree"), &json!("")));
        assert_eq!(n["hint"], "↑/↓ move · ←/→ page · filters ctrl+d/t · cycle ctrl+o");
        assert_eq!(n["lines"].as_array().unwrap().last().unwrap(), "(0/0)");
        let full = panel(&tree(" one", "  • user: say one\n› • assistant: Yes.\n  (2/2)"));
        assert_eq!((&full["typing"]["text"], &full["id"]), (&json!("one"), &n["id"]));
        // One pane is too low for the end of it.
        assert_eq!(
            panel(&format!(
                "{R}\n   Session Tree\n  ↑/↓ move · ←/→ page\n  Type to search:\n{R}\n\n› • user: say one\n  • assistant: Yes.\n/work"
            ))["id"],
            n["id"]
        );

        let resume = |rows: &str| {
            format!(
                "{R}\n\nResume Session (Current Folder)    ◉ Current Folder | ○ All  Name: All  Sort: Threaded\ntab scope · re:<pattern> regex\nctrl+s sort · ctrl+n named\n\n> zz\n\n{rows}\n\n{R}\n{FOOT}"
            )
        };
        let n = panel(&resume("  No sessions found"));
        assert_eq!(
            (&n["typing"]["text"], &n["hint"]),
            (&json!("zz"), &json!("tab scope · re:<pattern> regex · ctrl+s sort · ctrl+n named"))
        );
        assert_eq!(panel(&resume("› say one     5 now"))["id"], n["id"]);
        let n = panel(&format!(
            "{R}\n> zzz\n\n  No matching settings\n\n  Type to search · enter/space to change · escape/ctrl+c to cancel\n{R}\n{FOOT}"
        ));
        assert_eq!((&n["lines"], &n["typing"]["text"]), (&json!(["No matching settings"]), &json!("zzz")));
    }

    /// With these commands open in the transcript.
    fn gated(s: &str, commands: &[&str]) -> (Value, Value) {
        let call = |c: &&str| OpenCall { command: Some((*c).into()), ..OpenCall::default() };
        let waiting = Waiting { calls: commands.iter().map(call).collect(), ..Waiting::default() };
        crate::screen::live(Some(Agent::Pi), s, &waiting, false)
    }

    /// Bug: in a pane too low for its choices a request to run something was plain text, and Enter allowed it.
    #[test]
    fn a_request_without_its_choices_is_an_approval() {
        let run = "echo one\necho two\nrm -rf ./x\necho done";
        let s = |body: &str| format!(" said\n{R}\n\n ⚠️ Dangerous command:\n\n{body}\n/work");
        let (p, _) = gated(&s("   echo one\n echo two\n rm -rf ./x"), &["ls", run]);
        assert_eq!(
            (&p["kind"], &p["header"], &p["detail"]),
            (&json!("approval"), &json!("Dangerous command"), &json!(run))
        );
        assert_eq!((&p["sel"], labels(&p), &p["more"]["below"]), (&Value::Null, vec![], &json!(true)));
        assert!(p["stuck"].is_string() && p["cut"].is_null(), "{p}");
        // What it asks, and a choice the cursor went on from.
        let (p, _) = gated(&s("   rm -rf ./x && ls\n\n Allow?\n\n   Yes"), &["rm -rf ./x && ls"]);
        assert_eq!((&p["q"], &p["detail"], labels(&p)), (&json!("Allow?"), &json!("rm -rf ./x && ls"), vec!["Yes"]));
        // Two have these rows, or none: only that something is asked is sure.
        let rows = s("   echo one\n echo two");
        for open in [&[run, "echo one\necho two\nls"][..], &["git push"]] {
            let (p, n) = gated(&rows, open);
            assert_eq!((p, &n["asks"]), (Value::Null, &json!(true)), "{n}");
        }
        assert_eq!(gated(&rows, &[]).1["asks"], Value::Null);
    }

    /// Bug: a gate with names of its own for Yes and No was a question, which Enter answers.
    #[test]
    fn a_list_about_an_open_call_is_an_approval_whatever_its_choices_are_called() {
        let s = format!(
            "{R}\n\n Run this?\n\n rm -rf ./x\n\n → Allow once\n   Never\n\n ↑↓ navigate  enter select  escape/ctrl+c cancel\n\n{R}\n{FOOT}"
        );
        assert_eq!(gated(&s, &["rm -rf ./x"]).0["kind"], "approval");
        assert_eq!(gated(&s, &[]).0["kind"], "question");
    }

    /// Bug: a draft that ends like a dialog, or names a key, had no input box to go to.
    #[test]
    fn a_draft_with_key_names_in_it_is_a_draft() {
        for draft in [
            "I looked at it.\n\nTables are broken.  Please fix them.",
            "Look at this\n\nEnter submits it twice  (it should not)",
            "Page\n(1/2)",
            "See\n\n← and → do nothing in the list",
            "← and → do nothing",
            "> quoted  text\n\ntab  goes on",
        ] {
            let whole = format!("\n said\n\n{R}\n{draft}\n{R}\n{FOOT}");
            let low = format!(" said\n{R}\n{draft}\n/work");
            let working = format!(" said\n\n── ⠋ Working ──────\n{draft}\n{R}\n{FOOT}");
            for s in [whole, low, working] {
                assert_eq!(show(&s, &Value::Null), (Value::Null, Value::Null), "{s}");
                assert_eq!(crate::screen::typed(Agent::Pi, &s).as_deref(), Some(draft), "{s}");
            }
        }
        // A pane with room for neither rule.
        let s = " said\n1. yes\n2. no\n\nenter to select, esc to cancel\n/work";
        assert_eq!(show(s, &Value::Null), (Value::Null, Value::Null));
        // What the rules are around here is no draft.
        let s = format!(
            "{R}\n\n Which?\n\n → Red\n   Green\n\n ↑↓ navigate  enter select  escape/ctrl+c cancel\n\n{R}\n{FOOT}"
        );
        assert_eq!(crate::screen::typed(Agent::Pi, &s), None);
    }

    /// Bug: once the cursor went under the edge of a low pane the question was gone, or another one.
    #[test]
    fn a_question_whose_cursor_is_out_of_view_is_the_same_one() {
        let ask = json!([colors(false)]);
        let same = |one: &str, two: &str| {
            let (a, b) = (show(one, &ask).0, show(two, &ask).0);
            assert_eq!((&a["id"], labels(&a)), (&b["id"], labels(&b)), "{two}");
            assert!(a["sel"].is_number() && b["sel"].is_null(), "{b}");
            b
        };
        let list = |rows: &str| format!("{R}\n\n Color: Which color do you want?\n\n{rows}\n/work");
        let p = same(&list(" → 1. Red - Warm\n   2. Green - Calm"), &list("   1. Red - Warm\n   2. Green - Calm"));
        assert!(p["stuck"].is_null(), "{p}");
        let page = |rows: &str| format!("{R}\n Which color do you want?\n\n{rows}\n/work");
        same(&page("> 1. Red\n     Warm"), &page("  1. Red\n     Warm"));
        let rpiv = |rows: &str| {
            format!(
                "{R}\n\n Which color do you want?\n\n{rows}\n{R}\n\n  5. Chat about this\n\n Enter to select · Esc to cancel"
            )
        };
        let p = same(&rpiv("❯ 1. Red\n     Warm\n↓"), &rpiv("↑\n  2. Green\n↓"));
        assert!(p["stuck"].is_string(), "it goes round: {p}");
    }

    /// Bug: with a tab row and no answer in view it was a panel an empty Enter answered.
    #[test]
    fn a_question_with_no_row_in_view_is_the_only_one_it_can_be() {
        let page =
            |tabs: &str| format!("{R}\n{tabs}\n↕\n{R}\n\n  5. Chat about this\n\n Enter to select · Esc to cancel");
        let p = show(&page(""), &json!([colors(false)])).0;
        assert_eq!((&p["q"], labels(&p).len()), (&json!("Which color do you want?"), 5));
        assert!(p["sel"].is_null() && p["stuck"].is_string(), "{p}");
        let s = page(" ←  □ Color   □ Trim   ✓ Submit  →\n");
        let mut two = json!([colors(false), colors(false)]);
        two[1]["question"] = json!("Which trim?");
        assert_eq!(show(&s, &two).1["asks"], true);
    }

    #[test]
    fn an_own_answer_s_line_can_be_under_the_edge() {
        let dialog = |s: &str| {
            let ask = Ask::of(Some("call"), &json!({"questions": [colors(false)]}));
            let waiting = Waiting { asks: ask.into_iter().collect(), ..Waiting::default() };
            let Shown::Asked(d) = crate::screen::read(Some(Agent::Pi), s, &waiting, false) else { panic!("{s}") };
            *d
        };
        let page = |rows: &str| {
            format!(
                "{R}\n Which color do you want?\n\n  1. Red\n     Warm\n  2. Green\n     Calm\n  3. Blue\n     Cool\n{rows}\n/work"
            )
        };
        let open = dialog(&page("> 4. Type something. ✎"));
        assert_eq!((open.typing.as_deref(), open.blind), (Some(""), true));
        let below = dialog(&page("> 4. Type something. ✎\n\n Your answer:\n ────────────────────────────────"));
        assert_eq!((below.typing.as_deref(), below.blind), (Some(""), true));
        let seen = dialog(&page("> 4. Type something. ✎\n\n Your answer:\n ────────────────────────────────\n mauve"));
        assert_eq!((seen.typing.as_deref(), seen.blind), (Some("mauve"), false));
        assert_eq!(open.id(), dialog(&page("> 4. Type something.")).id());
    }

    /// Bug: pi's own screens were nothing in a pane too low for them, and what was typed went into them.
    #[test]
    fn a_screen_of_pi_s_in_a_low_pane_is_that_screen() {
        let fork = " Fork from Message\n Select a user message to copy the active path up to that\n point into a new session\n";
        let n = panel(&format!(" said\n\n{fork}\n{R}\n\n  say one\n  Message 1 of 3\n\n/work"));
        assert_eq!((&n["lines"][0], &n["sel"]), (&json!("Fork from Message"), &Value::Null));
        assert_eq!(panel(&format!(" said\n\n{fork}\n{R}\n\n/work"))["id"], n["id"]);
        let tree = format!(" said\n\n{R}\n   Session Tree\n  ↑/↓ move · ←/→ page\n  Type to search:");
        let n = panel(&format!("{tree}\n/work"));
        assert_eq!((&n["lines"][0], &n["typing"]["text"]), (&json!("Session Tree"), &json!("")));
        let n = panel(&format!("{tree}\n{R}\n\n  • [system]\n› • user: say one\n/work"));
        assert_eq!(n["lines"][n["sel"].as_u64().unwrap() as usize], "› • user: say one");
        for (text, typing) in [("", json!({"text": ""})), ("it broke", Value::Null)] {
            let s =
                format!(" said\n report goes to the developers\n\n What went wrong? (optional)\n\n{R}\n{text}\n/work");
            let p = show(&s, &Value::Null).0;
            assert_eq!(
                (&p["q"], &p["typing"], &p["cut"]),
                (&json!("What went wrong? (optional)"), &typing, &json!(true))
            );
        }
        let s = format!(" said\n{R}\n\n Edit the message\n\n{R}\nfix: one\n{R}\n\n/work");
        assert_eq!(show(&s, &Value::Null).0["detail"], "fix: one");
        // The cursor of a list keeps its row, and the rows are no keys.
        let n = panel(&format!(" said\n{R}\n>\n\n  Auto-compact        true\n→ Block images        false\n/work"));
        assert_eq!(
            (&n["lines"], &n["sel"]),
            (&json!(["  Auto-compact        true", "→ Block images        false"]), &json!(1))
        );
    }

    #[test]
    fn a_window_cut_at_the_edge_of_a_pane_is_that_window() {
        let rows = "Fusion models\nSelect five slots.\n\n  Candidate 1  $current\n› Merger       $current";
        let window = format!("{rows}\n\n↑↓ slot • enter choose • r reset • s save • esc...\n{R}\n\n{R}\n{FOOT}");
        let narrow = panel(&format!(" said\n\n\n\n\n{window}"));
        let low = panel(&format!("\n{rows}\n\n{FOOT}"));
        assert_eq!((&narrow["lines"], &narrow["sel"]), (&low["lines"], &json!(4)));
        assert_eq!(low["lines"], json!(rows.lines().collect::<Vec<_>>()));
        assert_eq!(
            show(&format!(" said\n\n{window}"), &Value::Null),
            (Value::Null, Value::Null),
            "a reply: pi has it in the middle of the pane"
        );
        let asks = format!(
            " said\n\n\n\n\n\n\n\n\n\n{rows}\n\n↑↓ slot • enter choose • r reset • s save • esc...\n{R}\n Go on?\n\n → Yes\n   No\n\n ↑↓ navigate  enter select  escape/ctrl+c cancel\n{R}\n{FOOT}"
        );
        assert_eq!(show(&asks, &Value::Null).0["q"], "Go on?", "a dialog under one in the middle of the pane");

        let edge = "─".repeat(30);
        let row = |l: &str| format!(" │ {l:<28} │");
        let tasks = [row("bg tasks focused"), row(""), row(" No background tasks.")].join("\n").replacen(" │", "─│", 1);
        let keys = row("↑/↓ select · Enter logs · h...");
        let whole = panel(&format!(" said\n ╭{edge}╮\n{tasks}\n{keys}\n ╰{edge}╯\n{FOOT}"));
        assert_eq!(whole["lines"], json!(["bg tasks focused", "", " No background tasks."]));
        for low in [format!("{tasks}\n{keys}"), tasks.clone()] {
            let n = panel(&format!(" said\n ╭{edge}╮\n{low}\n↑1k 1.2%/100k (auto)  mock • low"));
            assert_eq!((&n["lines"], &n["id"]), (&whole["lines"], &whole["id"]));
        }
        let quoted = format!(" ╭{edge}╮\n{tasks}\n ╰{edge}╯\n\n{R}\nhi\n{R}\n{FOOT}");
        assert_eq!(show(&quoted, &Value::Null), (Value::Null, Value::Null), "a reply");
    }

    /// Bug: the list of an extension in a pane too low for its keys was plain text.
    #[test]
    fn a_long_list_in_a_low_pane_is_still_a_menu() {
        let low = |rows: &str| low(&format!("\nSelect subagent\n\n>\n\n{rows}"), &Value::Null);
        let (p, _) = low("  claude-code [builtin] — Read-only\nanalysis\n→ codex-exec [builtin] — One-shot");
        assert_eq!(
            (&p["kind"], &p["sel"], &p["cut"], &p["more"]["below"]),
            (&json!("menu"), &json!(1), &Value::Null, &json!(true))
        );
        let (_, n) = low("  claude-code [builtin] — Read-only\nanalysis");
        assert_eq!((&n["lines"][0], &n["sel"]), (&json!("Select subagent"), &Value::Null));
    }

    #[test]
    fn a_long_list_of_an_extension_is_a_menu() {
        let p = asked(
            "\nAdministration\nSelect a subagent\n\n> cla\n\n→ claude-code [builtin] — Read-only analysis\n  codex-exec [builtin] — One-shot\n  (11/13)\n\n↑↓ navigate  enter select  escape/ctrl+c cancel\n",
            &Value::Null,
        );
        assert_eq!((&p["kind"], &p["position"], &p["total"]), (&json!("menu"), &json!(11), &json!(13)));
        assert_eq!(
            (&p["more"], &p["header"], &p["q"]),
            (&json!({"above": 10, "below": 1}), &json!("Administration"), &json!("Select a subagent"))
        );
        assert_eq!(
            (labels(&p), &p["options"][0]["desc"]),
            (vec!["claude-code [builtin]", "codex-exec [builtin]"], &json!("Read-only analysis"))
        );
        assert!(p["note"].as_str().is_some_and(|n| n.contains("cla")), "{p}");
    }

    #[test]
    fn a_window_over_the_conversation_has_its_title() {
        let window = "Fusion models\nSelect five slots.\n\n› Candidate 1  $current\n  Merger       $current\n\n↑↓ slot • enter choose • r reset • esc cancel";
        let behind = ["said before", "", "", R, "", R, ""];
        let over: Vec<String> = window
            .lines()
            .zip(behind)
            .map(|(w, b)| {
                let left: String = b.chars().chain(std::iter::repeat(' ')).take(10).collect();
                let right: String = if b == R { "─".repeat(10) } else { String::new() };
                format!("{left}{w:<47}{right}")
            })
            .collect();
        let n = panel(&format!(" said\n\n{}\n{FOOT}", over.join("\n")));
        assert_eq!((&n["lines"][0], &n["lines"][3]), (&json!("Fusion models"), &json!("› Candidate 1  $current")));
        assert_eq!(n["hint"], "↑↓ slot • enter choose • r reset • esc cancel");
    }

    #[test]
    fn an_editor_with_text_in_it_is_for_the_terminal() {
        let s = |text: &str| {
            format!(
                "{R}\n\n Edit the message\n\n{R}\n{text}\n{R}\n\n enter submit  shift+enter newline  escape cancel\n\n{R}\n{FOOT}"
            )
        };
        let p = show(&s("fix: one\n\nBody"), &Value::Null).0;
        assert_eq!((&p["detail"], &p["typing"]), (&json!("fix: one\n\nBody"), &Value::Null));
        assert!(p["stuck"].is_string(), "{p}");
        let p = show(&s(""), &Value::Null).0;
        assert_eq!(
            (&p["typing"]["text"], &p["stuck"], &p["q"]),
            (&json!(""), &Value::Null, &json!("Edit the message"))
        );
    }
}
