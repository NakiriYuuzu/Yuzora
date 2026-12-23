//! Claude Code's dialogs. They take the place of its input box, under a rule across the screen, and
//! end in a paragraph of key hints. In a pane too short for one the rule and the top go first, and a
//! row over the hints says how many lines and answers are out of view.

use super::dialog::*;
use super::{Shown, composer, full_rule, is_rule, last_block, outdent, scroll_marker, scrolled, track};
use crate::agent::Agent;
use crate::chat::Waiting;
use serde_json::{Value, json};

const OTHER: &str = "Type something else";
/// The last answer to a plan.
const CHANGE: &str = "Tell Claude what to change";
const PROCEED: &str = " Would you like to proceed?";

pub(super) fn read(lines: &[&str], waiting: &Waiting) -> Shown {
    let idle = composer(Agent::Claude, lines).is_some();
    let mut lines = lines;
    let mut at: Vec<usize> = (0..lines.len()).filter(|&i| full_rule(lines[i])).collect();
    // A session with a name draws it on a rule of its own under everything.
    if at.last().is_some_and(|&i| i + 1 == lines.len()) {
        at.pop();
        lines = &lines[..lines.len() - 1];
        lines = &lines[..lines.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1)];
    }
    let rule = at.last().copied();
    // Its input box in a pane too low for the rule under it.
    let boxed =
        |i: usize| scrolled(lines[i]) == Some('↑') || lines.get(i + 1).is_some_and(|l| l.starts_with(['❯', '!']));
    if rule.is_some_and(boxed) {
        return Shown::Nothing;
    }
    let body = &lines[rule.map_or(0, |i| i + 1)..];
    let near = body.len().saturating_sub(6);
    let out = |l: &&str| cue(l).filter(|c| c.lines.above > 0 || c.others > 0);
    let cropped = body[near..].iter().rposition(|l| out(l).is_some()).map(|i| near + i);
    // /letter has its hint right under what it shows.
    let hinted = || Some(last_block(body)).filter(|&i| i > 0).unwrap_or(body.len().saturating_sub(1));
    let foot = cropped.map_or_else(hinted, |i| i + 1);
    let hint = join(&body[foot..]);
    let keys = hint.to_lowercase();
    if !(keys.contains("esc to") || keys.contains("enter to")) {
        let Some(edge) = rule.filter(|&i| !idle && lines[i].starts_with('▔')).map(|i| width(lines[i])) else {
            return Shown::Nothing;
        };
        return unhinted(body, edge).map_or_else(|| panel(body, ""), Shown::asked);
    }
    let screen = Screen {
        body: &body[..cropped.unwrap_or(foot)],
        over: &lines[..rule.unwrap_or(0)],
        keys,
        width: match rule {
            Some(i) => width(lines[i]),
            // The dashed rules cross the screen too; other rows stay out of the last column.
            None => {
                let across = |l: &&&str| l.starts_with('╌');
                let most = lines.iter().map(|l| width(l)).max().unwrap_or(0) + 1;
                lines.iter().find(across).map_or(most, |l| width(l))
            }
        },
        top: rule.is_some(),
        cue: cropped.and_then(|i| cue(body[i])),
        waiting,
    };
    match screen.dialog() {
        // Under a rule and a message in the conversation it only looks as if the box were there.
        Some(d) if !idle || d.sel.is_some() => Shown::asked(d),
        _ if idle => Shown::Nothing,
        _ => {
            // Requests and questions are under a thin rule, what the person opened is under a thick one.
            // Only the first two count what is out of view.
            let open = cropped.is_some() || !waiting.asks.is_empty() || !waiting.calls.is_empty();
            let asks = open && rule.is_none_or(|i| lines[i].starts_with('─'));
            let panel = panel(screen.body, &hint);
            if asks { panel.asks() } else { panel }
        }
    }
}

/// A list or a page nothing here takes apart, with the row its cursor is on and its own line to type in.
fn panel(body: &[&str], hint: &str) -> Shown {
    let (rows, keys) = (ungarlanded(body), hint.to_lowercase());
    let marked = |l: &str| l.trim_start().starts_with("❯ ");
    let mut cursors = rows.iter().filter(|l| marked(l)).map(|l| l.trim());
    let (first, several) = (cursors.next(), cursors.next().is_some());
    // The arrow in the last column says that there is more under it.
    let cut = rows.last().is_some_and(|l| l.ends_with("  ↓"));
    let shown = Shown::panel(&rows, hint);
    let shown = match first {
        // /memory marks its switch over the list too, whichever has the keys.
        Some(first) if several && keys.contains("space to toggle") => shown.cursor(|l| l.trim() == first),
        Some(_) => shown.cursor(marked),
        None if cut => shown.sel(None),
        None => shown,
    };
    let shown = if cut { shown.set("cut", true.into()) } else { shown };
    match line(&rows, &keys) {
        Some(typing) => shown.set("typing", typing),
        None => shown,
    }
}

/// What the panel's own line to type in holds: a search, or an answer behind ">". Null while the tabs
/// or the list have the keys.
fn line(rows: &[&str], keys: &str) -> Option<Value> {
    let tabs = keys.contains("←/→ to switch") && !keys.contains("↑/↓ to navigate");
    if tabs || keys.contains("/ to search") {
        return Some(Value::Null);
    }
    let text = rows.iter().enumerate().find_map(|(i, l)| {
        if l.trim_start().starts_with('⌕') {
            return searched(l).map(str::to_owned);
        }
        let own = l.strip_prefix("  >").filter(|t| t.is_empty() || t.starts_with(' '))?;
        let more = rows[i + 1..].iter().take_while(|l| !l.is_empty()).copied();
        let text = join(&std::iter::once(own).chain(more).collect::<Vec<_>>());
        Some(if text == "../other-project" { String::new() } else { text })
    })?;
    Some(json!({"text": text}))
}

/// The model and effort pickers in a pane that ends over their hint: the title is enough. The arrow in
/// the last column says that there is more of the panel.
fn unhinted(body: &[&str], edge: usize) -> Option<Dialog> {
    let whole = |l: &&'_ str| width(l) + 1 < edge;
    let rows: Vec<&str> = body
        .iter()
        .map(|l| l.strip_suffix(['↑', '↓']).filter(|_| !whole(l)).map_or(*l, str::trim_end))
        .skip_while(|l| l.is_empty())
        .collect();
    match rows.first()?.trim() {
        "Select model" => model(&rows, ""),
        "Effort" => effort(&rows[1..], ""),
        _ => None,
    }
}

