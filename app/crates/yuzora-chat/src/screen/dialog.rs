//! What waits for the person, in one shape for every harness, and the pieces the grammars share:
//! rows put back together from the columns they were wrapped to.

use crate::ask::{Ask, Choice, Question};
use crate::chat::Waiting;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Which dialog is drawn. It decides the keys (input.rs), so it is not part of what is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Form {
    /// A cursor on a list, Enter takes it.
    #[default]
    List,
    /// The harness's own question tool.
    Question,
    /// pi's one-by-one ctx.ui.select question (pstack), the tabbed questionnaire, the boxed
    /// question whose cursor is colour only, and rpiv's.
    OneByOne,
    Tabbed,
    Boxed,
    Rpiv,
    /// A line, or a page, to type in.
    Input,
    Editor,
    /// The question is held elsewhere: in the transcript only.
    Message,
    Unseen,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Opt {
    pub label: String,
    pub desc: String,
    pub checked: Option<bool>,
    pub role: Option<&'static str>,
    /// Its number on the screen; None for a row without one, or one that isn't drawn.
    pub num: Option<usize>,
    /// A note of the person's that goes with it (Codex).
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Page {
    pub at: usize,
    pub total: usize,
    pub tabs: Vec<(String, bool)>,
    pub review: bool,
    /// The screen doesn't say which tab this is, and no call in the transcript does: `at` is the
    /// first without an answer.
    pub guessed: bool,
}

/// The model and effort pickers' own fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Picker {
    pub selector: Option<&'static str>,
    pub track: bool,
    /// The key that takes the row for this session only, where the page names one.
    pub session: Option<&'static str>,
    pub scope: bool,
    pub note: Option<String>,
    pub above: bool,
    pub below: bool,
    pub position: Option<(usize, usize)>,
    /// The highlighted model's effort, and the levels it takes, where the model picker sets both.
    pub effort: Option<String>,
    pub efforts: Vec<String>,
}

/// How many rows are out of view over and under what the screen shows; SOME where the CLI only says
/// that there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Hidden {
    pub above: usize,
    pub below: usize,
}

pub(crate) const SOME: usize = usize::MAX;

impl Hidden {
    fn json(self) -> Value {
        let n = |n| if n == SOME { json!(true) } else { json!(n) };
        json!({"above": n(self.above), "below": n(self.below)})
    }

    fn any(self) -> bool {
        self != Hidden::default()
    }

    fn add(&mut self, more: Hidden) {
        self.above = self.above.saturating_add(more.above);
        self.below = self.below.saturating_add(more.below);
    }
}

/// What the CLI's own rows say is out of view: lines of the request, and answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cue {
    pub lines: Hidden,
    pub options: Hidden,
    /// Answers out of view, over or under: "+3 more options".
    pub others: usize,
}

/// A row that only says what is out of view: "↑ 9 more lines · +2 more options · Option 4 selected",
/// "↓ 3 more", "↑", "[… 68 lines] ⌃a view all", "⋯ (29 lines hidden)", "… 12 more lines".
pub(super) fn cue(row: &str) -> Option<Cue> {
    let mut out = Cue::default();
    let mut found = false;
    let parts = row.split(" · ").flat_map(|p| p.split("  ")).map(str::trim).filter(|p| !p.is_empty());
    for part in parts {
        let lead = part.chars().next()?;
        let (rest, tail) = (part[lead.len_utf8()..].trim(), &part[lead.len_utf8()..]);
        // agy: "… 25 more lines (f for full diff)".
        let said = if lead == '…' { rest.split(" (").next().unwrap_or(rest) } else { rest };
        let count = |suffix: &[&str]| suffix.iter().find_map(|s| said.strip_suffix(s)?.trim().parse::<usize>().ok());
        let lines = ["more lines", "more line"];
        match lead {
            '↑' | '↓' => {
                let (kind, n) = match (count(&lines), count(&["more"])) {
                    (Some(n), _) => (&mut out.lines, n),
                    (_, Some(n)) => (&mut out.options, n),
                    _ if rest.is_empty() => (&mut out.options, SOME),
                    _ => return None,
                };
                *if lead == '↑' { &mut kind.above } else { &mut kind.below } = n;
            }
            '+' => out.others = count(&["more options", "more option"])?,
            '…' => out.lines.below = count(&lines)?,
            '⋯' | '[' => {
                let n = rest.trim_start_matches(['(', '…']).split_once(" line")?;
                let own = lead == '[' && tail.starts_with('…') || lead == '⋯' && n.1.contains("hidden");
                out.lines.below = n.0.trim().parse().ok().filter(|_| own)?;
            }
            // "Option 4 selected", cut at the edge of a narrow screen.
            'O' if found && (part.starts_with("Option ") || part.ends_with('…')) => {}
            _ => return None,
        }
        found = true;
    }
    found.then_some(out)
}

/// The rows without those that only say what is out of view, and what those say together.
pub(super) fn uncued<'a>(rows: &[&'a str]) -> (Vec<&'a str>, Cue) {
    let (mut kept, mut all) = (Vec::new(), Cue::default());
    for row in rows {
        match cue(row) {
            Some(c) => {
                all.lines.add(c.lines);
                all.options.add(c.options);
                all.others += c.others;
            }
            None => kept.push(*row),
        }
    }
    (kept, all)
}

/// A part of the request is not on the screen, and no call in the transcript has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    Lines(Hidden),
    /// The CLI doesn't say how much.
    Unknown,
}

/// The question of an open call that a page shows.
pub(crate) struct Told<'a> {
    pub ask: &'a Ask,
    /// Which of the call's questions it is.
    pub at: usize,
    pub q: &'a Question,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Dialog {
    pub form: Form,
    pub kind: &'static str,
    pub q: String,
    pub header: String,
    pub detail: String,
    pub options: Vec<Opt>,
    pub sel: Option<usize>,
    pub multi: bool,
    pub page: Option<Page>,
    pub typing: Option<String>,
    pub stuck: Option<&'static str>,
    /// The line for an own answer is under the pane's edge: what is written there doesn't show.
    pub blind: bool,
    pub cut: Option<Cut>,
    /// Options the list has out of view.
    pub more: Option<Hidden>,
    /// All of them, where one message answers them.
    pub questions: Vec<Question>,
    pub picker: Picker,
}

