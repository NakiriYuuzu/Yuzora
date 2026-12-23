//! Codex's dialogs. Its rows of key hints are at the bottom, the dialog over them; two or more empty
//! rows part it from the conversation. In a pane too low for all of it Codex leaves rows of the request
//! out, then answers. A few dialogs are boxes over a conversation with its input line still under them.

use super::dialog::*;
use super::{Shown, codex_box, input_box, last_block};
use crate::chat::Waiting;

const OTHER: &str = "None of the above";

/// Where the rows of key hints under a dialog start.
pub(super) fn hints(lines: &[&str]) -> Option<usize> {
    const KEYS: [&str; 24] = [
        "enter", "tab", "space", "esc", "f6", "←", "→", "←→", "↑", "↓", "j", "k", "left", "right", "⌥pgup", "⌥pgdn",
        "press", "option", "⌃p", "⌃n", "⌃o", "-", "type", "shift",
    ];
    let key = |w: &str| w.to_lowercase().split('/').all(|k| KEYS.contains(&k));
    let keyed = |l: &str| l.split_whitespace().next().is_some_and(key);
    let row = |l: &str| matches!(depth(l), 1 | 2) && numbered(l, 0).is_none() && cue(l).is_none();
    let top = lines.iter().rposition(|l| !row(l)).map_or(0, |i| i + 1);
    let at = (top..lines.len()).find(|&i| keyed(lines[i]))?;
    let hint = join(&lines[at..]).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| hint.contains(w));
    // Too narrow for all of its keys, Codex leaves the way out off, or what it does.
    ((has(&["esc"]) && has(&["enter", "close", "dismiss", "back", "exit", "cancel"]))
        || asks(&hint)
        || hint.ends_with(" esc")
        || hint.starts_with("press enter"))
    .then_some(at)
}

/// Whether these are the keys of a question, or of a field of a form.
fn asks(hint: &str) -> bool {
    ["submit answer", "submit all", "add notes", "clear notes"].iter().any(|w| hint.contains(w))
}

/// Whether a dialog can start here: two empty rows are over it, or the pane's first row alone.
fn opens(lines: &[&str], i: usize) -> bool {
    i > 0 && lines[i - 1].is_empty() && (i == 1 || lines[i - 2].is_empty()) && depth(lines[i]) == 2
}

/// Where the dialog over the hints starts: its title comes after two empty rows, under the last row
/// of the conversation. A dialog may have such a gap in it too, a command it asks about most of all.
/// A `request` can have any row that is indented, what looks like the conversation's too.
fn panel_top(lines: &[&str], request: bool) -> usize {
    let title = |i: &usize| {
        let l = lines[*i];
        opens(lines, *i) && !told(l) && !noted(l) && numbered(l, 0).is_none() && cue(l).is_none()
    };
    let marked = |i: &usize| lines[*i].starts_with(['›', '»']);
    let mut floor = lines.iter().rposition(|l| told(l) || !request && noted(l)).map_or(0, |i| i + 1);
    // One row at most is the dialog's cursor: one with no title over it is a message.
    let marks: Vec<usize> = (floor..lines.len()).filter(marked).collect();
    if let [.., message, _] = marks[..] {
        floor = message + 1;
    }
    let mut cursor = marks.last().copied();
    if let Some(at) = cursor
        && !(floor..at).any(|i| title(&i))
        && (at + 1..lines.len()).any(|i| title(&i))
    {
        (floor, cursor) = (at + 1, None);
    }
    let titles = |to: usize| (floor..to).filter(title);
    let Some(cursor) = cursor else {
        // Right under the conversation it is the title, however far in it is.
        let first = (floor..lines.len()).find(|&i| !lines[i].is_empty());
        let first = first.filter(|&i| i > floor + 1);
        return first.or_else(|| titles(lines.len()).next()).unwrap_or(floor);
    };
    let command = |i: &usize| lines[*i].starts_with("  $ ") && lines[*i - 1].is_empty() && titles(*i).next().is_some();
    let command = (floor.max(1)..cursor).find(command);
    titles(command.unwrap_or(cursor)).next_back().unwrap_or(floor)
}

/// A row only the conversation has: it starts in the first column.
fn told(l: &str) -> bool {
    let own = |c: char| c == ' ' || "›»↑↓─".contains(c);
    l.starts_with(|c| !own(c)) && l != "no matches"
}

/// A row of the conversation that is indented, as any row of a request is.
fn noted(l: &str) -> bool {
    ["Worked for ", "▸ ", ">_ OpenAI Codex"].iter().any(|t| l.trim_start().starts_with(t))
}

/// "↑" and "↓" in the first column: the edge of a list that has more. Further in, a request says it.
fn edge(l: &str) -> bool {
    l.starts_with(['↑', '↓']) && cue(l).is_some()
}

/// A dialog in a box over the middle of the conversation: 72 columns, or all but two at each side.
/// The same rows quoted in the conversation are not where Codex would draw them, and what it asks
/// there is always a question.
fn floating(lines: &[&str], room: usize, waiting: &Waiting) -> Option<Dialog> {
    const HINT: &str = "enter select · esc back";
    (0..lines.len()).rev().find_map(|at| {
        let left = width(&lines[at][..lines[at].find(HINT)?]).checked_sub(2).filter(|&c| c >= 2)?;
        // The longest of its texts goes nearly all the way.
        if left > 2 && room <= left + 60 {
            return None;
        }
        // The pane may be wider than what is in it. Two empty columns are inside the box's edge.
        let edges = if left > 2 { left + 72..=left + 72 } else { room.saturating_sub(2)..=room + 2 };
        edges.into_iter().find_map(|right| {
            let inside: Vec<String> = lines[..=at].iter().map(|l| cut(l, left, right)).collect();
            let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
            let (hint, rows) = inside.split_last()?;
            let head = Head::over(rows, answers(rows, 0)?);
            // The row over a box's title is its own.
            let top = rows[..head.end].iter().rposition(|l| l.is_empty()).map_or(0, |i| i + 1);
            let gap = head.all.is_some() || rows.get(head.end..head.end + 2) == Some(&["", ""]);
            let low = at + 1 == lines.len() || at + 2 == lines.len();
            let middle = (lines.len()..=lines.len() + 4).contains(&(top + at + 1));
            let clear = rows[top..].iter().all(|l| left + width(l) + 2 <= right);
            (hint.trim() == HINT && room <= 2 * left + 73 && middle && clear && (gap || low))
                .then(|| dialog(&rows[top..], HINT, right - left - 2, true, waiting))?
                .filter(|d| d.kind == "question" || d.q.is_empty())
        })
    })
}