/// Whether "s" takes the choice for this session only: both pickers say so in their hint, but not while
/// the cursor is on "More" or the hint is out of view.
fn session(keys: &str) -> Option<&'static str> {
    keys.contains("this session only").then_some("s")
}

/// What is in the place of the input box, taken apart.
struct Screen<'a> {
    body: &'a [&'a str],
    /// The rows over its rule.
    over: &'a [&'a str],
    keys: String,
    width: usize,
    /// Whether that rule shows.
    top: bool,
    /// The row that says what is out of view, in a pane too short for all of it.
    cue: Option<Cue>,
    waiting: &'a Waiting,
}

/// The rows without the lights it hangs over a panel in the holidays: they move eight times a second.
fn ungarlanded<'a>(rows: &[&'a str]) -> Vec<&'a str> {
    let lights =
        |l: &str| !l.is_empty() && l.chars().all(|c| c == ' ' || c == '●' || ('\u{2800}'..='\u{28ff}').contains(&c));
    let mut kept: Vec<&str> = Vec::new();
    for block in rows.chunk_by(|a, b| lights(a) == lights(b)) {
        if !(lights(block[0]) && block.iter().any(|l| l.contains('●'))) {
            // The blank rows above and below them are one gap.
            let gap = if kept.last().is_some_and(|l| l.is_empty()) {
                block.iter().take_while(|l| l.is_empty()).count()
            } else {
                0
            };
            kept.extend(&block[gap..]);
        }
    }
    kept
}

/// Whether answers follow the last one that shows: the CLI marks that row with an arrow, unless the
/// cursor is on it, and never asks with a single answer.
fn goes_on(rows: &[&str], col: usize) -> bool {
    let last = rows.iter().rev().find_map(|l| Some((l, numbered(l, col)?.1)));
    last.is_some_and(|(l, num)| num == 1 || l.chars().nth(col) == Some('↓'))
}