/// What earlier screens of an open dialog showed and this one doesn't: the tab each question was
/// first seen on, for pages that don't say theirs, and the ticks of the rows out of view.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    tabs: Vec<String>,
    questions: Vec<Option<String>>,
    ticks: HashMap<String, Vec<Option<bool>>>,
}

impl Seen {
    pub fn place(&mut self, d: &mut Dialog) {
        self.tab(d);
        if d.multi {
            let ticks = self.ticks.entry(d.id()).or_default();
            ticks.resize(d.options.len(), None);
            for (was, o) in ticks.iter_mut().zip(&mut d.options) {
                *was = o.checked.or(*was);
                o.checked = *was;
            }
        }
    }

    /// Option i of d was ticked (or its tick taken away), which its row may be too low to show.
    pub fn ticked(&mut self, d: &Dialog, i: usize, on: bool) {
        let ticks = self.ticks.entry(d.id()).or_default();
        ticks.resize(d.options.len(), None);
        if let Some(tick) = ticks.get_mut(i) {
            *tick = Some(on);
        }
    }

    /// A question seen before is where it was; a new one is on the first tab with neither an answer
    /// nor another question.
    fn tab(&mut self, d: &mut Dialog) {
        let Some(page) = d.page.as_mut().filter(|p| p.guessed) else { return };
        let labels = page.tabs.iter().map(|(label, _)| label);
        if !self.tabs.iter().eq(labels.clone()) {
            self.tabs = labels.cloned().collect();
            self.questions = vec![None; page.tabs.len()];
        }
        // The last tab is the review.
        let own = self.questions.len().saturating_sub(1);
        let known = self.questions.iter().position(|q| q.as_ref() == Some(&d.q));
        let free = |done: bool| (0..own).find(|&i| self.questions[i].is_none() && (done || !page.tabs[i].1));
        if let Some(at) = known.or_else(|| free(false)).or_else(|| free(true)) {
            self.questions[at] = Some(d.q.clone());
            page.at = at;
        }
    }
}

pub(super) const GUESS: &str =
    "An answer has numbered lines of its own, so where each one starts can't be told here. Answer in the terminal.";

impl Dialog {
    /// Without the call only the numbers tell where an answer starts, and one can have numbered lines of
    /// its own. Any row that breaks the count, in the block of the first answer or under it, makes all of
    /// them a guess. `col` is the column the cursor is in.
    pub(super) fn doubt(&mut self, rows: &[&str], first: usize, col: usize) {
        let from = rows[..first].iter().rposition(|l| l.trim().is_empty()).map_or(0, |i| i + 1);
        let drawn: Vec<usize> = rows[from..].iter().filter_map(|l| Some(numbered(l, col)?.1)).collect();
        let answers = self.options.iter().filter(|o| o.num.is_some()).count();
        if drawn.len() != answers || drawn.windows(2).any(|n| n[1] != n[0] + 1) {
            self.stuck = Some(GUESS);
        }
    }

    /// The same for as long as the same page shows: not the cursor, the ticks or what is typed.
    pub fn id(&self) -> String {
        let mut h = DefaultHasher::new();
        (self.form, self.kind, &self.q, &self.header, &self.detail, self.multi).hash(&mut h);
        self.page.as_ref().map(|p| ((!p.guessed).then_some(p.at), p.total, p.review)).hash(&mut h);
        for o in &self.options {
            let written = o.role == Some("other");
            (&o.label, if written { "" } else { &o.desc }, o.role).hash(&mut h);
        }
        format!("{:016x}", h.finish())
    }

    /// Whether both are the same page of the same dialog, one of them read with less of it in view: the
    /// rows out of view, or the call in the transcript, change the id.
    pub fn same(&self, other: &Dialog) -> bool {
        let page = |d: &Dialog| d.page.as_ref().map(|p| ((!p.guessed).then_some(p.at), p.total, p.review));
        let options = |d: &Dialog| d.options.iter().map(|o| (o.label.clone(), o.role, o.num)).collect::<Vec<_>>();
        let head = |d: &Dialog| (d.form, d.kind, d.multi, options(d));
        if head(self) != head(other) {
            return false;
        }
        // Its title or its tabs are the first to go out of view, and the question can still be whole then.
        let title = |d: &Dialog| (d.header.clone(), page(d));
        let bare = |d: &Dialog| d.kind != "approval" && d.header.is_empty() && d.page.is_none();
        if title(self) != title(other) && !bare(self) && !bare(other) {
            return false;
        }
        if self.kind == "approval" {
            return (&self.q, &self.detail) == (&other.q, &other.detail);
        }
        let (a, b) = (squash(&self.q), squash(&other.q));
        let part = |a: &str, b: &str| !b.is_empty() && a.contains(b);
        a == b || (self.cut.is_some() || other.cut.is_some()) && (part(&a, &b) || part(&b, &a))
    }

    /// Answered by the next message: the input box is free.
    pub fn in_conversation(&self) -> bool {
        self.form == Form::Message
    }