/// The box "/presets" puts in the corner, over the input line too.
fn corner(lines: &[&str], room: usize) -> Option<Shown> {
    let (top, left, right) = (0..lines.len()).rev().take(30).find_map(|i| {
        let at = lines[i].find("─ ").filter(|&at| at > 0)?;
        let rule = lines[i][at..].trim_end();
        rule.ends_with("───").then(|| (i, width(&lines[i][..at]), width(&lines[i][..at]) + width(rule)))
    })?;
    let inside: Vec<String> = lines[top..].iter().map(|l| cut(l, left, right).trim().to_owned()).collect();
    let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
    let at = inside.iter().position(|l| l.contains("esc · close"))?;
    let covers = lines.iter().rposition(|l| l.starts_with(['›', '»'])).is_none_or(|input| top + at >= input);
    let block = last_block(&inside[..at]);
    (covers && room <= right + 2).then(|| marked(Shown::panel(&inside[..block], &join(&inside[block..=at]))))
}

pub(super) fn read(lines: &[&str], waiting: &Waiting) -> Shown {
    let room = lines.iter().map(|l| width(l)).max().unwrap_or(0);
    // Its keys share their rows with those under the input box.
    if let Some(shown) = corner(lines, room) {
        return shown;
    }
    // With its footer under it, what looks like hints is in the input box.
    if let Some(at) = hints(lines).filter(|_| codex_box(lines).is_none()) {
        let hint = join(&lines[at..]);
        let over = &lines[..at];
        let headed = |i: &usize| opens(over, *i) && heading(over[*i]).is_some();
        let top = (0..at).rev().find(headed).filter(|_| asks(&hint.to_lowercase()));
        let top = top.unwrap_or_else(|| panel_top(over, hint.to_lowercase().contains("to confirm")));
        let body = &lines[top..at];
        // At the pane's top any row looks like a title: only those Codex has are one there.
        let known = ["  Would you like to ", "  Do you want to approve "].iter().any(|t| lines[top].starts_with(t));
        return match dialog(body, &hint.to_lowercase(), room, opens(lines, top) && (top > 1 || known), waiting) {
            Some(d) => Shown::asked(d),
            None => panel(body, &hint),
        };
    }
    if let Some(d) = floating(lines, room, waiting) {
        return Shown::asked(d);
    }
    if input_box(lines) == lines.len() {
        // A pane too low for even the title has nothing but its rows.
        let top = panel_top(lines, false);
        return panel(&lines[if top < lines.len() { top } else { 0 }..], "");
    }
    Shown::Nothing
}

fn panel(rows: &[&str], hint: &str) -> Shown {
    let shown = marked(Shown::panel(rows, hint));
    match search(rows) {
        Some(text) => shown.typing(&text),
        None => shown,
    }
}

/// With the row its list has the cursor on; only a list has one, or an edge it scrolled past.
fn marked(shown: Shown) -> Shown {
    let list = |l: &str| l.starts_with(['›', '»']) || edge(l);
    let Shown::Panel(p) = &shown else { return shown };
    let any = p["lines"].as_array().into_iter().flatten().any(|l| l.as_str().is_some_and(list));
    if any { shown.cursor(|l| l.starts_with(['›', '»'])) } else { shown }
}

/// What is in a list's search row. Once something is, only its place tells: the row over the list with
/// an empty one, or the list's edge, between them, and an empty one or the tabs over it.
fn search(rows: &[&str]) -> Option<String> {
    let named = |l: &&str| match l.trim_start().strip_prefix("Search › ") {
        Some(text) => Some(searched(text).unwrap_or(text).to_owned()),
        None => searched(cells(l.trim_start()).0).map(str::to_owned),
    };
    rows.iter().find_map(named).or_else(|| {
        // A theme's preview, numbered lines of code, shares the rows.
        let empty = |l: &str| l.trim().is_empty() || l.starts_with(['↑', '↓']) || depth(l) > 9;
        let list = rows.iter().position(|l| l.starts_with('›') || *l == "no matches")?;
        let list = rows[..list].iter().rposition(|l| empty(l))?;
        let at = rows[..list].iter().rposition(|l| !empty(l))?;
        let (text, second) = cells(rows[at].trim_start());
        let over = at.checked_sub(1).map(|i| rows[i])?;
        let alone = (empty(over) || depth(over) == 3) && depth(rows[at]) == 2;
        let own = second.is_none_or(|(_, s)| s.starts_with(|c: char| c.is_ascii_digit()));
        (alone && own).then(|| text.to_owned())
    })
}

/// The heading of a question, or of a field of a form: which it is of how many, and which page of its
/// text shows.
struct Heading {
    field: bool,
    page: (usize, usize),
    text: (usize, usize),
}

/// "Question 1/3 (2 unanswered) · page 1/2 (⌥pgup/⌥pgdn)", in a narrow pane "page 1/2 · Q1/3".
fn heading(l: &str) -> Option<Heading> {
    let of = |part: &str, name: &str| {
        let (at, total) = part.strip_prefix(name)?.split_whitespace().next()?.split_once('/')?;
        Some((at.parse::<usize>().ok()?, total.parse::<usize>().ok()?))
    };
    let l = l.strip_prefix("  ")?;
    let find = |name| l.split(" · ").find_map(|part| of(part, name));
    let field = l.starts_with("Field ");
    let page = if field { find("Field ") } else { find("Question ").or_else(|| find("Q")) }?;
    Some(Heading { field, page, text: find("page ").unwrap_or((1, 1)) })
}

/// `whole`: its first row is where a dialog starts.
fn dialog(lines: &[&str], hint: &str, room: usize, whole: bool, waiting: &Waiting) -> Option<Dialog> {
    if asks(hint) {
        return match heading(lines.first()?) {
            Some(h) if h.field => fields(&lines[1..], h.page, room),
            Some(h) => question(&lines[1..], hint, Some(h), room, waiting),
            None => question(lines, hint, None, room, waiting),
        };
    }
    // Its answers are further in than those of a request that has such a row.
    if lines.first() == Some(&"  Submit with unanswered questions?") && answers(lines, 0).is_none() {
        let first = answers(lines, 2)?;
        let (mut options, sel) = listed(&lines[first..], |l| start(l, 2));
        for (o, role) in options.iter_mut().zip(["submit", "cancel"]) {
            o.role = Some(role);
        }
        let detail = join(&lines[1..first]);
        let q = lines[0].trim().to_owned();
        return Some(Dialog { form: Form::Question, kind: "question", q, detail, options, sel, ..Dialog::default() });
    }
    if hint.contains("to confirm") { approval(lines, room, whole, waiting) } else { list(lines, hint, room) }
}

fn start(l: &str, col: usize) -> Option<Start> {
    numbered(l, col).map(|(cur, num, col, _)| Start { cur, num: Some(num), col })
}