impl Screen<'_> {
    fn dialog(&self) -> Option<Dialog> {
        let (body, keys) = (self.body, self.keys.as_str());
        let head = body.iter().position(|l| !l.is_empty())?;
        if let Some(d) = self.written() {
            return Some(d);
        }
        let title = body[head].trim();
        let at = |col| body.iter().any(|l| numbered(l, col).is_some());
        // Cut off at its top it has no title to go by.
        let cropped = self.cue.is_some();
        if body[head..].iter().any(|l| *l == PROCEED || numbered(l, 1).is_some_and(|n| n.3 == CHANGE)) {
            return self.plan();
        }
        let picks_model = title == "Select model" || keys.contains("to expand") || keys.contains("to collapse");
        if picks_model || (cropped && keys.contains("this session only")) {
            return model(body, keys);
        }
        if title == "Effort" {
            return effort(&body[head + 1..], keys);
        }
        if at(1) || (title.ends_with('?') && depth(body[head]) == 1) {
            return self.approval(&body[head..]);
        }
        // "Switch model?" is a menu, and says so while the cursor is on an answer.
        let confirms = keys.contains("enter to confirm")
            && !keys.contains("ctrl+g")
            && body.iter().any(|l| numbered(l, 2).is_some_and(|n| n.0));
        let ticks = body.iter().any(|l| numbered(l, 2).is_some_and(|n| tick(n.3).is_some()));
        if title.starts_with("Ask  ") || title.starts_with("Ask · ") || ticks || (cropped && at(2) && !confirms) {
            return self.question(&body[head..], head > 0);
        }
        menu(&body[head..], keys, self.width)
    }

    /// An answer of the person's own that is longer than the pane: its end is all that shows. Which
    /// question it is for, the call says, when it has only one.
    fn written(&self) -> Option<Dialog> {
        let hidden = self.cue.map(|c| c.lines).filter(|l| l.above > 0 && self.keys.contains("ctrl+g"))?;
        let [ask] = &self.waiting.asks[..] else { return None };
        let [q] = &ask.questions[..] else { return None };
        let mut rows = self.body;
        if q.multi && rows.last().is_some_and(|l| tail(l, 7) == "Submit") {
            rows = &rows[..rows.len() - 1];
        }
        if rows.iter().any(|l| !l.is_empty() && depth(l) < 7) {
            return None;
        }
        let text = rows.iter().map(|l| tail(l, 7)).collect::<Vec<_>>().join("\n");
        let own = Opt { label: OTHER.into(), role: Some("other"), num: Some(q.options.len() + 1), ..Opt::default() };
        let mut d = Dialog { form: Form::Question, kind: "question", options: vec![own], ..Dialog::default() };
        d.sel = Some(0);
        d.fill(q, Some(OTHER), false);
        (d.typing, d.cut) = (Some(text), Some(Cut::Lines(hidden)));
        Some(d)
    }

    /// `gap`: an empty row is over it, so what is left starts with the question or its title.
    fn question(&self, body: &[&str], gap: bool) -> Option<Dialog> {
        let (body, rows) = uncued(body);
        let mut cue = Cue { options: rows.options, ..self.cue.unwrap_or_default() };
        let number = |l: &&str| numbered(l, 2).map(|n| n.1);
        let first = body
            .iter()
            .rposition(|l| number(l) == Some(1))
            .or_else(|| body.iter().position(|l| number(l).is_some()))?;
        let mut d = Dialog { form: Form::Question, kind: "question", ..Dialog::default() };
        let mut top = 0;
        if let Some(name) = body[0].trim().strip_prefix("Ask · ") {
            d.header = name.trim().to_owned();
            top = 1;
        } else if body[0].starts_with("  Ask  ") {
            top = body.iter().position(|l| l.is_empty()).unwrap_or(1);
            // Those with no room left are in the next row, not one that is cut in the middle.
            let tabs: Vec<(String, bool)> = body[..top]
                .iter()
                .flat_map(|l| l.strip_prefix("  Ask  ").unwrap_or(l).split("   "))
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(|t| t.strip_suffix(" ✔").map_or((t.to_owned(), false), |t| (t.to_owned(), true)))
                .collect();
            let at = tabs.iter().position(|(_, done)| !done).filter(|&i| i + 1 < tabs.len()).unwrap_or(0);
            d.page = Some(Page { at, total: tabs.len(), tabs, review: false, guessed: true });
        }
        let head = body.get(top..first)?;
        let whole = top > 0 || gap && head.iter().any(|l| !l.is_empty());
        if whole {
            cue.lines = Hidden::default();
        }
        let quoted: Vec<&str> =
            head.iter().map(|l| l.strip_prefix("  │").map_or(*l, |t| t.strip_prefix(' ').unwrap_or(t))).collect();
        let multi = body[first..].iter().any(|l| numbered(l, 2).is_some_and(|n| tick(n.3).is_some()));
        // The width of each row, and those that go on from it.
        let mut rows: Vec<(usize, Vec<&str>)> = Vec::new();
        for l in &body[first..] {
            let button = |l: &str| multi && l.chars().take(7).all(|c| matches!(c, ' ' | '❯'));
            let role = match tail(l, 7) {
                "Submit" if button(l) => Some("submit"),
                "Next" if button(l) => Some("next"),
                _ => None,
            };
            if let Some((cur, num, _, text)) = numbered(l, 2) {
                let (checked, text) = tick(text).map_or((None, text), |(on, t)| (Some(on), t));
                if cur {
                    d.sel = Some(d.options.len());
                }
                d.options.push(Opt { label: text.to_owned(), checked, num: Some(num), ..Opt::default() });
                rows.push((width(l), Vec::new()));
            } else if let Some(role) = role {
                if l.contains('❯') {
                    d.sel = Some(d.options.len());
                }
                d.options.push(Opt { label: tail(l, 7).to_owned(), role: Some(role), ..Opt::default() });
                rows.push((width(l), Vec::new()));
            } else if !l.is_empty()
                && let Some((_, more)) = rows.last_mut()
            {
                more.push(l);
            }
        }
        if d.options.first().is_some_and(|o| o.label == "Submit answers") {
            return Some(review(d, &quoted, cue));
        }
        d.q = unwrap(&outdent(&quoted), self.width.saturating_sub(6), 0);
        d.multi = multi;
        let last = d.options.iter().rposition(|o| o.num.is_some())?;
        // The last answer is the CLI's own: what is written there takes the place of its label. In a low
        // pane it can be out of view.
        let typing = self.keys.contains("ctrl+g");
        d.hide(cue, self.top || whole);
        let own = (typing || d.more.is_none_or(|m| m.below == 0)).then_some(last);
        for (i, (o, (wide, more))) in d.options.iter_mut().zip(&mut rows).enumerate() {
            if Some(i) == own {
                continue;
            }
            // A label too long for its row goes on in the next one, in the column of what it means.
            while let Some(next) = more.first().map(|l| l.trim())
                && next.starts_with(char::is_lowercase)
                && *wide + 1 + width(next.split(' ').next().unwrap_or("")) > self.width.saturating_sub(2)
            {
                o.label = join(&[o.label.as_str(), next]);
                *wide = width(more.remove(0));
            }
            o.desc = join(more);
            o.current(&[" ✔"]);
        }
        if let Some(own) = own {
            let mut text = vec![d.options[own].label.as_str()];
            text.extend(rows[own].1.iter().map(|l| l.trim()));
            // One given before has the mark of the current answer after it.
            let given = text.last().and_then(|l| l.strip_suffix('✔')).filter(|_| !multi);
            if let Some(l) = given {
                *text.last_mut()? = l.trim_end();
            }
            let given = given.map(|_| true);
            let text = if join(&text) == OTHER { String::new() } else { text.join("\n").trim_end().to_owned() };
            let o = &mut d.options[own];
            o.checked = o.checked.or(given);
            *o = Opt { label: OTHER.into(), desc: text.clone(), role: Some("other"), ..o.clone() };
            if typing {
                o.desc.clear();
                d.typing = Some(text);
            }
        }
        if let Some(Told { ask, at, q }) = d.told(self.waiting) {
            d.fill(q, Some(OTHER), false);
            match &mut d.page {
                Some(page) => {
                    (page.at, page.guessed) = (at, false);
                    let total = ask.questions.len() + 1;
                    if page.total != total {
                        *page = Page { at, total, ..Page::default() };
                    }
                }
                // The tabs are out of view; the last one is the review.
                None if ask.questions.len() > 1 => {
                    d.page = Some(Page { at, total: ask.questions.len() + 1, ..Page::default() });
                }
                None => {}
            }
        } else {
            d.doubt(&body, first, 2);
        }
        Some(d)
    }

    /// A plan to approve; the last answer is a line for what to change in it.
    fn plan(&self) -> Option<Dialog> {
        let body = self.body;
        let start = |l: &str| numbered(l, 1).map(|(cur, num, col, _)| Start { cur, num: Some(num), col });
        let first = body.iter().position(|l| start(l).is_some())?;
        let last = first + body[first..].iter().rposition(|l| start(l).is_some())?;
        let more = goes_on(&body[first..], 1);
        let (mut options, sel) = listed_plain(&body[first..if more { body.len() } else { last }], start);
        let mut d = Dialog { form: Form::Question, kind: "approval", header: "Plan".into(), ..Dialog::default() };
        d.q = PROCEED.trim().into();
        d.sel = sel;
        if !more {
            let (cur, num, col, _) = numbered(body[last], 1)?;
            let hint = |l: &&&str| !l.contains("to approve with this feedback");
            let rows: Vec<&str> = body[last..].iter().take_while(hint).map(|l| tail(l, col)).collect();
            let text = rows.join("\n").trim().to_owned();
            let said = if join(&rows) == CHANGE { String::new() } else { text };
            let desc = if cur { String::new() } else { said.clone() };
            if cur {
                d.sel = Some(options.len());
                d.typing = Some(said);
            }
            options.push(Opt { label: CHANGE.into(), desc, role: Some("other"), num: Some(num), ..Opt::default() });
        }
        d.options = options;
        // The plan is over the rule, between two dashed ones; a long one starts off the screen.
        let mut dashed = self.over.iter().enumerate().rev().filter(|(_, l)| l.starts_with('╌')).map(|(i, _)| i);
        let end = dashed.next();
        let begin = dashed.next();
        if let Some(end) = end {
            d.detail = outdent(&self.over[begin.map_or(0, |i| i + 1)..end]).join("\n");
        }
        let mut cue = self.cue.unwrap_or_default();
        cue.options = Hidden {
            above: d.options.first()?.num.map_or(0, |n| n.saturating_sub(1)),
            below: if more { SOME } else { 0 },
        };
        if begin.is_some() {
            cue.lines = Hidden::default();
        }
        d.hide(cue, begin.is_some());
        let written = self.waiting.calls.iter().rev().find_map(|c| c.plan.as_deref());
        if let Some(plan) = written.filter(|_| d.cut.is_some()) {
            (d.detail, d.cut) = (plan.trim_end().to_owned(), None);
        }
        Some(d)
    }

    /// "Bash command", "Edit file", "Fetch", …: what it is about, the command or the change between
    /// dashed rules, the question and its answers. A folder to trust looks alike, without numbers.
    fn approval(&self, body: &[&str]) -> Option<Dialog> {
        let mut cue = self.cue.unwrap_or_default();
        // The first line to go is the rule over the title.
        let cropped = cue.lines.above > 1;
        let under = body.iter().rposition(|l| l.starts_with('╌')).map_or(0, |i| i + 1);
        let numbers = || (under..body.len()).filter(|&i| numbered(body[i], 1).is_some());
        let one = body.iter().rposition(|l| numbered(l, 1).is_some_and(|n| n.1 == 1));
        let first = match one.or_else(|| numbers().next()) {
            Some(i) => i,
            None => last_block(&body[..body.iter().rposition(|l| l.starts_with(" ❯ "))?]),
        };
        let (mut options, sel) = listed_plain(&body[first..], |l| match numbered(l, 1) {
            Some((cur, num, col, _)) => Some(Start { cur, num: Some(num), col }),
            None => {
                (l.starts_with(" ❯ ") || depth(l) == 3).then_some(Start { cur: l.contains('❯'), num: None, col: 3 })
            }
        });
        let mut d = Dialog { kind: "approval", ..Dialog::default() };
        // A folder's title is its question.
        let title = Some(body[0].trim()).filter(|_| !cropped);
        let asks = title.is_some_and(|t| t.ends_with('?'));
        // Tab on Yes or No opens a line for what to add; it is written behind the answer.
        if !self.keys.contains("tab to amend")
            && !asks
            && let Some(o) = sel.map(|i| &mut options[i])
            && let Some(num) = o.num
            && let Some((answer, said)) = o.label.split_once(", ")
            && (answer == "No" || (answer == "Yes" && num == 1))
        {
            d.typing = Some(if said.starts_with("and tell Claude") { String::new() } else { said.to_owned() });
            o.label = answer.to_owned();
        }
        // No comes last.
        if self.cue.is_some()
            && (goes_on(&body[first..], 1) || !options.last().is_some_and(|o| o.label.starts_with("No")))
        {
            cue.options.below = SOME;
        }
        cue.options.above = options.first()?.num.map_or(0, |n| n.saturating_sub(1));
        (d.options, d.sel) = (options, sel);
        let room = self.width.saturating_sub(2);
        let head = body.get(usize::from(!cropped)..first)?;
        if asks {
            d.q = title?.to_owned();
            d.detail = unwrap(&outdent(head), room, 0);
            return Some(d);
        }
        let dashed: Vec<usize> = (0..head.len()).filter(|&i| head[i].starts_with('╌')).collect();
        let (about, code, asks) = match dashed[..] {
            [a, .., b] => (&head[..a], &head[a + 1..b], &head[b + 1..]),
            [b] => (&head[..0], &head[..b], &head[b + 1..]),
            // With its rules out of view what is left over the question is a warning.
            _ if cropped => (&head[..0], &head[..0], head),
            _ => {
                let end = head.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
                let last = last_block(&head[..end]);
                (&head[..0], &head[..last], &head[last..])
            }
        };
        d.header = title.unwrap_or("").to_owned();
        // A command of several lines has a gutter.
        let quoted = code.iter().any(|l| !l.is_empty()) && code.iter().all(|l| l.is_empty() || bare(l).is_some());
        d.detail = if quoted {
            command(&code.iter().map(|l| bare(l).unwrap_or("")).collect::<Vec<_>>(), room.saturating_sub(2))
        } else if title == Some("Bash command") {
            unwrap(&outdent(code), room, 0)
        } else {
            outdent(code).join("\n")
        };
        d.q = unwrap(&outdent(asks), room, 0);
        let about = unwrap(&outdent(about), room, 0);
        if !d.q.contains(&about) {
            d.q = format!("{about}\n{}", d.q);
        }
        // Between its two rules the request is whole, whatever is gone over them.
        let whole = dashed.len() > 1;
        if whole {
            cue.lines = Hidden::default();
        }
        d.hide(cue, whole || self.top);
        d.request(self.waiting);
        if d.cut.is_some()
            && let Some(text) = self.again(&d).or_else(|| self.file(&d.q))
        {
            (d.detail, d.cut) = (text, None);
        }
        Some(d)
    }

    /// The command with its start in the answer that allows it for good, "Yes, and don’t ask again for:
    /// python3 a.py *", and its end over the question.
    fn again(&self, d: &Dialog) -> Option<String> {
        let start = d.options.iter().find_map(|o| o.label.split_once(" again for: "))?.1.trim_end_matches('*');
        let rows: Vec<&str> = std::iter::once(start).chain(d.detail.lines().filter(|l| !l.trim().is_empty())).collect();
        Some(self.waiting.request(&rows)?.command.as_deref()?.trim_end().to_owned())
    }

    /// The change to the file a question names, from the transcript: "Do you want to create notes.md?"
    fn file(&self, q: &str) -> Option<String> {
        let asked = q.trim_end().strip_suffix('?')?;
        let name =
            ["edit to ", "create ", "overwrite "].iter().find_map(|verb| Some(asked.rsplit_once(verb)?.1.trim()))?;
        let call = self.waiting.request(&[name])?;
        let path = call.path.as_deref()?;
        let same = std::path::Path::new(path).file_name()?.to_str()? == name;
        call.text().filter(|_| same).map(|t| t.trim_end().to_owned())
    }
}