    pub fn json(&self) -> Value {
        let options: Vec<Value> = self
            .options
            .iter()
            .map(|o| {
                let mut v = json!({"label": o.label, "n": o.num});
                if !o.desc.is_empty() {
                    v["desc"] = json!(o.desc);
                }
                // Null: a tick out of view, which nothing says.
                if o.checked.is_some() || (self.multi && o.role.is_none()) {
                    v["checked"] = json!(o.checked);
                }
                if let Some(role) = o.role {
                    v["role"] = json!(role);
                }
                if let Some(note) = &o.note {
                    v["note"] = json!(note);
                }
                v
            })
            .collect();
        let cut = self.cut.map(|c| match c {
            Cut::Lines(hidden) => hidden.json(),
            Cut::Unknown => json!(true),
        });
        let mut v = json!({"id": self.id(), "kind": self.kind, "q": self.q, "options": options, "sel": self.sel,
                           "cut": cut});
        let mut set = |key: &str, on: bool, value: Value| {
            if on {
                v[key] = value;
            }
        };
        let p = &self.picker;
        set("header", !self.header.is_empty(), json!(self.header));
        set("detail", !self.detail.is_empty(), json!(self.detail));
        set("multi", self.multi, json!(true));
        set("typing", self.typing.is_some(), json!({"text": self.typing}));
        set("via", self.form == Form::Message, json!("message"));
        set("stuck", self.stuck.is_some(), json!(self.stuck));
        set("questions", !self.questions.is_empty(), self.questions.iter().map(told).collect());
        if let Some(page) = &self.page {
            let mut at = json!({"at": page.at, "total": page.total});
            if !page.tabs.is_empty() {
                at["tabs"] = page.tabs.iter().map(|(label, done)| json!({"label": label, "done": done})).collect();
            }
            if page.review {
                at["review"] = json!(true);
            }
            // pi asks these one after another: there is no way back.
            if self.form == Form::OneByOne {
                at["fixed"] = json!(true);
            }
            set("page", true, at);
        }
        let more = self.options.iter().position(|o| o.role == Some("more"));
        set("selector", p.selector.is_some(), json!(p.selector));
        set("track", p.track, json!(true));
        set("sessionOnly", p.session.is_some(), json!(true));
        set("disclosure", more.is_some(), json!(more));
        set("scope", p.scope, json!(true));
        set("note", p.note.is_some(), json!(p.note));
        set("effort", p.effort.is_some(), json!(p.effort));
        set("efforts", !p.efforts.is_empty(), json!(p.efforts));
        if let Some((at, total)) = p.position {
            set("position", true, json!(at));
            set("total", true, json!(total));
        }
        if p.above || p.below {
            set("more", true, json!(true));
            set("above", true, json!(p.above));
            set("below", true, json!(p.below));
        }
        if let Some(hidden) = self.more {
            set("more", true, hidden.json());
        }
        v
    }

    /// What the screen leaves out, from its cues; `top` says whether it shows where the request
    /// starts. What the open call has is filled in after this, and takes it back.
    pub fn hide(&mut self, cue: Cue, top: bool) {
        self.cut = match cue.lines {
            lines if lines.any() => Some(Cut::Lines(lines)),
            _ => (!top).then_some(Cut::Unknown),
        };
        let mut more = cue.options;
        if cue.others > 0 {
            let first = self.options.iter().find_map(|o| o.num).unwrap_or(1);
            more.above = more.above.max(first - 1).min(cue.others);
            more.below = cue.others - more.above;
        }
        if self.picker.selector.is_some() {
            (self.picker.above, self.picker.below) = (more.above > 0, more.below > 0);
        } else {
            self.more = more.any().then_some(more);
        }
    }

    /// The request to approve as the open call has it. One that shows whole gets its line breaks back
    /// from the command it equals, a file or an edit stays as the CLI draws it. One that is cut is
    /// filled in from the only call that has every row of it; else it stays cut.
    pub fn request(&mut self, waiting: &Waiting) {
        if self.cut.is_none() {
            let shown = squash(&self.detail);
            let mut same = waiting.calls.iter().filter_map(|c| c.command.as_deref()).filter(|c| squash(c) == shown);
            match same.next() {
                Some(command) if same.all(|c| c == command) => self.detail = command.trim_end().to_owned(),
                Some(_) => {}
                // The CLI left the rest out without a word.
                None if waiting.goes_on(&self.detail) => self.cut = Some(Cut::Unknown),
                None => {}
            }
            return;
        }
        let rows: Vec<&str> = self.detail.lines().filter(|l| !l.trim().is_empty()).collect();
        // Of a file: without the CLI's line numbers, of an edit only the rows that change, under its name.
        let bare: Vec<&str> =
            rows.iter().map(|l| l.trim_start_matches(|c: char| c == ' ' || c.is_ascii_digit())).collect();
        let changed: Vec<&str> = bare.iter().copied().filter(|l| l.starts_with(['+', '-'])).collect();
        // "/w/notes.txt  +3"
        let name = rows.first().and_then(|l| l.trim().split("  ").next()).filter(|l| l.contains(['/', '\\']));
        let name = name.filter(|_| changed.first() != bare.first());
        let signed = |from: usize| name.into_iter().chain(changed.iter().map(|l| &l[from..])).collect::<Vec<_>>();
        let of_file = |rows: &[&str]| waiting.request(rows).filter(|c| c.command.is_none());
        let call = waiting.request(&rows).or_else(|| match changed[..] {
            [] => of_file(&bare),
            _ => of_file(&signed(0)).or_else(|| of_file(&signed(1))),
        });
        if let Some(text) = call.and_then(|c| c.text()) {
            self.detail = text.trim_end().to_owned();
            self.cut = None;
        }
    }

    /// Which of the call's options each row is: by its number, one without a number (Codex past its
    /// ninth) by the row over it or by its text. None when they are not this question's.
    fn rows(&self, q: &Question) -> Option<Vec<Option<usize>>> {
        let own = |o: &Opt| o.role.is_none();
        let all = self.options.iter().filter(|o| own(o)).count() == q.options.len();
        let mut last = None;
        let mut rows = Vec::new();
        for o in &self.options {
            last = match (own(o), o.num) {
                (false, _) => None,
                (_, Some(n)) => Some(n.checked_sub(1)?),
                _ => last.map(|i: usize| i + 1).or_else(|| q.options.iter().position(|c| alike(&c.label, &o.label))),
            };
            if let Some(i) = last
                && !named(q.options.get(i)?, o, all)
            {
                return None;
            }
            rows.push(last);
        }
        Some(rows)
    }