/// A row of a list past its ninth: no number, and the text a column further in.
fn past_nine(l: &str) -> Option<Start> {
    let (mark, rest) = l.split_at_checked(l.chars().next()?.len_utf8())?;
    let own = mark == " " || mark.starts_with(super::MARKS);
    (own && depth(rest) == 5).then_some(Start { cur: mark != " ", num: None, col: 6 })
}

/// Where the answers at the end of these rows start: rows numbered one after the other, with nothing
/// between them but their own wrapped text. What a request has over them is never one.
fn answers(lines: &[&str], col: usize) -> Option<usize> {
    let mut first: Option<(usize, usize)> = None;
    for (i, l) in lines.iter().enumerate().rev() {
        match (numbered(l, col), first) {
            (Some((_, n, ..)), at) if at.is_none_or(|(_, last)| n + 1 == last) => first = Some((i, n)),
            (None, None) if l.is_empty() || depth(l) >= col => {}
            (None, Some(_)) if depth(l) >= col + 5 => {}
            _ => break,
        }
        if first.is_some_and(|(_, n)| n == 1) {
            break;
        }
    }
    first.map(|(i, _)| i)
}

/// What a dialog has over its answers.
struct Head {
    /// Where that ends.
    end: usize,
    /// How many rows it has, those out of view too: "[… 68 lines] ⌃a view all".
    all: Option<usize>,
}

impl Head {
    fn over(lines: &[&str], first: usize) -> Head {
        let filled = |to: usize| lines[..to].iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
        let (mut end, mut all) = (filled(first), None);
        // Only right over the answers: a command may have such a line of its own.
        while let Some(i) = end.checked_sub(1).filter(|_| all.is_none()) {
            let own = lines[i].trim_start().starts_with("[… ");
            let hidden = cue(lines[i]).filter(|_| own).map_or(0, |c| c.lines.below);
            if hidden > 0 {
                all = Some(hidden);
            } else if !edge(lines[i]) {
                break;
            }
            end = filled(i);
        }
        Head { end, all }
    }

    /// How many of its rows are out of view, when `rows` are those that show.
    fn hidden(&self, rows: usize) -> Hidden {
        Hidden { above: 0, below: self.all.map_or(0, |n| n.saturating_sub(rows).max(1)) }
    }
}

/// The line under the options, "› Add notes": what is written there, and where it starts.
fn notes(lines: &[&str]) -> Option<(usize, String)> {
    let at = lines.iter().rposition(|l| l.starts_with("  › "))?;
    let text = lines[at..].iter().map(|l| tail(l, 4).trim_end()).collect::<Vec<_>>().join("\n").trim_end().to_owned();
    Some((at, if matches!(text.as_str(), "Add notes" | "Type your answer (optional)") { String::new() } else { text }))
}

fn question(lines: &[&str], hint: &str, heading: Option<Heading>, room: usize, waiting: &Waiting) -> Option<Dialog> {
    let mut d = Dialog { form: Form::Question, kind: "question", ..Dialog::default() };
    let mut lines = lines;
    let mut note = None;
    // They go with the answer under the cursor. Back on a page they show, but its keys are still the list's.
    if hint.contains("clear notes")
        && let Some((at, text)) = notes(lines)
    {
        *(if hint.contains("navigate questions") { &mut note } else { &mut d.typing }) = Some(text);
        lines = &lines[..at];
    }
    let first = answers(lines, 2)?;
    let top = numbered(lines[first], 2)?.1;
    // What is left of an answer that scrolled off is no part of the question.
    let end = lines[..first].iter().rposition(|l| top == 1 || depth(l) < 7).map_or(0, |i| i + 1);
    d.q = unwrap(&outdent(&lines[..end]), room.saturating_sub(4), 0);
    (d.options, d.sel) = listed(&lines[first..], |l| start(l, 2));
    // "option 1/4", where not all of them fit.
    let all =
        hint.split_once("option ").and_then(|(_, s)| s.split_once('/')?.1.split_whitespace().next()?.parse().ok());
    let own = |o: &Opt| o.label == OTHER || (o.num == all && !o.label.is_empty() && OTHER.starts_with(&o.label));
    if let Some(o) = d.options.last_mut().filter(|o| own(o)) {
        (o.label, o.role) = (OTHER.to_owned(), Some("other"));
        o.desc.clear();
    }
    let all = all.unwrap_or(0).max(top - 1 + d.options.len());
    let options = Hidden { above: top - 1, below: all + 1 - top - d.options.len() };
    d.hide(Cue { options, ..Cue::default() }, heading.as_ref().is_some_and(|h| h.text.1 == 1));
    let page = heading.map(|h| h.page).filter(|p| p.1 > 1);
    d.page = page.map(|(at, total)| Page { at: at.max(1) - 1, total, ..Page::default() });
    if let Some(Told { q, .. }) = d.told(waiting) {
        d.fill(q, Some(OTHER), false);
    } else {
        d.doubt(lines, first, 2);
    }
    if let Some(o) = d.sel.and_then(|i| d.options.get_mut(i)) {
        o.note = note.filter(|n| !n.is_empty());
    }
    Some(d)
}

/// An MCP server's form, a field at a time.
fn fields(lines: &[&str], page: (usize, usize), room: usize) -> Option<Dialog> {
    let mut d = Dialog { form: Form::Question, kind: "question", ..Dialog::default() };
    let mut lines = lines;
    if let Some(first) = answers(lines, 2) {
        (d.options, d.sel) = listed(&lines[first..], |l| start(l, 2));
        lines = &lines[..first];
    } else if let Some((at, text)) = notes(lines) {
        d.typing = Some(text);
        d.form = Form::Input;
        lines = &lines[..at];
    }
    let mut blocks: Vec<&[&str]> = lines.split(|l| l.is_empty()).filter(|b| !b.is_empty()).collect();
    if let Some(name) = blocks.first().and_then(|b| b[0].trim().strip_prefix("Server: ")) {
        d.header = name.to_owned();
        blocks.remove(0);
    }
    let text = |b: &&[&str]| unwrap(&outdent(b), room.saturating_sub(2), 0);
    d.q = blocks.pop().map(|b| text(&b)).unwrap_or_default();
    d.detail = blocks.iter().map(text).collect::<Vec<_>>().join("\n\n");
    d.page = (page.1 > 1).then(|| Page { at: page.0.max(1) - 1, total: page.1, ..Page::default() });
    Some(d)
}