/// The page before the answers go: each question with its answer, then Submit and Cancel.
fn review(mut d: Dialog, quoted: &[&str], cue: Cue) -> Dialog {
    let rows = outdent(quoted);
    let answers = rows.iter().filter(|l| !l.starts_with(' ') && l.contains(':')).count();
    let page = d.page.get_or_insert_with(|| Page { total: answers + 1, ..Page::default() });
    (page.at, page.review, page.guessed) = (page.total.saturating_sub(1), true, false);
    d.q = "Review your answers".into();
    d.detail = rows.iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n");
    d.options.truncate(2);
    d.options[0].role = Some("submit");
    if d.options.len() < 2 {
        d.options.push(Opt { label: "Cancel".into(), num: Some(2), ..Opt::default() });
    }
    d.options[1].role = Some("cancel");
    d.hide(Cue { options: Hidden::default(), others: 0, ..cue }, true);
    d
}

/// A row behind "│".
fn bare(l: &str) -> Option<&str> {
    l.trim_start().strip_prefix('│').map(|t| t.strip_prefix(' ').unwrap_or(t))
}

/// A command as it was, from its rows behind "│": one cut at a space starts the next with it, one cut
/// inside a word is full to its edge.
fn command(rows: &[&str], room: usize) -> String {
    let mut out = String::new();
    let mut last: Option<usize> = None;
    for row in rows {
        let word = row.trim_start();
        let goes_on = last.is_some_and(|wide| match (depth(row), word.chars().next()) {
            (0, Some(c)) => wide > 0 && wide + width(c.encode_utf8(&mut [0; 4])) > room,
            (1, Some(_)) => wide + 1 + width(word.split(' ').next().unwrap_or("")) > room,
            _ => false,
        });
        if last.is_some() && !goes_on {
            out.push('\n');
        }
        out.push_str(row);
        last = Some(width(row));
    }
    out.trim_matches('\n').trim_end().to_owned()
}