    /// The question in the transcript this page shows. A call the screen doesn't match is an old
    /// one, and of two that both fit neither is taken: the screen alone counts then.
    pub fn told<'a>(&self, waiting: &'a Waiting) -> Option<Told<'a>> {
        // Tabs don't say which one is open; a number does.
        let printed = self.page.as_ref().filter(|p| !p.guessed && !p.review && p.tabs.is_empty());
        let here = |ask: &Ask, at: usize| printed.is_none_or(|p| p.total == ask.questions.len() && p.at == at);
        let fits = |q: &Question| {
            let rows = self.rows(q)?;
            let blank = self.q.is_empty() && rows.iter().all(Option::is_none);
            (!blank).then_some(())
        };
        let all: Vec<Told> = waiting
            .asks
            .iter()
            .flat_map(|ask| ask.questions.iter().enumerate().map(move |(at, q)| Told { ask, at, q }))
            .filter(|t| here(t.ask, t.at) && fits(t.q).is_some())
            .collect();
        let pick = |fit: &dyn Fn(&Told) -> bool| -> Vec<usize> { (0..all.len()).filter(|&i| fit(&all[i])).collect() };
        let whole = pick(&|t| squash(&t.q.q) == squash(&self.q));
        // The end of a question that has scrolled off is enough, however short.
        let end = |t: &Told| self.cut.is_some() && squash(&t.q.q).ends_with(&squash(&self.q));
        let part = |t: &Told| self.q.is_empty() || alike(&t.q.q, &self.q) || end(t);
        let mut found = if whole.is_empty() { pick(&part) } else { whole };
        let titled: Vec<usize> = found.iter().copied().filter(|&i| all[i].q.header == self.header).collect();
        if !titled.is_empty() {
            found = titled;
        }
        let first = *found.first()?;
        let same = found.iter().all(|&i| all[i].q == all[first].q);
        all.into_iter().nth(first).filter(|_| same)
    }

    /// The question as the call has it, with the screen's cursor, ticks and own rows. The rows the
    /// screen has no room for are there too, with the number the CLI would draw; `gone` says one it
    /// leaves out was picked (pi).
    pub fn fill(&mut self, q: &Question, other: Option<&str>, gone: bool) {
        self.q.clone_from(&q.q);
        self.header.clone_from(&q.header);
        self.multi |= q.multi;
        let rows = self.rows(q).unwrap_or_else(|| vec![None; self.options.len()]);
        let most = self.options.iter().filter_map(|o| o.num).max();
        // Codex numbers nine; what others do past it only their screen says.
        let number = |i: usize| most.filter(|&n| i < 9 || n > 9).map(|_| i + 1);
        let (mut shown, mut own) = (vec![None; q.options.len()], Vec::new());
        let mut sel = None;
        for (i, (o, row)) in std::mem::take(&mut self.options).into_iter().zip(rows).enumerate() {
            let at = row.unwrap_or(q.options.len() + own.len());
            sel = sel.or((self.sel == Some(i)).then_some(at));
            match row {
                Some(row) => shown[row] = Some(o),
                None => own.push(o),
            }
        }
        for (i, (c, seen)) in q.options.iter().zip(shown).enumerate() {
            let (num, checked, note) = match seen {
                Some(o) => (o.num, o.checked, o.note),
                None => (number(i), gone.then_some(true).filter(|_| self.multi), None),
            };
            self.options.push(Opt { label: c.label.clone(), desc: c.desc.clone(), checked, role: None, num, note });
        }
        if let Some(label) = other
            && !own.iter().any(|o| o.role == Some("other"))
        {
            let num = number(q.options.len());
            own.insert(0, Opt { label: label.into(), role: Some("other"), num, ..Opt::default() });
            sel = sel.map(|i| if i >= q.options.len() { i + 1 } else { i });
        }
        self.options.append(&mut own);
        self.sel = sel;
        (self.cut, self.more) = (None, None);
    }

    /// A question that is in the transcript and not on the screen.
    pub fn unseen(ask: &Ask, form: Form, other: Option<&str>) -> Dialog {
        let mut d = Dialog { form, kind: "question", ..Dialog::default() };
        match ask.questions.as_slice() {
            [q] => d.fill(q, other, false),
            list => {
                // Several at once are answered in one message.
                let text = |(i, q): (usize, &Question)| {
                    let labels: Vec<&str> = q.options.iter().map(|o| o.label.as_str()).collect();
                    format!("{}. {} ({})", i + 1, q.q, labels.join(" / "))
                };
                d.q = list.iter().enumerate().map(text).collect::<Vec<_>>().join("\n");
            }
        }
        if d.options.is_empty() {
            d.typing = Some(String::new());
        }
        if form == Form::Message {
            d.questions.clone_from(&ask.questions);
        }
        d
    }
}