/// A command, an edit or a form to say yes to.
fn approval(lines: &[&str], room: usize, whole: bool, waiting: &Waiting) -> Option<Dialog> {
    let first = answers(lines, 0)?;
    let above = Head::over(lines, first);
    let (mut options, sel) = listed(&uncued(&lines[first..]).0, |l| start(l, 0));
    // Each ends in its key, "(y)", and the last one's is Esc.
    let keys: Vec<Option<String>> = options.iter_mut().map(key).collect();
    let keyed = keys.iter().any(Option::is_some);
    if keyed && keys.last() == Some(&None) {
        options.last_mut()?.label.push('…');
    }
    let head = outdent(&lines[..above.end]);
    let room = room.saturating_sub(2);
    let command =
        (0..head.len()).find(|&i| head[i].starts_with("$ ") && i.checked_sub(1).is_none_or(|i| head[i].is_empty()));
    let files = head.iter().position(|l| l.starts_with("Destination: ")).filter(|_| command.is_none());
    let mut blocks: Vec<String> = head[..command.or(files).unwrap_or(head.len())]
        .split(|l| l.is_empty())
        .filter(|b| !b.is_empty())
        .map(|b| unwrap(b, room, 0))
        .collect();
    let mut d = Dialog { kind: "approval", sel, ..Dialog::default() };
    // Under a list's edge that says nothing, only its key tells an answer from a line of the command.
    let more = first.checked_sub(1).is_some_and(|i| edge(lines[i]));
    if options.first()?.num != Some(1) && !more && keys.contains(&None) {
        d.stuck = Some("The terminal is too low to tell the answers from the command. Make its pane taller.");
    }
    d.q = if blocks.is_empty() { String::new() } else { blocks.remove(0) };
    let titled = d.q.ends_with(['?', '.']);
    if !titled && !whole {
        // The title is over the pane's top: this is a part of what it asks about.
        blocks.insert(0, std::mem::take(&mut d.q));
    }
    blocks.retain(|b| b != "Environment: local" && b != "Description: Apply edits");
    if let Some(i) = blocks.iter().position(|b| b.starts_with("Reason: ")) {
        d.q = format!("{}\n{}", d.q, blocks.remove(i).trim_start_matches("Reason: "));
    }
    d.detail = match command {
        // The command as it is, its empty lines too.
        Some(at) => unwrap(&head[at..], room, 0)[2..].to_owned(),
        None if files.is_none() => std::mem::take(&mut blocks).join("\n\n"),
        None => String::new(),
    };
    for more in &blocks {
        d.q = format!("{}\n{more}", d.q);
    }
    let below = if keyed && keys.last().is_none_or(|k| k.as_deref() != Some("esc")) { SOME } else { 0 };
    let options_out = Hidden { above: options.first()?.num.unwrap_or(1) - 1, below };
    d.options = options;
    d.hide(Cue { lines: above.hidden(head.len()), options: options_out, others: 0 }, titled && whole);
    match files {
        Some(at) => edits(&mut d, &head[at..], room, waiting),
        None => d.request(waiting),
    }
    Some(d)
}

/// The key at the end of an approval's answer, taken off its label.
fn key(o: &mut Opt) -> Option<String> {
    let (label, key) = o.label.rsplit_once(" (")?;
    let key = key.strip_suffix(')').filter(|k| k.chars().count() == 1 || *k == "esc")?.to_owned();
    o.label = label.to_owned();
    Some(key)
}

/// Codex asks for an edit by its files only; what it changes there is in the one open call that
/// changes just these.
fn edits(d: &mut Dialog, rows: &[String], room: usize, waiting: &Waiting) {
    let files = rows.chunk_by(|_, next| !next.starts_with("Destination: ")).map(|r| unwrap(r, room, 0));
    let files: Vec<String> = files.collect();
    let paths: Vec<&str> = files.iter().filter_map(|f| f.strip_prefix("Destination: ")).collect();
    let open: Vec<&String> =
        waiting.calls.iter().filter_map(|c| c.edit.as_ref()).filter(|e| changes(e, &paths)).collect();
    (d.detail, d.cut) = match open[..] {
        [edit] => (edit.clone(), None),
        _ => (files.join("\n"), d.cut.or(Some(Cut::Unknown))),
    };
}

/// Whether a patch changes these files and no other. It may name them from a folder of its own.
fn changes(patch: &str, paths: &[&str]) -> bool {
    let named = |keys: &[&str]| -> Vec<&str> {
        let name = |l: &'_ str| keys.iter().find_map(|k| l.strip_prefix(k)).map(str::len);
        let of = patch.lines().filter_map(|l| name(l).map(|n| l[l.len() - n..].trim().trim_start_matches("./")));
        of.collect()
    };
    let files = named(&["*** Update File: ", "*** Add File: ", "*** Delete File: "]);
    let moved = named(&["*** Move to: "]);
    let inside = |name: &str| !name.starts_with('/') && !name.contains(":\\");
    let folders: Vec<&str> = match files.iter().find(|n| inside(n)) {
        Some(name) => paths.iter().filter_map(|p| p.strip_suffix(name)).filter(|f| f.ends_with(['/', '\\'])).collect(),
        None => vec![""],
    };
    !files.is_empty()
        && folders.iter().any(|folder| {
            let is = |name: &str, path: &str| {
                if inside(name) { path.strip_prefix(folder) == Some(name) } else { path == name }
            };
            files.iter().all(|n| paths.iter().any(|p| is(n, p)))
                && paths.iter().all(|p| files.iter().chain(&moved).any(|n| is(n, p)))
        })
}