/// A list in one column.
fn listed_plain(rows: &[&str], start: impl Fn(&str) -> Option<Start>) -> (Vec<Opt>, Option<usize>) {
    let (mut items, mut sel): (Vec<(Option<usize>, Vec<&str>)>, _) = (Vec::new(), None);
    for l in rows.iter().filter(|l| !l.is_empty()) {
        if let Some(s) = start(l) {
            if s.cur {
                sel = Some(items.len());
            }
            items.push((s.num, vec![tail(l, s.col)]));
        } else if let Some((_, label)) = items.last_mut() {
            label.push(l);
        }
    }
    (items.iter().map(|(num, label)| Opt { label: join(label), num: *num, ..Opt::default() }).collect(), sel)
}

fn model(body: &[&str], keys: &str) -> Option<Dialog> {
    let disclosure = |l: &str| l.chars().take(4).all(|c| matches!(c, ' ' | '❯')) && tail(l, 4).starts_with(['▸', '▾']);
    let rows: Vec<String> =
        body.iter().map(|l| if disclosure(l) { l.replacen("   More", " More", 1) } else { (*l).to_owned() }).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let row = |l: &str| disclosure(l) || numbered(l, 2).is_some();
    let first = rows.iter().position(|l| row(l))?;
    let last = rows.iter().rposition(|l| row(l))?;
    let end =
        rows[last..].iter().position(|l| l.is_empty() || scroll_marker(l).is_some()).map_or(rows.len(), |i| last + i);
    let (mut options, sel) = listed(&rows[first..end], |l| match numbered(l, 2) {
        Some((cur, num, col, _)) => Some(Start { cur, num: Some(num), col }),
        None => disclosure(l).then(|| Start { cur: l.contains('❯'), num: None, col: 4 }),
    });
    for o in &mut options {
        o.current(&[" ✔"]);
        if o.num.is_none() {
            o.role = Some("more");
        }
    }
    let marker = |c| body.iter().any(|l| scroll_marker(l) == Some(c));
    let picker = Picker {
        selector: Some("model"),
        session: session(keys),
        above: marker('↑'),
        below: marker('↓'),
        effort: body
            .split(|l| l.is_empty())
            .map(join)
            .find(|l| l.contains("←/→ to adjust"))
            .and_then(|l| Some(l.split_once(" effort")?.0.split_once(' ')?.1.to_lowercase())),
        note: note(body),
        ..Picker::default()
    };
    Some(Dialog { kind: "model", q: "Select model".into(), options, sel: Some(sel?), picker, ..Dialog::default() })
}

fn note(body: &[&str]) -> Option<String> {
    let at = body.iter().position(|l| l.trim_start().starts_with(['⚠', 'ℹ']))?;
    let end = body[at..].iter().position(|l| l.is_empty()).map_or(body.len(), |i| at + i);
    Some(join(&body[at..end]))
}

fn effort(body: &[&str], keys: &str) -> Option<Dialog> {
    // Too narrow for the scale it shows the level alone: "‹ medium ›".
    let alone = || {
        let level = body.iter().find_map(|l| l.trim().strip_prefix('‹')?.strip_suffix('›'))?;
        Some((vec![level.trim().to_owned()], 0))
    };
    let (labels, sel) = track(body).or_else(alone)?;
    let ultra = body.iter().map(|l| l.trim()).find(|l| l.starts_with("Ultracode: "));
    let picker = Picker {
        selector: Some("effort"),
        track: true,
        session: session(keys),
        note: ultra.map(str::to_owned).or_else(|| note(body)),
        ..Picker::default()
    };
    let options = labels.into_iter().map(|label| Opt { label, ..Opt::default() }).collect();
    Some(Dialog { kind: "effort", q: "Effort".into(), options, sel: Some(sel), picker, ..Dialog::default() })
}