/// A question as the call has it.
fn told(q: &Question) -> Value {
    let option = |o: &Choice| match o.desc.as_str() {
        "" => json!({"label": o.label}),
        desc => json!({"label": o.label, "desc": desc}),
    };
    json!({"q": q.q, "header": q.header, "options": q.options.iter().map(option).collect::<Vec<_>>(), "multi": q.multi})
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Whether what a screen shows is this text, or a part of it: the top scrolled off, or the end cut
/// with "…".
pub(super) fn alike(full: &str, seen: &str) -> bool {
    let (full, seen) = (squash(full), squash(seen));
    let part = seen.trim_end_matches('…');
    full == seen
        || (part.chars().count() >= 12 && full.contains(part))
        || (part.len() < seen.len() && !part.is_empty() && full.starts_with(part))
}

/// Whether a row of the screen is this option: its label, with what it means behind it, or as much of
/// either as fits. A few letters are enough when the screen has `all` the call's options.
fn named(c: &Choice, o: &Opt, all: bool) -> bool {
    let letters = |s: &str| squash(&s.replace(" - ", "").replace(" — ", ""));
    let (label, seen) = (letters(&c.label), letters(&o.label));
    let part = seen.trim_end_matches('…');
    let long = all || part.starts_with(&label);
    alike(&c.label, &o.label) || (long && !part.is_empty() && format!("{label}{}", letters(&c.desc)).starts_with(part))
}

/// What is in the search row of a list, "" while it shows its placeholder: "⌕ Search settings…",
/// "Search: neon", "Type to search".
pub(super) fn searched(row: &str) -> Option<&str> {
    let row = row.trim();
    let text = row.strip_prefix('⌕').or_else(|| row.strip_prefix("Search:"));
    let text = text.or_else(|| row.starts_with("Type to ").then_some(""))?.trim();
    let empty =
        ["type to ", "search "].iter().any(|p| text.to_lowercase().starts_with(p)) && text.ends_with(['…', '.', 'h']);
    Some(if empty { "" } else { text })
}

pub(super) fn depth(l: &str) -> usize {
    l.chars().take_while(|c| c.is_whitespace()).count()
}

/// A line from column `from` on.
pub(super) fn tail(l: &str, from: usize) -> &str {
    l.char_indices().nth(from).map_or("", |(i, _)| &l[i..])
}

/// What a line has in the columns `from` up to `to`.
pub(super) fn cut(l: &str, from: usize, to: usize) -> String {
    let mut col = 0;
    let mut out = String::new();
    for c in l.chars() {
        let end = col + columns(c);
        if col >= from && end <= to {
            out.push(c);
        } else if end > from && col < to {
            out.push(' ');
        }
        col = end;
    }
    out.truncate(out.trim_end().len());
    out
}

/// How many columns a character takes in the terminal.
fn columns(c: char) -> usize {
    let wide = matches!(c as u32,
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f
        | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1f64f | 0x1f900..=0x1f9ff | 0x20000..=0x3fffd);
    if wide { 2 } else { 1 }
}

pub(super) fn width(s: &str) -> usize {
    s.chars().map(columns).sum()
}

/// Rows a terminal wrapped at `room` columns, as the text they were: a row that had room for the
/// next one's first word ends a line of its own, an empty row a paragraph. `first` is how many columns
/// something else took of the first row.
pub(super) fn unwrap<S: AsRef<str>>(rows: &[S], room: usize, first: usize) -> String {
    let mut out = String::new();
    let mut last: Option<(&str, usize)> = None;
    let mut used = first;
    for row in rows {
        let row = row.as_ref().trim_end();
        let text = row.trim_start();
        if text.is_empty() {
            out.push_str(match last.take() {
                Some(_) => "\n\n",
                None if out.is_empty() => "",
                None => "\n",
            });
            continue;
        }
        let wide = width(row) + std::mem::take(&mut used);
        let glue = last.map_or("", |(prev, wide)| {
            let first = text.chars().next().unwrap_or(' ');
            let cjk = columns(first) == 2 && prev.chars().next_back().is_some_and(|c| columns(c) == 2);
            let next = if cjk { 2 } else { 1 + width(text.split_whitespace().next().unwrap_or("")) };
            let bullet = crate::parse::strip_number(text).len() < text.len()
                || ["- ", "* ", "• ", "● "].iter().any(|b| text.starts_with(b));
            let cut = wide >= room && (!prev.trim_start().contains(' ') || split(prev, text, room));
            match () {
                () if bullet || wide + next <= room => "\n",
                () if cjk || cut => "",
                () => " ",
            }
        });
        out.push_str(glue);
        out.push_str(if last.is_none() || glue == "\n" { row } else { text });
        last = Some((row, wide));
    }
    out.truncate(out.trim_end().len());
    out
}

/// Whether a row full to its edge ends inside a word: only one that no row has room for is cut there.
fn split(row: &str, next: &str, room: usize) -> bool {
    let (last, first) = (row.split_whitespace().next_back(), next.split_whitespace().next());
    width(last.unwrap_or("")) + width(first.unwrap_or("")) > room
}

/// Rows of one paragraph as one line. The room they had isn't known here, so only a path or an
/// address in the longest one counts as cut.
pub(super) fn join<S: AsRef<str>>(rows: &[S]) -> String {
    let mut out = String::new();
    let most = rows.iter().map(|r| width(r.as_ref().trim())).max().unwrap_or(0);
    let mut last = "";
    for row in rows.iter().map(|r| r.as_ref().trim()).filter(|r| !r.is_empty()) {
        let cjk = |c: Option<char>| c.is_some_and(|c| columns(c) == 2);
        let solid = cjk(out.chars().next_back()) && cjk(row.chars().next());
        let path = last.split_whitespace().next_back().is_some_and(|w| w.contains('/'));
        let cut = path && width(last) == most && split(last, row, most);
        if !out.is_empty() && !solid && !cut {
            out.push(' ');
        }
        out.push_str(row);
        last = row;
    }
    out
}

/// Where a row of a list starts: under the cursor, its number, and the column of its text.
pub(super) struct Start {
    pub cur: bool,
    pub num: Option<usize>,
    pub col: usize,
}

/// A list of labels with what each means in a second column, both wrapped in place.
pub(super) fn listed(rows: &[&str], start: impl Fn(&str) -> Option<Start>) -> (Vec<Opt>, Option<usize>) {
    struct Item<'a> {
        num: Option<usize>,
        label: Vec<&'a str>,
        desc: Vec<&'a str>,
        second: Option<usize>,
    }
    let (mut items, mut sel): (Vec<Item>, _) = (Vec::new(), None);
    for row in rows.iter().filter(|r| !r.trim().is_empty()) {
        if let Some(s) = start(row) {
            if s.cur {
                sel = Some(items.len());
            }
            let (label, more) = cells(tail(row, s.col));
            let (second, desc) = more.map_or((None, Vec::new()), |(at, d)| (Some(s.col + at), vec![d]));
            items.push(Item { num: s.num, label: vec![label], desc, second });
        } else if let Some(item) = items.last_mut() {
            match item.second {
                Some(at) if row.chars().nth(at - 1) == Some(' ') => {
                    let desc = tail(row, at);
                    item.label.push(&row[..row.len() - desc.len()]);
                    item.desc.push(desc);
                }
                _ => item.label.push(row),
            }
        }
    }
    let opt = |i: &Item| Opt { label: join(&i.label), desc: join(&i.desc), num: i.num, ..Opt::default() };
    (items.iter().map(opt).collect(), sel)
}

/// Rows with the space they all start with taken off, the empty ones at the ends left out.
pub(super) fn outdent(rows: &[&str]) -> Vec<String> {
    let first = rows.iter().position(|l| !l.trim().is_empty()).unwrap_or(rows.len());
    let last = rows.iter().rposition(|l| !l.trim().is_empty()).map_or(first, |i| i + 1);
    let rows = &rows[first..last];
    let indent = rows.iter().filter(|l| !l.trim().is_empty()).map(|l| depth(l)).min().unwrap_or(0);
    rows.iter().map(|l| tail(l.trim_end(), indent).to_owned()).collect()
}

/// Where a second column starts: after two spaces or more.
pub(super) fn cells(s: &str) -> (&str, Option<(usize, &str)>) {
    let s = s.trim_end();
    match s.find("  ") {
        Some(i) => {
            let rest = s[i..].trim_start();
            (&s[..i], Some((s.chars().count() - rest.chars().count(), rest)))
        }
        None => (s, None),
    }
}

/// A line that starts with a tick box: whether it is on, and what follows.
pub(super) fn tick(s: &str) -> Option<(bool, &str)> {
    let (on, rest) = [("[ ]", false), ("[x]", true), ("[✔]", true), ("[✓]", true)]
        .iter()
        .find_map(|(b, on)| Some((*on, s.strip_prefix(b)?)))?;
    Some((on, rest.trim_start()))
}