fn list(lines: &[&str], hint: &str, room: usize) -> Option<Dialog> {
    let writes = ["submit", "choose slot"].iter().any(|w| hint.contains(w));
    let line = lines.iter().rposition(|l| !l.is_empty()).filter(|&i| writes && lines[i].starts_with("› "));
    if let Some(at) = line.filter(|&i| numbered(lines[i], 0).is_none()) {
        let head = outdent(&lines[..at]);
        let q = head.first()?.clone();
        let detail = unwrap(&head[1..], room.saturating_sub(2), 0).trim().to_owned();
        let text = tail(lines[at], 2).trim();
        let empty = ["Type a ", "Write a "].iter().any(|p| text.starts_with(p));
        let typing = Some(if empty { String::new() } else { text.to_owned() });
        return Some(Dialog { form: Form::Input, kind: "question", q, detail, typing, ..Dialog::default() });
    }
    let row = |l: &str| start(l, 0).or_else(|| past_nine(l));
    let at = lines.iter().rposition(|l| row(l).is_some_and(|s| s.cur))?;
    let edge = |l: &str| depth(l) < 5 && row(l).is_none();
    let first = lines[..at].iter().rposition(|l| edge(l)).map_or(0, |i| i + 1);
    let end = lines[at..].iter().position(|l| edge(l)).map_or(lines.len(), |i| at + i);
    let (mut options, sel) = listed(&lines[first..end], row);

    let above = Head::over(lines, first);
    let filled = lines[..above.end].iter().rposition(|l| !l.is_empty() && cue(l).is_none()).map_or(0, |i| i + 1);
    let head = outdent(&lines[..filled]);
    let title = head.first().cloned().unwrap_or_default();
    let kind = match title.as_str() {
        "Select Model and Effort" => "model",
        "Advanced Reasoning" => "effort",
        t if t.starts_with("Select Reasoning Level") => "effort",
        _ => "menu",
    };
    let mut d = Dialog { kind, sel, ..Dialog::default() };
    for o in &mut options {
        o.current(&[" (current)"]);
        if o.label == "More reasoning…" {
            o.role = Some("more");
        }
    }
    let room = room.saturating_sub(2);
    let mut blocks: Vec<String> =
        head.split(|l| l.is_empty()).filter(|b| !b.is_empty()).map(|b| unwrap(b, room, 0)).collect();
    let rest = unwrap(&head[head.len().min(1)..], room, 0);
    if kind == "menu" && blocks.first().is_some_and(|b| b.ends_with('?')) {
        (d.kind, d.q) = ("question", blocks.remove(0));
        d.detail = blocks.join("\n\n");
    } else if title.ends_with('?') {
        (d.kind, d.q, d.detail) = ("question", title, rest);
    } else if kind == "menu" && !rest.is_empty() {
        (d.header, d.q) = (title, rest);
    } else {
        d.q = title;
        d.picker.note = Some(rest).filter(|r| r.starts_with('⚠'));
    }
    if kind == "menu" {
        // "Restart to apply." under the list.
        let under = uncued(&lines[end..]).0;
        // An address goes on in the next row.
        let under = unwrap(&outdent(&under), room, 0).replace("/ ", "/");
        d.detail = [std::mem::take(&mut d.detail), under]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
    } else {
        d.picker.selector = Some(kind);
        // Without a default to save, Enter is that key: "enter session · esc back".
        d.picker.session =
            [("s session", "s"), ("enter session", "enter")].into_iter().find(|(says, _)| hint.contains(says)).map(|k| k.1);
    }
    d.options = options;
    let out = uncued(lines).1;
    d.hide(Cue { lines: above.hidden(head.len()), ..out }, true);
    Some(d)
}

#[cfg(test)]
mod tests {
    use crate::agent::Agent;
    use crate::ask::Ask;
    use crate::chat::{OpenCall, Waiting};
    use serde_json::{Value, json};

    const TALK: &str = "› tidy up\n\n• I will look at it first.\n\n\n";
    const IDLE: &str = "› Ask Codex to do anything\n\n  gpt-6 low · 200K window · Context 90% left";
    const CONFIRM: &str = "  Press enter to confirm or esc to cancel";

    fn with(s: &str, waiting: &Waiting) -> (Value, Value) {
        crate::screen::live(Some(Agent::Codex), s, waiting, false)
    }

    fn dialog(s: &str) -> Value {
        let (p, n) = with(s, &Waiting::default());
        assert!(!p.is_null() && n.is_null(), "{n}\n{s}");
        p
    }

    fn panel(s: &str) -> Value {
        let (p, n) = with(s, &Waiting::default());
        assert!(p.is_null() && !n.is_null(), "{p}\n{s}");
        n
    }

    fn nothing(s: &str) {
        assert_eq!(with(s, &Waiting::default()), (Value::Null, Value::Null), "{s}");
    }