/// A short list to choose one thing from (/theme, /export, "Switch model?"). Enter has to take the
/// row: a list of settings or sessions stays a panel, and so does one with tabs or ticks.
fn menu(body: &[&str], keys: &str, room: usize) -> Option<Dialog> {
    // Too narrow for its hint /theme keeps only the way out.
    let takes = ["enter to select", "enter to confirm"].iter().any(|k| keys.contains(k)) || body[0].trim() == "Theme";
    let panel = ["to switch", "to toggle", "to search"].iter().any(|k| keys.contains(k));
    if !takes || panel || is_rule(body[0]) {
        return None;
    }
    let at = body.iter().rposition(|l| l.starts_with("  ❯ "))?;
    let first = last_block(&body[..at]).max(1);
    let end = body[at..].iter().position(|l| l.is_empty()).map_or(body.len(), |i| at + i);
    let (list, cue) = uncued(&body[first..end]);
    let list = &list[..];
    let gutter = list.iter().any(|l| l.chars().nth(4) == Some('✔'));
    let col = if gutter { 6 } else { 4 };
    let (mut options, sel) = listed(list, |l| match numbered(l, 2) {
        Some((cur, num, col, _)) => Some(Start { cur, num: Some(num), col }),
        None => {
            let lead = l.chars().take(col).all(|c| matches!(c, ' ' | '❯' | '✔'))
                && l.chars().nth(col).is_some_and(|c| c != ' ');
            lead.then(|| Start { cur: l.contains('❯'), num: None, col })
        }
    });
    if options.len() < 2 || options.iter().any(|o| tick(&o.label).is_some()) {
        return None;
    }
    let ticked = list
        .iter()
        .filter(|l| l.chars().nth(col).is_some_and(|c| c != ' '))
        .position(|l| l.chars().nth(4) == Some('✔'));
    for (i, o) in options.iter_mut().enumerate() {
        o.current(&[" ✔"]);
        if gutter && ticked == Some(i) {
            o.checked = Some(true);
        }
    }
    let title = body[0].trim().to_owned();
    // /memory marks its switch over the list too, whichever has the keys.
    let over: Vec<String> = body[1..first].iter().map(|l| l.replacen("  ❯ ", "    ", 1)).collect();
    let over: Vec<&str> = over.iter().map(String::as_str).collect();
    let about = unwrap(&outdent(&over), room.saturating_sub(4), 0);
    let mut d = Dialog { options, sel, ..Dialog::default() };
    d.hide(cue, true);
    if title.ends_with('?') {
        (d.kind, d.q, d.detail) = ("question", title, about);
    } else if about.is_empty() {
        (d.kind, d.q) = ("menu", title);
    } else {
        (d.kind, d.header, d.q) = ("menu", title, about);
    }
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::super::live;
    use super::*;
    use crate::ask::Ask;
    use crate::chat::OpenCall;

    /// The screens here start on the row under the quote mark.
    fn seen(screen: &str, waiting: &Waiting) -> (Value, Value) {
        live(Some(Agent::Claude), screen.strip_prefix('\n').unwrap_or(screen), waiting, false)
    }

    fn asks(screen: &str) -> Value {
        let (prompt, panel) = seen(screen, &Waiting::default());
        assert!(panel.is_null() && !prompt.is_null(), "{panel}");
        prompt
    }

    fn told(screen: &str, questions: Value) -> Value {
        let asks = Ask::of(Some("c"), &json!({"questions": questions})).into_iter().collect();
        seen(screen, &Waiting { asks, ..Waiting::default() }).0
    }

    fn calls(screen: &str, calls: &[OpenCall]) -> Value {
        seen(screen, &Waiting { calls: calls.to_vec(), ..Waiting::default() }).0
    }

    fn command(text: &str) -> OpenCall {
        OpenCall { command: Some(text.into()), ..OpenCall::default() }
    }

    fn labels(prompt: &Value) -> Vec<&str> {
        prompt["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap()).collect()
    }

    fn one(q: &str, options: &[&str], multi: bool) -> Value {
        let options: Vec<Value> = options.iter().map(|l| json!({"label": l, "description": ""})).collect();
        json!({"question": q, "header": "Pick", "multiSelect": multi, "options": options})
    }

    /// 54 columns, 18 rows.
    const LONG: &str = "
  │ Given all of that, and that the release is
  │ planned for next week, which approach should I
  │ implement for the importer?
  ❯ 1. Stream rows
       Rewrite the parser to hand over one row at a
       time.
    ↓ 3 more

 ↑ 23 more lines
  ↑/↓ to navigate · enter to select · esc to cancel";
    const ASKED: &str = "The importer reads every record.\n\nGiven all of that, and that the release is planned for \
                         next week, which approach should I implement for the importer?";

    /// Bug: it was a menu named "│", and "↓ 3 more" an answer that sent another one.
    #[test]
    fn a_question_longer_than_its_pane_says_what_is_out_of_view() {
        let d = asks(LONG);
        assert_eq!((labels(&d), &d["kind"]), (vec!["Stream rows"], &json!("question")));
        assert_eq!(d["options"][0]["role"], Value::Null, "the CLI's own answer is out of view");
        assert_eq!((&d["cut"], &d["more"]), (&json!({"above": 23, "below": 0}), &json!({"above": 0, "below": 3})));
        let d = told(LONG, json!([one(ASKED, &["Stream rows", "Chunk the file", "Leave it"], false)]));
        assert_eq!(labels(&d), ["Stream rows", "Chunk the file", "Leave it", OTHER]);
        assert_eq!((&d["q"], &d["cut"], &d["more"]), (&json!(ASKED), &Value::Null, &Value::Null));
    }

    /// Bug: the second line of an answer pushed the title or the tabs out of view, the question was taken
    /// for another one, and the answer never went.
    #[test]
    fn a_question_without_its_title_in_view_is_the_same() {
        let read = |screen: &str| match crate::screen::read(Some(Agent::Claude), screen, &Waiting::default(), false) {
            crate::screen::Shown::Asked(d) => d,
            _ => panic!("{screen}"),
        };
        let rows = |line: &str, keys: &str| {
            format!(
                "\n  Which approach should I implement?\n\n    1. Stream rows\n    2. Leave it\n  ❯ 3. {line}\n\n{keys}  enter to confirm · ctrl+g to edit in Vim · esc to cancel"
            )
        };
        let rule = "─".repeat(60);
        for title in ["  Ask · Pick", "  Ask  Pick   Size   Submit"] {
            let whole = read(&format!("{rule}\n{title}\n{}", rows("Type something.", "")));
            let low = read(&rows("a queue first,\n       then a merge step", " ↑ 2 more lines\n"));
            assert_eq!((low.cut, whole.cut), (None, None), "{title}");
            assert!(whole.same(&low) && low.same(&whole), "{whole:?}\n{low:?}");
        }
    }

    /// Bug: with no empty row over them, "+1 more option" and what is above it were the hint.
    #[test]
    fn answers_out_of_view_are_counted_on_their_side() {
        let below = "
────────────────────────────────────────
  Ask · Checks

  Which checks should run?
  ❯ 1. [ ] Lint
           Static analysis
  ↓ 2. [ ] Docs
           Link checker
       Submit
  +2 more options
  space to toggle · esc to cancel";
        let d = asks(below);
        assert_eq!(labels(&d), ["Lint", "Docs", "Submit"]);
        assert_eq!((&d["cut"], &d["more"], &d["sel"]), (&Value::Null, &json!({"above": 0, "below": 2}), &json!(0)));
        let typing = "
────────────────────────────────────────
  Ask · Checks

  Which checks should run?
  ↑ 3. [ ] Types
           Type check
  ❯ 4. [✔] my own answer, 1. one
       Submit
  +2 more options · Option 4 selected
  enter to confirm · ctrl+g to edit in
  Vim · esc to cancel";
        let d = asks(typing);
        assert_eq!(labels(&d), ["Types", OTHER, "Submit"]);
        assert_eq!(
            (&d["more"], &d["typing"]["text"]),
            (&json!({"above": 2, "below": 0}), &json!("my own answer, 1. one"))
        );
        let d = told(typing, json!([one("Which checks should run?", &["Lint", "Docs", "Types"], true)]));
        assert_eq!(labels(&d), ["Lint", "Docs", "Types", OTHER, "Submit"]);
        assert_eq!(d["sel"], 3);
    }

    /// Bug: the mark of the current answer was read as the end of what the person wrote.
    #[test]
    fn an_own_answer_given_before_is_the_text_without_its_mark() {
        let screen = "
────────────────────────────────────────────────────────────
  Ask  Size ✔   Colour   Submit

  Which size?
  ❯ 1. Small
       Small size
    2. Large
       Large size
    3. Extra wide 中? ✔

  ↑/↓ to navigate · ←/→ to switch · enter to select · esc to cancel";
        let own = json!({"label": OTHER, "n": 3, "desc": "Extra wide 中?", "checked": true, "role": "other"});
        assert_eq!(asks(screen)["options"][2], own);
        let ask = json!([one("Which size?", &["Small", "Large"], false), one("Which colour?", &["Red"], false)]);
        assert_eq!(told(screen, ask)["options"][2], own);
    }

    #[test]
    fn a_page_keeps_its_place_when_its_tabs_are_out_of_view() {
        let ask = json!([
            one("Which color?", &["Red", "Blue"], false),
            one("Which plan do you want?", &["Read", "Write"], false)
        ]);
        let screen = "
  │
  │ Which plan do you want?
  ❯ 1. Read
    2. Write
    3. Type something else
 ↑ 3 more lines
  enter to select · esc to cancel";
        let page = told(screen, ask)["page"].clone();
        assert_eq!((&page["at"], &page["total"]), (&json!(1), &json!(3)));
        // The empty row under the tabs still shows.
        let review = "

  Color:   Not answered
  Plan:    Read

  ❯ 1. Submit answers
 ↑ 2 more lines
  ←/→ to switch · enter to select · esc to cancel";
        let d = asks(review);
        assert_eq!((&d["page"]["at"], &d["page"]["review"]), (&json!(2), &json!(true)));
        assert_eq!((labels(&d), &d["cut"]), (vec!["Submit answers", "Cancel"], &Value::Null));
        assert_eq!(d["detail"], "Color: Not answered\nPlan: Read");
    }

    #[test]
    fn labels_wrapped_in_a_narrow_pane_are_whole() {
        let screen = "
────────────────────────────────
  Ask · Pick

  Which one?
  ❯ 1. [ ] Stream in
           fixed-size chunks
           Memory stays flat
    2. [ ] Leave it as it is
           Nothing changes
    3. [ ] Type something
           else
       Submit

  space to toggle · esc to
  cancel";
        let d = asks(screen);
        assert_eq!(labels(&d), ["Stream in fixed-size chunks", "Leave it as it is", OTHER, "Submit"]);
        assert_eq!(d["options"][0]["desc"], "Memory stays flat");
        assert_eq!(d["options"][2]["desc"], Value::Null, "nothing is written there");
    }

    const COMMAND: &str =
        "curl -sI https://example.com/a/very/long/path/that/goes/on/and/on?query=1 | head -20 && echo done";

    #[test]
    fn a_command_is_put_together_as_it_was() {
        let screen = "
 Bash command
 Fetch the headers

╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
 │ curl -sI https://example.com/a/very/
 │ long/path/that/goes/on/and/on?query=
 │ 1 | head -20 && echo done; for x in
 │  *; do
 │     rm $x
 │
 │ done
╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌

 Do you want to proceed?
 ❯ 1. Yes
   2. No
 ↑ 1 more line
 tab to amend · esc to cancel";
        let d = asks(screen);
        let whole = "curl -sI https://example.com/a/very/long/path/that/goes/on/and/on?query=1 | head -20 && echo done; \
                     for x in *; do\n    rm $x\n\ndone";
        assert_eq!((&d["header"], &d["detail"], &d["cut"]), (&json!("Bash command"), &json!(whole), &Value::Null));
        assert_eq!((&d["q"], labels(&d)), (&json!("Fetch the headers\nDo you want to proceed?"), vec!["Yes", "No"]));
    }

    /// Bug: the card looked complete, and "↓ 2. Yes, and…" was a part of the answer over it.
    #[test]
    fn an_approval_says_what_it_leaves_out_and_the_transcript_fills_it_in() {
        let screen = "
 │ on/and/on?query=1 | head -20 && echo
 │  done
╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌

 Do you want to proceed?
 ❯ 1. Yes
 ↓ 2. Yes, and don’t ask again for:
      curl -sI
      https://example.com/a/very/long/p
      ath/that/goes/on/and/on?query=1
 ↑ 6 more lines
 tab to amend · esc to cancel";
        let d = asks(screen);
        assert_eq!((&d["cut"], &d["more"]), (&json!({"above": 6, "below": 0}), &json!({"above": 0, "below": true})));
        let again =
            "Yes, and don’t ask again for: curl -sI https://example.com/a/very/long/path/that/goes/on/and/on?query=1";
        assert_eq!(labels(&d), ["Yes", again]);
        assert_eq!(d["detail"], "on/and/on?query=1 | head -20 && echo done");
        let d = calls(screen, &[command("ls"), command(COMMAND)]);
        assert_eq!((&d["detail"], &d["cut"]), (&json!(COMMAND), &Value::Null));
        // The call isn't in this transcript: another agent's.
        let d = calls(screen, &[command("sleep 100")]);
        assert_eq!(d["cut"], json!({"above": 6, "below": 0}));
    }

    #[test]
    fn a_request_out_of_view_is_filled_in_only_when_the_screen_names_it() {
        let screen = |answers: &str| {
            format!(
                " Do you want to proceed?\n ❯ 1. Yes\n{answers}   3. No\n ↑ 11 more lines\n tab to amend · esc to cancel"
            )
        };
        let plain = screen("   2. Yes, and switch to auto mode\n");
        let d = calls(&plain, &[command("sleep 100")]);
        assert_eq!((&d["detail"], &d["cut"]), (&Value::Null, &json!({"above": 11, "below": 0})));
        let named = |start: &str| screen(&format!("   2. Yes, and don’t ask again for: {start} *\n"));
        let build = [command("ls"), command("npm run build -- --prod")];
        assert_eq!(calls(&named("npm run build"), &build)["detail"], "npm run build -- --prod");
        // Another agent's may start the same: too little says that it is this one.
        let short = calls(&named("python3"), &[command("ls"), command("python3 a.py")]);
        assert_eq!((&short["detail"], &short["cut"]), (&Value::Null, &json!({"above": 11, "below": 0})));
        let two = [command("npm run build -- --prod"), command("npm run build -- --dev")];
        assert_eq!(calls(&named("npm run build"), &two)["detail"], Value::Null);
        let file = "
╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌

 Do you want to create notes.md?
 ❯ 1. Yes
 ↓ 2. Yes, and switch to accept edits
 ↑ 13 more lines
 tab to amend · esc to cancel";
        let write =
            |path: &str| OpenCall { path: Some(path.into()), content: Some("# Notes\n".into()), ..OpenCall::default() };
        let d = calls(file, &[write("/w/other.md"), write("/w/notes.md")]);
        assert_eq!((&d["detail"], &d["cut"]), (&json!("# Notes"), &Value::Null));
        assert_eq!(calls(file, &[write("/w/my-notes.md")])["cut"], json!({"above": 13, "below": 0}));
    }

    /// Two calls wait at once and one's command is a part of the other's.
    #[test]
    fn a_command_that_shows_whole_is_not_taken_for_a_longer_one() {
        let screen = "
────────────────────
 Bash command
 Status

╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
 git status
╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌

 Do you want to proceed?
 ❯ 1. Yes
   2. No

 tab to amend · esc to cancel";
        assert_eq!(calls(screen, &[command("rm -rf x; git status"), command("git status")])["detail"], "git status");
    }

    #[test]
    fn a_plan_is_whole_from_the_transcript_or_marked() {
        let hint = " ctrl+g to edit in Vim · …-of-0c3da175.md · esc to cancel";
        let screen = format!(
            " 8. Eight\n╌╌╌╌╌╌╌╌╌╌╌╌\n\n────────────\n{PROCEED}\n\n ❯ 1. Yes, and use auto mode\n   2. {CHANGE}\n      shift+tab to approve with this feedback\n ↑ 34 more lines\n{hint}"
        );
        let d = asks(&screen);
        assert_eq!((&d["detail"], &d["cut"]), (&json!("8. Eight"), &json!({"above": 34, "below": 0})));
        assert_eq!((&d["header"], &d["options"][1]["role"]), (&json!("Plan"), &json!("other")));
        let plan = OpenCall { plan: Some("1. **One**\n8. Eight\n".into()), ..OpenCall::default() };
        let d = calls(&screen, &[plan]);
        assert_eq!((&d["detail"], &d["cut"]), (&json!("1. **One**\n8. Eight"), &Value::Null));
        let low = format!("{PROCEED}\n\n ❯ 1. Yes, and use auto mode\n ↑ 40 more lines\n{hint}");
        let d = asks(&low);
        assert_eq!((labels(&d), &d["more"]["below"]), (vec!["Yes, and use auto mode"], &json!(true)));
    }

    /// Bug: "↓ 32 more" was a row to click in /permissions, and tabs and tick boxes were its text.
    #[test]
    fn a_list_with_tabs_or_ticks_stays_a_panel_with_its_search() {
        let screen = |hint: &str| {
            format!(
                "▔▔▔▔▔▔▔▔▔▔▔▔\n  Permissions  Allow   Ask   Deny\n\n  ⌕ type to search\n\n    Add a new rule…\n  ❯ mcp__a\n    ↓ 32 more\n\n  {hint} · esc to close"
            )
        };
        for (hint, typing) in [
            ("↑/↓ to navigate · ←/→ to switch · enter to select", json!({"text": ""})),
            ("space to toggle · / to search · enter to select", Value::Null),
        ] {
            let (prompt, panel) = seen(&screen(hint), &Waiting::default());
            assert!(prompt.is_null(), "{prompt}");
            assert_eq!(panel["typing"], typing);
        }
        let folder = |text: &str| {
            format!(
                "▔▔▔▔▔▔▔▔▔▔▔▔\n  Add directory to workspace\n\n  Directory path\n  > {text}\n\n  enter to add · esc to cancel"
            )
        };
        for (shown, text) in [("../other-project", ""), ("/tmp", "/tmp")] {
            assert_eq!(seen(&folder(shown), &Waiting::default()).1["typing"]["text"], text);
        }
    }

    #[test]
    fn a_menu_counts_the_rows_it_has_no_room_for() {
        let screen = |hint: &str| {
            format!(
                "▔▔▔▔▔▔▔▔▔▔▔▔\n  Theme\n  Choose the text style\n\n      Auto (match terminal)\n  ❯ ✔ Dark mode\n      Light mode\n    ↓ 5 more\n\n  {hint}esc to cancel"
            )
        };
        // Below 36 columns the hint has only the way out.
        for hint in ["enter to select · ", ""] {
            let d = asks(&screen(hint));
            assert_eq!(labels(&d), ["Auto (match terminal)", "Dark mode", "Light mode"]);
            assert_eq!((&d["more"], &d["options"][1]["checked"]), (&json!({"above": 0, "below": 5}), &json!(true)));
        }
    }

    #[test]
    fn pickers_read_in_narrow_and_low_panes() {
        let d = asks(
            "▔▔▔▔▔▔▔▔▔▔▔▔\n  Effort\n\n          ‹ medium ›\n\n        Ultracode  off\n\n  ←/→ to adjust · s to use\n  this session only · enter\n  to save · esc to cancel",
        );
        assert_eq!((labels(&d), &d["track"], &d["sessionOnly"]), (vec!["medium"], &json!(true), &json!(true)));
        let d = asks(
            "▔▔▔▔▔▔▔▔▔▔▔▔\n  Select model\n\n    1. Opus      Opus 5.6\n  ❯ 2. Haiku ✔   Haiku 5.5\n\n  ◐ Medium effort (default) ←/→ to\n  adjust\n\n  s to use this session only · esc to cancel",
        );
        assert_eq!((labels(&d), &d["effort"]), (vec!["Opus", "Haiku"], &json!("medium")));
        // Nothing under the first rows: the arrow in the last column says so.
        let d = asks(
            "▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n  Select model\n  Your pick is the default.\n    ↑ 4 more\n  ❯ 5. Haiku ✔           Haiku 5.5       ↓",
        );
        assert_eq!((labels(&d), &d["options"][0]["desc"]), (vec!["Haiku"], &json!("Haiku 5.5")));
        assert_eq!((&d["above"], &d["sessionOnly"]), (&json!(true), &Value::Null), "it doesn't show the key for it");
    }

    #[test]
    fn an_input_box_cut_by_a_low_pane_is_still_one() {
        for screen in [
            "✻ Brewed for 0s · done 10:34 AM\n\n────────────────────\n❯",
            "  Press enter to continue, or esc to cancel.\n\n─── ↑ 1 more ───────\n  enter to select, esc to cancel",
            "─── ↑ 1 more ───────\n  b\n────────────────────\n  ? for shortcuts",
        ] {
            assert_eq!(seen(screen, &Waiting::default()), (Value::Null, Value::Null), "{screen}");
        }
        // A rule and a message in the conversation, then a dialog.
        let screen = "────────────\n❯ hello\n\n────────────\n Fetch\n\n  https://a.b\n\n Do you want to allow this?\n ❯ 1. Yes\n   2. No\n\n esc to cancel";
        assert_eq!(labels(&asks(screen)), ["Yes", "No"]);
    }
}