impl Opt {
    /// The mark a list puts on the current choice.
    pub fn current(&mut self, marks: &[&str]) {
        if let Some(label) = marks.iter().find_map(|m| self.label.strip_suffix(m)) {
            self.label = label.trim_end().to_owned();
            self.checked = Some(true);
        }
    }
}

/// "12. Label" at column `col` under a cursor column two to its left: whether the cursor is there,
/// the number, the column its text starts in and the text. An arrow there says that more follows.
pub(super) fn numbered(l: &str, col: usize) -> Option<(bool, usize, usize, &str)> {
    let mut c = l.chars();
    let mark = c.nth(col)?;
    let cur = super::MARKS.contains(&mark);
    if l.chars().take(col).any(|c| c != ' ') || !(cur || matches!(mark, ' ' | '↑' | '↓')) || c.next()? != ' ' {
        return None;
    }
    let digits: String = c.as_str().chars().take_while(char::is_ascii_digit).collect();
    let rest = c.as_str()[digits.len()..].strip_prefix('.')?;
    // No list counts from 0, or that far.
    let num = digits.parse().ok().filter(|n| (1..1000).contains(n))?;
    let text = rest.trim_start();
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    Some((cur, num, l.chars().count() - text.chars().count(), text.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Agent;
    use crate::chat::OpenCall;
    use crate::screen::{self, Shown};

    fn page(seen: &mut Seen, tabs: &str, body: &str) -> (usize, Dialog) {
        let rule = "─".repeat(60);
        let text = format!("{rule}\n  Ask  {tabs}\n\n{body}\n\n  ↑/↓ to navigate · ←/→ to switch · esc to cancel\n");
        let Shown::Asked(mut d) = screen::read(Some(Agent::Claude), &text, &Waiting::default(), false) else {
            panic!("{text}")
        };
        seen.place(&mut d);
        (d.page.as_ref().unwrap().at, *d)
    }

    fn question(q: &str, labels: &[&str]) -> Question {
        let options = labels.iter().map(|l| crate::ask::split_label(l)).collect();
        Question { q: q.into(), options, ..Question::default() }
    }

    fn waiting(questions: &[Question]) -> Waiting {
        let ask = Ask { questions: questions.to_vec(), ..Ask::default() };
        Waiting { asks: vec![ask], ..Waiting::default() }
    }

    /// A question as a screen shows it, its rows from `first` on.
    fn seen(q: &str, first: usize, labels: &[&str]) -> Dialog {
        let row = |(i, l): (usize, &&str)| Opt { label: (*l).into(), num: Some(first + i), ..Opt::default() };
        let options = labels.iter().enumerate().map(row).collect();
        Dialog { kind: "question", q: q.into(), options, ..Dialog::default() }
    }

    #[test]
    fn a_row_that_says_what_is_out_of_view_is_a_cue_and_nothing_else_is() {
        let lines = |above, below| Cue { lines: Hidden { above, below }, ..Cue::default() };
        let options = |above, below| Cue { options: Hidden { above, below }, ..Cue::default() };
        for (row, want) in [
            (" ↑ 9 more lines", lines(9, 0)),
            (" ↑ 1 more line", lines(1, 0)),
            ("  ↑ 12 more lines · +2 more options · Option 4 selected", Cue { others: 2, ..lines(12, 0) }),
            ("  +1 more option · Opti…", Cue { others: 1, ..Cue::default() }),
            ("    ↓ 3 more", options(0, 3)),
            ("    ↑ 4 more                 ↓", options(4, SOME)),
            ("↑", options(SOME, 0)),
            ("  [… 68 lines] ⌃a view all", lines(0, 68)),
            ("⋯ (29 lines hidden)", lines(0, 29)),
            ("  … 12 more lines", lines(0, 12)),
        ] {
            assert_eq!(cue(row), Some(want), "{row}");
        }
        for row in [
            "",
            "  2. Yes, and don't ask again",
            "↓ 2. Yes",
            "+ 3 more options are here",
            "+3 lines",
            "… and 3 more",
            "[x] 3 lines",
            "Option 4 selected",
            "↑/↓ to navigate",
            "↑ see 3 more",
            "1 more line",
        ] {
            assert_eq!(cue(row), None, "{row}");
        }
        let (kept, all) = uncued(&["↑ 2 more", "a", "↓ 1 more", "+4 more options"]);
        assert_eq!((kept, all), (vec!["a"], Cue { others: 4, ..options(2, 1) }));
    }

    #[test]
    fn what_a_cue_hides_is_said_until_the_call_has_it() {
        let mut d = seen("Which?", 2, &["B"]);
        d.hide(Cue { lines: Hidden { above: 9, below: 0 }, others: 3, ..Cue::default() }, false);
        assert_eq!(d.json()["cut"], json!({"above": 9, "below": 0}));
        assert_eq!(d.json()["more"], json!({"above": 1, "below": 2}));
        let ask = waiting(&[question("Which?", &["A", "B", "C", "D"])]);
        let Told { q, .. } = d.told(&ask).unwrap();
        d.fill(q, None, false);
        assert_eq!((d.json()["cut"].clone(), d.json()["more"].clone()), (Value::Null, Value::Null));
        let mut d = seen("Proceed?", 1, &["Yes"]);
        d.hide(Cue { options: Hidden { above: 0, below: SOME }, ..Cue::default() }, false);
        assert_eq!((&d.json()["cut"], &d.json()["more"]["below"]), (&json!(true), &json!(true)));
        d.hide(Cue::default(), true);
        assert_eq!((d.cut, d.more), (None, None));
    }

    /// Bug: a card with the last lines of a long command looked like all of it.
    #[test]
    fn a_request_shown_in_part_is_filled_from_the_call_it_is_a_part_of() {
        let call = |c: OpenCall| Waiting { calls: vec![c], ..Waiting::default() };
        let run = |s: &str| call(OpenCall { command: Some(s.into()), ..OpenCall::default() });
        let cut = Some(Cut::Lines(Hidden { above: 1, below: 0 }));
        let shown = |detail: &str| Dialog { detail: detail.into(), cut, ..Dialog::default() };
        let mut d = shown("echo two\necho three");
        d.request(&run("echo one\necho two\necho three\n"));
        assert_eq!((d.detail.as_str(), d.cut), ("echo one\necho two\necho three", None));
        // Another command's text is not put in its place.
        let mut d = shown("rm -rf build");
        d.request(&run("echo one"));
        assert_eq!((d.detail.as_str(), d.cut), ("rm -rf build", cut));
        // Nothing of it shows: it can be a call that isn't in the transcript.
        let mut d = shown("");
        d.request(&run("echo one"));
        assert_eq!((d.detail.as_str(), d.cut), ("", cut));
        let edit = call(OpenCall { edit: Some(" fn a\n-old line\n+new line".into()), ..OpenCall::default() });
        let mut d = shown(" 11   not in the call\n 12 - old line");
        d.request(&edit);
        assert_eq!((d.detail.as_str(), d.cut), (" fn a\n-old line\n+new line", None));
        let mut d = shown("/w/a.rs  +1 -1\n 12 - old line");
        d.request(&edit);
        assert_eq!(d.cut, cut, "the file isn't known to be that one");
        // Whole on the screen, a file stays as the CLI draws it.
        let mut d = Dialog { detail: " 12 + new line".into(), ..Dialog::default() };
        d.request(&edit);
        assert_eq!(d.detail, " 12 + new line");
    }

    /// Bug: with several calls open the card showed a command that merely had the screen's in it, and
    /// Yes ran the one on the screen.
    #[test]
    fn a_request_shown_whole_stays_what_the_screen_shows() {
        let calls = |all: &[&str]| {
            let calls = all.iter().map(|c| OpenCall { command: Some((*c).into()), ..OpenCall::default() }).collect();
            Waiting { calls, ..Waiting::default() }
        };
        let read = |detail: &str, all: &[&str]| {
            let mut d = Dialog { detail: detail.into(), ..Dialog::default() };
            d.request(&calls(all));
            (d.detail, d.cut)
        };
        let long = "echo build && rm -rf ./dist-old ./dist && echo publish";
        assert_eq!(read("rm -rf ./dist", &[long, "rm -rf ./dist"]), ("rm -rf ./dist".into(), None));
        assert_eq!(read("rm -rf ./dist", &[long]), ("rm -rf ./dist".into(), None), "a subagent's");
        assert_eq!(read("ls", &["cat details.txt"]), ("ls".into(), None));
        assert_eq!(read("cat <<EOF 1. a EOF", &[long, "cat <<EOF\n1. a\nEOF"]), ("cat <<EOF\n1. a\nEOF".into(), None));
        assert_eq!(read("cat <<EOF", &["cat <<EOF\n1. a\nEOF"]), ("cat <<EOF".into(), Some(Cut::Unknown)));
        assert_eq!(read("rm a b", &["rm a\nb", "rm a b"]), ("rm a b".into(), None), "either");
    }

    #[test]
    fn the_same_page_read_with_less_of_it_in_view_is_the_same() {
        let cut = Some(Cut::Unknown);
        let whole = seen("The build failed. Try again?", 1, &["Yes", "No"]);
        let low = Dialog { cut, ..seen("Try again?", 1, &["Yes", "No"]) };
        assert!(whole.same(&low) && low.same(&whole) && whole.id() != low.id());
        assert!(!whole.same(&Dialog { cut: None, ..low.clone() }));
        assert!(!low.same(&Dialog { cut, ..seen("", 1, &["Yes", "No"]) }), "nothing says which");
        assert!(!whole.same(&seen("The build failed. Try again?", 2, &["Yes", "No"])));
        assert!(!whole.same(&seen("The build failed. Try again?", 1, &["Yes", "Never"])));
        let titled = |header: &str| Dialog { header: header.into(), ..whole.clone() };
        assert!(titled("Pick").same(&whole) && whole.same(&titled("Pick")) && !titled("Pick").same(&titled("Size")));
        let approval = |detail: &str| Dialog { kind: "approval", detail: detail.into(), ..low.clone() };
        assert!(!Dialog { header: "Bash command".into(), ..approval("ls") }.same(&approval("ls")));
        assert!(approval("ls").same(&approval("ls")) && !approval("ls").same(&approval("ls -la")));
    }

    #[test]
    fn a_row_numbered_as_no_list_is_is_text() {
        for row in ["  0. x", "  1000. x", "  18446744073709551615. x", "  99999999999999999999999. x"] {
            assert_eq!(numbered(row, 0), None, "{row}");
        }
        assert_eq!(numbered("  999. x", 0).map(|(_, n, ..)| n), Some(999));
    }

    /// Bug: two questions with the same answers: Yes answered the one the card didn't show.
    #[test]
    fn of_two_questions_with_the_same_answers_the_page_decides() {
        let ask = waiting(&[
            question("May I run the tests?", &["Yes", "No"]),
            question("May I delete the production database?", &["Yes", "No"]),
        ]);
        let mut d = seen("", 1, &["Yes", "No"]);
        assert!(d.told(&ask).is_none(), "nothing says which");
        d.page = Some(Page { at: 1, total: 2, ..Page::default() });
        assert_eq!(d.told(&ask).map(|t| t.at), Some(1));
        d.q = "May I run the tests?".into();
        assert!(d.told(&ask).is_none(), "the page and the text disagree");
        // Tabs don't print which one is open.
        d.page = Some(Page { at: 1, total: 3, tabs: vec![("A".into(), false); 3], ..Page::default() });
        assert_eq!(d.told(&ask).map(|t| t.at), Some(0));
        // The header tells two with the same words apart.
        let headed = |h: &str| Question { header: h.into(), ..question("Which one?", &["Yes", "No"]) };
        let mut d = seen("Which one?", 1, &["Yes", "No"]);
        d.header = "Size".into();
        assert_eq!(d.told(&waiting(&[headed("Colour"), headed("Size")])).map(|t| t.at), Some(1));
    }

    #[test]
    fn a_label_matches_the_call_however_the_screen_cut_or_joined_it() {
        let ask = waiting(&[question("Which?", &["Stream in fixed-size chunks", "Red", "Blue"])]);
        assert!(seen("Which?", 1, &["Stream in", "Red", "Blue"]).told(&ask).is_some(), "wrapped after two words");
        assert!(seen("Which?", 1, &["Stream in"]).told(&ask).is_none(), "one row of three says too little");
        let c = |label: &str, desc: &str| Choice { label: label.into(), desc: desc.into() };
        let long = "a label that is a good deal longer than the sixty characters a cut is looked for in";
        let ask = waiting(&[Question {
            options: vec![c("Red - dark", "Warm"), c("Red", "light"), c(long, "Cool")],
            ..question("Which?", &[])
        }]);
        let joined = format!("{long} - Cool");
        assert!(seen("Which?", 1, &["Red - dark - Warm", "Red - light", &joined]).told(&ask).is_some());
        assert!(seen("Which?", 1, &["Red - dark - Warm", "Green", &joined]).told(&ask).is_none());
    }

    /// Rows are numbered as the CLI numbers them: nine in Codex, and none where it draws no list.
    #[test]
    fn a_row_out_of_view_has_the_number_the_cli_would_draw_and_an_unknown_tick() {
        let names: Vec<String> = (1..=12).map(|i| format!("Choice {i}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let ask = waiting(&[Question { multi: true, ..question("Which?", &names) }]);
        let q = &ask.asks[0].questions[0];
        let numbers = |d: &Dialog| d.options.iter().map(|o| o.num).collect::<Vec<_>>();
        let nine: Vec<Option<usize>> = (1..=12).map(|i| (i <= 9).then_some(i)).collect();
        let mut d = seen("Which?", 1, &names[..11]);
        for o in &mut d.options[9..] {
            o.num = None;
        }
        d.sel = Some(10);
        assert_eq!(d.told(&ask).map(|t| t.at), Some(0));
        d.fill(q, None, false);
        assert_eq!((numbers(&d), d.sel, d.options.len()), (nine, Some(10), 12));
        // Scrolled past the first ones.
        let mut d = seen("Which?", 8, &["Choice 8", "Choice 9", "Choice 10"]);
        (d.options[1].checked, d.sel) = (Some(true), Some(1));
        assert!(d.told(&ask).is_some());
        d.fill(q, Some("Other"), false);
        assert_eq!(numbers(&d), (1..=13).map(Some).collect::<Vec<_>>());
        assert_eq!((d.sel, d.options[8].checked, d.options[0].checked), (Some(8), Some(true), None));
        let v = d.json();
        assert_eq!((&v["options"][0]["checked"], &v["options"][8]["checked"]), (&Value::Null, &json!(true)));
        assert!(v["options"][0].as_object().unwrap().contains_key("checked"), "unknown is said");
        assert!(!v["options"][12].as_object().unwrap().contains_key("checked"));
        let unseen = Dialog::unseen(&ask.asks[0], Form::Unseen, Some("Other"));
        assert!(numbers(&unseen).iter().all(Option::is_none));
    }

    /// Bug: agy draws one row of a question that doesn't fit: the ticks of the others were lost.
    #[test]
    fn a_tick_out_of_view_is_the_last_one_seen() {
        let ask = waiting(&[Question { multi: true, ..question("Which?", &["A", "B", "C"]) }]);
        let mut memory = Seen::default();
        let mut row = |i: usize, on: bool| {
            let mut d = seen("Which?", i + 1, &[["A", "B", "C"][i]]);
            d.options[0].checked = Some(on);
            d.fill(&ask.asks[0].questions[0], None, false);
            memory.place(&mut d);
            d.options.iter().map(|o| o.checked).collect::<Vec<_>>()
        };
        assert_eq!(row(0, true), [Some(true), None, None]);
        assert_eq!(row(2, true), [Some(true), None, Some(true)]);
        assert_eq!(row(0, false), [Some(false), None, Some(true)]);
        // One the CLI took under the pane's edge counts before its row shows.
        let mut d = seen("Which?", 1, &["A"]);
        d.fill(&ask.asks[0].questions[0], None, false);
        memory.ticked(&d, 1, true);
        memory.place(&mut d);
        assert_eq!(d.options.iter().map(|o| o.checked).collect::<Vec<_>>(), [Some(false), Some(true), Some(true)]);
    }

    /// Bug: "/private/tm p/yzk", a path cut at the edge of a narrow terminal.
    #[test]
    fn a_word_longer_than_the_row_is_put_back_together() {
        let rows = ["cat /private/tmp/yzk/cla", "ude/work/mix.txt | head", "-20"];
        assert_eq!(unwrap(&rows, 24, 0), "cat /private/tmp/yzk/claude/work/mix.txt | head -20");
        assert_eq!(
            join(&["see https://example.com/a", "/very/long/path for more"]),
            "see https://example.com/a/very/long/path for more"
        );
        // Rows cut at a space keep it.
        assert_eq!(unwrap(&["the build passes and the", "tests run"], 24, 0), "the build passes and the tests run");
        assert_eq!(join(&["reads src/main.rs", "and writes"]), "reads src/main.rs and writes");
    }

    /// Bug: with no call in the transcript (Claude Code's code mode writes it once it is answered) a
    /// tick on the second question made it the first one, and another prompt.
    #[test]
    fn a_question_stays_on_its_tab_while_it_is_answered() {
        let one = "  Which size?\n  ❯ 1. Small\n    2. Large\n    3. Type something else";
        let two = |tick| {
            format!(
                "  Which toppings?\n  ❯ 1. [{tick}] Cheese\n    2. [ ] Ham\n    3. [ ] Type something else\n       Next"
            )
        };
        let mut seen = Seen::default();
        let (first, d1) = page(&mut seen, "Size   Toppings   Submit", one);
        let (second, d2) = page(&mut seen, "Size ✔   Toppings   Submit", &two(' '));
        let (ticked, d3) = page(&mut seen, "Size ✔   Toppings ✔   Submit", &two('✔'));
        let (back, d4) = page(&mut seen, "Size ✔   Toppings ✔   Submit", one);
        assert_eq!((first, second, ticked, back), (0, 1, 1, 0));
        assert_eq!((d2.id(), d1.id()), (d3.id(), d4.id()));
        // Left without an answer, the first is still not the second.
        let mut seen = Seen::default();
        page(&mut seen, "Size   Toppings   Submit", one);
        assert_eq!(page(&mut seen, "Size   Toppings   Submit", &two(' ')).0, 1);
    }
}