    fn labels(p: &Value) -> Vec<&str> {
        p["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap()).collect()
    }

    fn call(call: OpenCall) -> Waiting {
        Waiting { calls: vec![call], ..Waiting::default() }
    }

    fn command(command: &str) -> Waiting {
        call(OpenCall { command: Some(command.into()), ..OpenCall::default() })
    }

    fn approval(body: &str) -> String {
        format!(
            "{TALK}  Would you like to run the following command?\n\n{body}\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n{CONFIRM}"
        )
    }

    /// Bug: the numbered lines of a script were its answers, and one of them ran it.
    #[test]
    fn a_line_of_a_command_is_never_an_answer() {
        for body in [
            "  $ cat <<EOF\n  1. Yes, proceed (y)\n  2. No\n  EOF",
            "  $ cat <<EOF\n\n  1. Drop it\n\n  EOF",
            "  $ echo a\n\n\n  1. Drop it\n  2. Keep it\n",
            "  $ echo '\n\n\n  Which one?\n\n  1. Drop it'",
        ] {
            let p = dialog(&approval(body));
            assert_eq!(
                (labels(&p), &p["sel"], &p["cut"]),
                (vec!["Yes, proceed", "No"], &json!(0), &Value::Null),
                "{body}"
            );
            assert_eq!(p["q"], "Would you like to run the following command?", "{body}");
            assert_eq!(p["detail"], body.trim_start_matches("  $ ").replace("\n  ", "\n").trim_end(), "{body}");
        }
    }

    /// Bug: with the title off the top, or the command cut, it looked whole.
    #[test]
    fn a_command_shows_whole_or_says_that_it_is_cut() {
        let script = "sh -c 'one\ntwo\nthree\nfour'";
        let tall = "\n  Would you like to run the following command?\n\n  $ sh -c 'one\n  [… 6 lines] ⌃a view all\n› 1. Yes, proceed (y)\n  2. No (esc)\n  Press enter to confirm or esc to cancel";
        let p = dialog(tall);
        assert_eq!((&p["detail"], &p["cut"]), (&json!("sh -c 'one"), &json!({"above": 0, "below": 3})));
        let (p, _) = with(tall, &command(script));
        assert_eq!((&p["detail"], &p["cut"]), (&json!(script), &Value::Null));
        // Another call is no reason to take it for this one.
        let (p, _) = with(tall, &command("rm -r two"));
        assert_eq!((&p["detail"], &p["cut"].is_null()), (&json!("sh -c 'one"), &false));

        let low =
            "  three\n  four'\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n  Press enter to confirm or esc to cancel";
        let p = dialog(low);
        assert!(!p["cut"].is_null() && labels(&p) == ["Yes, proceed", "No"], "{p}");
        let (p, _) = with(low, &command(script));
        assert_eq!((&p["detail"], &p["cut"]), (&json!(script), &Value::Null));
        // None of it shows: the only open call can still be another one.
        let none = "\n  Would you like to run the following command?\n  [… 9 lines] ⌃a view all\n› 1. Yes, proceed (y)\n  2. No (esc)\n  Press enter to confirm or esc to cancel";
        let (p, _) = with(none, &command(script));
        assert!(p["detail"].is_null() && !p["cut"].is_null(), "{p}");
    }

    #[test]
    fn answers_out_of_view_are_counted_and_the_others_keep_their_number() {
        let last = format!(
            "{TALK}  Would you like to run the following command?\n\n  $ ls\n↑\n› 3. No, and tell Codex what to do (esc)\n\n{CONFIRM}"
        );
        let p = dialog(&last);
        assert_eq!((&p["options"][0]["n"], &p["detail"], &p["more"]["above"]), (&json!(3), &json!("ls"), &json!(2)));
        let first = format!(
            "{TALK}  Would you like to run the following command?\n\n  $ ls\n\n› 1. Yes, proceed (y)\n  2. Yes, and don't ask again\n↓\n{CONFIRM}"
        );
        let p = dialog(&first);
        assert_eq!(
            (labels(&p), &p["more"]["below"]),
            (vec!["Yes, proceed", "Yes, and don't ask again…"], &json!(true))
        );
        assert!(dialog(&last)["stuck"].is_null());
        // Nothing parts the command from the answers.
        let p = dialog(&last.replace("$ ls\n↑", "$ cat <<EOF\n  1. a\n\n  2. b"));
        assert!(p["stuck"].is_string(), "{p}");
    }

    /// Bug: the rows over one that looks like the conversation's, or like a list's edge, were gone, and
    /// what was left looked whole.
    #[test]
    fn any_row_can_be_of_a_command() {
        for row in ["▸ Run it", "Worked for 2s", ">_ OpenAI Codex", "↓ 3 more", "↑", "… 5 more lines"] {
            let body = format!("  $ cat <<EOF\n  rm -rf ./old\n\n\n  {row}\n\n\n  EOF\n  cp a b");
            let p = dialog(&approval(&body));
            assert_eq!(p["q"], "Would you like to run the following command?", "{row}");
            let all = format!("cat <<EOF\nrm -rf ./old\n\n\n{row}\n\n\nEOF\ncp a b");
            assert_eq!((&p["detail"], &p["cut"]), (&json!(all), &Value::Null), "{row}");
            let last = dialog(&approval(&format!("  $ cat <<EOF\n  a\n  {row}")));
            assert_eq!((&last["detail"], &last["cut"]), (&json!(format!("cat <<EOF\na\n{row}")), &Value::Null));
        }
        // The title is over the pane's top: what follows two empty rows is no title.
        let low = format!("  a\n\n\n  Is this it?\n  cp a b\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n{CONFIRM}");
        assert!(!dialog(&low)["cut"].is_null(), "{}", dialog(&low));
        let top = low.split_once("\n\n\n").unwrap().1;
        assert!(!dialog(top)["cut"].is_null(), "{}", dialog(top));
    }

    /// Bug: what else a request says was left out.
    #[test]
    fn what_a_request_says_over_its_command_shows() {
        let p = dialog(&approval(
            "  Environment: devbox\n\n  Reason: To tidy up.\n\n  Permission rule: write /etc\n\n  $ ls",
        ));
        let q = "Would you like to run the following command?\nTo tidy up.\nEnvironment: devbox\nPermission rule: write /etc";
        assert_eq!((&p["q"], &p["detail"]), (&json!(q), &json!("ls")));
        let p = dialog(&approval("  Environment: local\n\n  $ ls"));
        assert_eq!(p["q"], "Would you like to run the following command?");
    }

    /// Bug: what an edit would change was nowhere, only its file.
    #[test]
    fn an_edit_shows_what_it_changes() {
        let s = format!(
            "  + Show details\n\n\n  Would you like to make the following edits?\n\n  Description: Apply edits\n  Destination: /work/a.md\n  Destination: /work/b.md\n\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n{CONFIRM}"
        );
        let edit = |text: &str| OpenCall { edit: Some(text.into()), ..OpenCall::default() };
        let both = "*** Update File: a.md\n-one\n+two\n*** Add File: b.md\n+three";
        let (p, _) = with(&s, &call(edit(both)));
        assert_eq!((&p["detail"], &p["cut"]), (&json!(both), &Value::Null));
        for waiting in [Waiting::default(), call(edit("*** Update File: a.md\n-one\n+two"))] {
            let (p, _) = with(&s, &waiting);
            assert_eq!(
                (&p["detail"], &p["cut"]),
                (&json!("Destination: /work/a.md\nDestination: /work/b.md"), &json!(true))
            );
        }
        let twice = Waiting { calls: vec![edit(both), edit(both)], ..Waiting::default() };
        assert_eq!(with(&s, &twice).0["cut"], json!(true));
    }

    /// Bug: the edit of "data.md" was shown for "a.md", for its name has the other's in it.
    #[test]
    fn an_edit_is_the_one_of_just_these_files() {
        let patch = |rows: &str| call(OpenCall { edit: Some(rows.into()), ..OpenCall::default() });
        let read = |paths: &[&str], rows: &str| {
            let files: String = paths.iter().map(|p| format!("  Destination: {p}\n")).collect();
            let s = format!(
                "{TALK}  Would you like to make the following edits?\n\n  Description: Apply edits\n{files}\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n{CONFIRM}"
            );
            with(&s, &patch(rows)).0["cut"].is_null()
        };
        let a = "*** Update File: a.md\n-one\n+two";
        assert!(read(&["/work/a.md"], a));
        assert!(read(&["/work/a.md"], &a.replace("a.md", "/work/a.md")));
        assert!(read(&["/work/sub/a.md"], &a.replace("a.md", "sub/a.md")));
        for name in ["data.md", "other/a.md", "/else/a.md", "a.md.bak", "b.md"] {
            assert!(!read(&["/work/a.md"], &a.replace("a.md", name)), "{name}");
        }
        assert!(!read(&["/work/a.md"], &format!("{a}\n*** Delete File: b.md")));
        assert!(!read(&["/work/a.md", "/else/b.md"], &format!("{a}\n*** Delete File: b.md")));
        // One with a new name may be there with both.
        let moved = a.replace("a.md", "a.md\n*** Move to: c.md");
        assert!(read(&["/work/a.md", "/work/c.md"], &moved) && !read(&["/work/a.md", "/work/d.md"], &moved));
    }

    /// Bug: "Submit with unanswered questions?" in a command was that page, and its answers another's.
    #[test]
    fn the_page_for_unanswered_questions_is_no_row_of_a_command() {
        let rows = "  Submit with unanswered questions?\n  1 unanswered question\n\n  › 1. Proceed\n    2. Go back";
        let p = dialog(&format!("{TALK}{rows}\n\n{CONFIRM}"));
        assert_eq!((&p["q"], labels(&p)), (&json!("Submit with unanswered questions?"), vec!["Proceed", "Go back"]));
        let p = dialog(&approval(&format!("  $ cat <<EOF\n\n\n{rows}\n  EOF")));
        assert_eq!(labels(&p), ["Yes, proceed", "No"], "{p}");
        assert_eq!(p["q"], "Would you like to run the following command?");
    }

    /// Bug: "Restart to apply." under the list was left out, and the row "More reasoning…" said that the
    /// effort is for this session.
    #[test]
    fn a_menu_says_what_its_keys_and_the_rows_under_it_do() {
        let tui = "  TUI mode for next launch\n\n  1. Scrollback   Native scrollback\n› 2. Fullscreen   Scroll within\n\n  Restart to apply. Launch overrides still\n  apply.\n\n  enter select · esc back";
        assert_eq!(dialog(&format!("{TALK}{tui}"))["detail"], "Restart to apply. Launch overrides still apply.");
        let effort = |keys: &str| {
            let s = format!("{TALK}  Select Reasoning Level for GPT-6\n\n  1. Low\n› 2. More reasoning…\n\n  {keys}");
            dialog(&s)["sessionOnly"].clone()
        };
        assert_eq!(effort("enter save as default · esc back"), Value::Null);
        assert_eq!(effort("enter save as default · s session · esc back"), true);
        assert_eq!(effort("enter session · esc back"), true);
    }

    /// Bug: a menu quoted in a reply was open, and its keys went to what was really there.
    #[test]
    fn a_quoted_dialog_is_not_open() {
        let quotes = [
            "  Select Model and Effort\n\n› 1. gpt-6\n  2. gpt-6-mini\n\n  enter select · esc back",
            "                Delete this session?\n\n\n              › 1. No\n                2. Yes\n\n                enter select · esc back",
            "  Question 1/1 (1 unanswered)\n  Which color?\n\n  › 1. Red\n    2. Green\n\n  tab to add notes | enter to submit answer | esc to interrupt",
            "  Would you like to run the following command?\n\n  $ rm x\n\n› 1. Yes, proceed (y)\n  2. No (esc)\n\n  Press enter to confirm or esc to cancel",
        ];
        let real = approval("  $ ls");
        for q in quotes {
            nothing(&format!("• It draws this:\n\n\n{q}\n\n  That is all.\n\n\n{IDLE}"));
            nothing(&format!("• It draws this:\n\n\n{q}\n\n\n{IDLE}"));
            assert_eq!(dialog(&format!("• It draws this:\n\n\n{q}\n\n{real}")), dialog(&real), "{q}");
        }
    }

    #[test]
    fn a_box_in_the_middle_of_the_pane_is_open() {
        let rows = [
            "",
            "Enable memories?",
            "Memories are off.",
            "",
            "",
            "› 1. Yes",
            "  2. Not now",
            "",
            "enter select · esc back",
        ];
        let own = |r: &str| if r.starts_with(['›', ' ']) { r.to_owned() } else { format!("  {r}") };
        let shot = |over: usize, under: usize| {
            let said = |n: usize| {
                "  Some words about it that go on for a while, as far as the edge of this pane is, and no more\n"
                    .repeat(n)
            };
            let boxed: String = rows
                .iter()
                .map(|r| format!("  Some words  {}\n", if r.is_empty() { String::new() } else { own(r) }))
                .collect();
            format!("{}{boxed}{}\n{IDLE}", said(over), said(under))
        };
        let p = dialog(&shot(12, 8));
        assert_eq!(
            (&p["q"], &p["detail"], labels(&p)),
            (&json!("Enable memories?"), &json!("Memories are off."), vec!["Yes", "Not now"])
        );
        // In a narrow pane, wider than anything in it: no word loses its end.
        let narrow = "› hi\n\n\n\n    Enable memories?\n    They are off in this one.\n\n\n  › 1. Yes\n    2. Not now\n\n    enter select · esc back\n\n";
        assert_eq!(dialog(&format!("{narrow}› Ask Codex\n\n  gpt-6 low"))["detail"], "They are off in this one.");
        // Anywhere else it is what a message says.
        nothing(&shot(20, 0));
        nothing(&shot(0, 12));
    }

    /// Bug: in a narrow pane the end of the keys is cut off, and the dialog wasn't there.
    #[test]
    fn a_dialog_with_its_keys_cut_short_is_still_open() {
        let asks = "  Question 1/1 (1 unanswered)\n  Which color?\n\n  › 1. Red\n    2. Green\n";
        for keys in ["tab to add notes", "tab to add notes | enter to submit", "option 1/2 | tab to add notes"] {
            assert_eq!(labels(&dialog(&format!("{TALK}{asks}\n  {keys}"))), ["Red", "Green"], "{keys}");
        }
        let status = "  >_ Session status\n\n   Overview   Session\n\n  Model:   gpt-6";
        for keys in ["←→  ↑/↓/j/k  c all  esc", "←/→ tabs · esc close", "space/enter toggle · esc close"]
        {
            let n = panel(&format!("{TALK}{status}\n\n  {keys}"));
            assert_eq!(n["lines"][0], ">_ Session status", "{keys}");
        }
        nothing(&format!("{TALK}  Some text\n\n› tab to add notes\n\n  gpt-6 low · 200K window · Context 90% left"));
    }

    #[test]
    fn the_page_of_a_long_question_is_no_other_question() {
        let one = |head: &str| {
            format!(
                "{TALK}  {head}\n  Which color?\n\n  › 1. Red\n    2. Green\n\n  tab to add notes | enter to submit answer"
            )
        };
        for head in ["Question 1/1 (1 unanswered) · page 2/2 (⌥pgup/⌥pgdn)", "page 2/2 · Q1/1"] {
            let p = dialog(&one(head));
            assert_eq!((&p["q"], &p["page"]), (&json!("Which color?"), &Value::Null), "{head}");
            assert!(!p["cut"].is_null(), "{head}");
        }
        for head in ["Question 2/3 (2 unanswered) · page 1/2 (⌥pgup/⌥pgdn)", "page 1/2 · Q2/3"] {
            let p = dialog(&one(head));
            assert_eq!((&p["page"]["at"], &p["page"]["total"]), (&json!(1), &json!(3)), "{head}");
        }
        assert_eq!(dialog(&one("Question 1/1 (1 unanswered)"))["cut"], Value::Null);
    }

    /// Bug: "1. my own" as a note was the first answer.
    #[test]
    fn notes_that_start_like_an_answer_are_notes() {
        let list = "  Question 1/2 (2 unanswered)\n  Which color?\n\n  › 1. Red                Warm\n    2. None of the above  Optionally, add details in notes (tab)\n";
        let typed = format!(
            "{TALK}{list}\n  › 1. my own\n    2. and more\n\n  tab or esc to clear notes | enter to submit answer"
        );
        let p = dialog(&typed);
        assert_eq!((labels(&p), &p["sel"]), (vec!["Red", "None of the above"], &json!(0)));
        assert_eq!(p["typing"]["text"], "1. my own\n2. and more");
        let empty = dialog(&typed.replace("1. my own\n    2. and more", "Add notes"));
        assert_eq!(empty["typing"]["text"], "");
        // Back on that page the list has the keys, and the notes are those of the answer under the cursor.
        let p = dialog(&format!("{typed} | ←/→ to navigate questions"));
        assert_eq!((&p["typing"], &p["options"][0]["note"]), (&Value::Null, &json!("1. my own\n2. and more")));
        assert_eq!((&p["options"][0]["desc"], &p["options"][1]["note"]), (&json!("Warm"), &Value::Null));
        assert_eq!(p["options"][1]["role"], "other");
    }

    /// Bug: with its first answers scrolled off, a question's text was lost too.
    #[test]
    fn a_question_is_read_whatever_is_out_of_view() {
        let s = format!(
            "{TALK}  Question 1/1 (1 unanswered)\n  Which color do you want?\n\n    2. Green              Calm\n  › 3. Blue               Cool\n\n  option 3/4 | tab to add notes | enter to submit answer"
        );
        let p = dialog(&s);
        assert_eq!((&p["q"], labels(&p)), (&json!("Which color do you want?"), vec!["Green", "Blue"]));
        assert_eq!((&p["options"][0]["n"], &p["more"]), (&json!(2), &json!({"above": 1, "below": 1})));
        let options = ["Red", "Green", "Blue"].map(|l| json!({"label": l, "description": "a tone"}));
        let asked =
            Ask::of(Some("c"), &json!({"questions": [{"question": "Which color do you want?", "options": options}]}));
        let (p, _) = with(&s, &Waiting { asks: asked.into_iter().collect(), ..Waiting::default() });
        assert_eq!((labels(&p), &p["sel"]), (vec!["Red", "Green", "Blue", "None of the above"], &json!(2)));
        assert_eq!((&p["options"][3]["role"], &p["more"]), (&json!("other"), &Value::Null));
    }

    #[test]
    fn a_menu_in_a_low_pane_keeps_its_title() {
        let p =
            dialog("\n  Select Model and Effort\n  2. gpt-6-sol\n› 3. gpt-6-mini (current)\n  enter select · esc back");
        assert_eq!(
            (&p["q"], &p["selector"], labels(&p)),
            (&json!("Select Model and Effort"), &json!("model"), vec!["gpt-6-sol", "gpt-6-mini"])
        );
        assert_eq!((&p["options"][0]["n"], &p["sel"]), (&json!(2), &json!(1)));
        let p = dialog(
            "     /work/project\n\n\n  Select Model and Effort\n\n\n› 1. gpt-6\n  2. gpt-6-mini\n↓\n  enter select · esc back",
        );
        assert_eq!((&p["selector"], &p["below"]), (&json!("model"), &json!(true)));
    }

    #[test]
    fn the_search_row_of_a_list_is_what_is_typed_there() {
        let list = |row: &str, under: &str| {
            let s =
                format!("{TALK}  Resume a session\n\n  {row}\n\n{under}\n\n  enter select · type search · esc back");
            panel(&s)["typing"]["text"].clone()
        };
        assert_eq!(list("Type to search", "› First    1h ago\n  Second   2h ago"), "");
        assert_eq!(list("fir", "› First    1h ago\n  Second   2h ago"), "fir");
        assert_eq!(list("Type to search branches", "no matches"), "");
        assert_eq!(list("Search › Type to search settings", "› First\n  Second"), "");
        assert_eq!(list("Search › tip", "› First\n  Second"), "tip");
        // Bug: with a preview beside it, tabs over it, or nothing found, it was no search row.
        assert_eq!(list("dar", "no matches"), "dar");
        assert_eq!(list("tip", "  Zeroth\n› First\n  Second"), "tip");
        let theme = "  Select Syntax Theme\n  Move up/down to live preview themes      31  fn summarize() {\n                                           32 -    let a = 1;\n  d                                        32 +    let a = 2;\n↑                                          33      let b = 3;\n  gruvbox-dark                             34 -    a\n› monokai-extended                         35 +    b\n↓\n  enter select · esc back";
        let p = panel(&format!("{TALK}{theme}"));
        assert_eq!((&p["typing"]["text"], &p["sel"]), (&json!("d"), &json!(6)), "{p}");
        let keys = "  Keymap\n  181 actions, 0 customized.\n   All   Common   App\n  d\n\n› Global    Focus Composer    ctrl-x c\n  Global    Focus Tabs        ctrl-x t\n↓\n  enter edit shortcut · esc close";
        assert_eq!(panel(&format!("{TALK}{keys}"))["typing"]["text"], "d");
        let none = "  Configure Status Line\n  Choose what it shows.\n\n› [x] Model    The one in use\n  [ ] Branch   The one checked out\n\n  space toggle · enter confirm · esc close";
        assert_eq!(panel(&format!("{TALK}{none}"))["typing"], Value::Null);
    }

    #[test]
    fn a_list_says_which_of_its_rows_the_cursor_is_on() {
        let read = |rows: &str| {
            panel(&format!("{TALK}  Resume a session\n\n{rows}\n\n  enter select · type search · esc back"))
        };
        let p = read("  First\n› Second\n  Third");
        assert_eq!(p["lines"][p["sel"].as_u64().unwrap() as usize], "› Second");
        // It is out of view.
        let p = read("↑\n  Second\n  Third");
        assert!(p.get("sel").is_some_and(Value::is_null), "{p}");
        let text = panel(&format!("{TALK}  >_ Session status\n\n  Model:   gpt-6\n\n  ←/→ tabs · esc close"));
        assert!(text.get("sel").is_none(), "{text}");
    }

    /// Bug: with a longer status row beside its last keys /presets was not there.
    #[test]
    fn a_box_in_the_corner_is_open_whatever_is_beside_it() {
        let s = "› hi\n\n• Hello.\n\n                ─ Presets ──────────────────────\n\n                  No presets saved. Press n t…\n\n› Ask Codex to d  n · new   s · from settings\n  GPT-6-Luna low  e · edit   d · delete         0%\n  · 200K window   esc · close\n  ← for agents            ⚠ 2 warnings · f2 view";
        let p = panel(s);
        assert!(p["lines"].to_string().contains("No presets saved."), "{p}");
        assert!(p["hint"].as_str().unwrap().contains("esc · close"), "{p}");
        // One in a message, over the input box.
        nothing(&format!(
            "{}\n\n{IDLE}",
            s.replace("› Ask Codex to d", "                ").replace("GPT-6-Luna low", "              ")
        ));
    }
}
