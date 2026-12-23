//! The keys that answer a dialog, per harness. Pure: a dialog as it is on the screen now, what the
//! person chose, and the steps that do it. A cursor never moves past a list's end: some lists wrap
//! there, and Claude Code counts the extra steps without showing them. Each key that decides goes in
//! right after a look that found the dialog, and the cursor, where the plan has them.

use crate::agent::Agent;
use crate::screen::dialog::{Dialog, Form, Opt, Page};
use serde_json::Value;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Pick(usize),
    Toggle(usize),
    Text(String),
    /// The same beside a choice of the person's: a note of Codex'.
    Note(usize, String),
    Submit,
    Page(i64),
    Cancel,
}

impl Act {
    pub fn of(v: &Value) -> Option<Act> {
        let index = |v: &Value| v.as_u64().map(|i| i as usize);
        if let (Some(on), Some(text), 2) = (index(&v["on"]), v["text"].as_str(), v.as_object()?.len()) {
            return Some(Act::Note(on, text.to_owned()));
        }
        let o = v.as_object().filter(|o| o.len() == 1)?;
        let (key, v) = o.iter().next()?;
        match key.as_str() {
            "pick" => index(v).map(Act::Pick),
            "toggle" => index(v).map(Act::Toggle),
            "text" => v.as_str().map(|s| Act::Text(s.to_owned())),
            "submit" => (v == true).then_some(Act::Submit),
            "cancel" => (v == true).then_some(Act::Cancel),
            "page" => v.as_i64().filter(|n| n.abs() == 1).map(Act::Page),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Keys(Vec<String>),
    /// The key that takes this row for the session only, once the list has it marked and says that key.
    Session(usize),
    /// Wait until the cursor is on this row.
    On(usize),
    /// Wait until the screen has the line to type in open, and empty it.
    Typing,
    /// Close that line with this key.
    Close(&'static str),
    /// Wait until this question is the one that shows.
    At(usize),
    /// Wait until this row, the CLI's own, has no answer in it.
    Empty(usize),
    /// Into that line, whole, and Enter.
    Paste(String),
    /// An ordinary message: the question is asked in the conversation.
    Message(String),
}

/// How often `key`.
fn times(key: &str, n: usize) -> Vec<String> {
    vec![key.to_owned(); n]
}

fn key(key: &str) -> Step {
    Step::Keys(vec![key.to_owned()])
}

pub const GONE: &str = "The choices have changed. Check the terminal and choose again.";
const LOW: &str = "The terminal is too low to show which choice is marked. Make its pane taller.";
const NOT_FOR_SESSION: &str = "The terminal is too low to switch safely. Make its pane taller.";
/// What went in may still be taken, so it isn't handed back.
pub const SILENT: &str = "The agent doesn't answer. What you sent may still go in: check the terminal.";

pub fn plan(agent: Agent, d: &Dialog, act: &Act) -> Result<Vec<Step>, String> {
    if let Some(why) = d.stuck
        && *act != Act::Cancel
    {
        return Err(why.to_owned());
    }
    let role = |i: usize| d.options.get(i).and_then(|o| o.role);
    if d.form == Form::Message {
        return match act {
            Act::Pick(i) => d.options.get(*i).map(|o| vec![Step::Message(o.label.clone())]).ok_or_else(|| GONE.into()),
            Act::Text(text) | Act::Note(_, text) if !text.trim().is_empty() => Ok(vec![Step::Message(text.clone())]),
            _ => Err("Answer this in a message.".into()),
        };
    }
    match act {
        Act::Cancel => Ok(cancel(agent, d)),
        Act::Page(by) => page(agent, d, *by),
        Act::Text(text) => write(agent, d, text, None),
        Act::Note(on, _) if *on >= d.options.len() => Err(GONE.into()),
        Act::Note(on, text) => write(agent, d, text, Some(*on)),
        Act::Submit => submit(agent, d),
        Act::Pick(i) | Act::Toggle(i) if *i >= d.options.len() => Err(GONE.into()),
        Act::Pick(i) if matches!(role(*i), Some("submit" | "next" | "done")) => submit(agent, d),
        Act::Pick(i) | Act::Toggle(i) if d.multi && role(*i).is_none() => toggle(agent, d, *i),
        Act::Pick(i) => pick(agent, d, *i),
        Act::Toggle(_) => Err(GONE.into()),
    }
}

/// The rows as the CLI counts them: pi's one-by-one question drops a choice once it is taken, and a
/// low pane has rows out of view.
fn row(d: &Dialog, i: usize) -> usize {
    if let Some(more) = d.more {
        let last = d.options.iter().filter_map(|o| o.num).max().unwrap_or(0);
        let bare = d.options[..i].iter().filter(|o| o.num.is_none()).count();
        // Codex has rows without one past its ninth, right behind it.
        let below = if d.options[i].role.is_some() { more.below } else { 0 };
        return d.options[i].num.map_or(last + below + bare, |n| n - 1);
    }
    let gone = |o: &Opt| d.form == Form::OneByOne && o.checked == Some(true);
    d.options[..i].iter().filter(|o| !gone(o)).count()
}

/// The cursor to row i, and `then` once it is there.
fn to(d: &Dialog, i: usize, then: Option<&str>) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    let unseen = |o: &Opt| o.role.is_none() && o.checked.is_none();
    if d.multi && d.form == Form::OneByOne && d.options[..=i].iter().any(unseen) {
        if d.options[i].role.is_some() {
            // Those are always the last ones, and the cursor stops at the end: counted from there.
            let mut all = times("down", d.options.len());
            all.extend(times("up", d.options.len() - 1 - i));
            steps.extend([Step::Keys(all), Step::On(i)]);
            steps.extend(then.map(key));
            return Ok(steps);
        }
        // It may be taken already, and its row gone.
        return Err("The terminal is too low to show which choices are taken. Make its pane taller.".into());
    }
    let counts = matches!(d.form, Form::OneByOne | Form::Tabbed) && d.kind != "approval";
    if d.form == Form::Boxed || d.sel.is_none() && counts {
        // Its cursor is a colour the text doesn't have, or below the pane. It stops at the ends: from the top.
        let mut all = times("up", d.options.len());
        all.extend(times("down", row(d, i)));
        steps.push(Step::Keys(all));
    } else {
        let sel = d.sel.ok_or(LOW)?;
        let (from, to) = (row(d, sel), row(d, i));
        let (back, on) = if d.picker.track { ("left", "right") } else { ("up", "down") };
        if from != to {
            steps.extend([Step::Keys(times(if to > from { on } else { back }, to.abs_diff(from))), Step::On(i)]);
        }
    }
    steps.extend(then.map(key));
    Ok(steps)
}

/// The digit of row i, where the harness acts on digits.
fn digit(agent: Agent, d: &Dialog, i: usize) -> Option<String> {
    let acts = agent != Agent::Pi && (d.form == Form::Question || d.kind == "approval");
    // Its question whether to submit with some left open only moves to a digit's row.
    if agent == Agent::Codex && matches!(d.options[i].role, Some("submit" | "cancel")) {
        return None;
    }
    let n = d.options[i].num?;
    (acts && n <= 9).then(|| n.to_string())
}

/// `then`, after an open line of text is closed so that keys reach the list again.
fn listed(agent: Agent, d: &Dialog, then: Vec<Step>) -> Result<Vec<Step>, String> {
    let close = match (agent, d.form) {
        _ if d.typing.is_none() || d.picker.selector.is_some() => None,
        // The line is a row of the list: moving off it is enough, and to() does that.
        (Agent::Claude, Form::Question) | (Agent::Pi, Form::Rpiv) => None,
        (Agent::Claude | Agent::Codex, _) => Some("tab"),
        (Agent::Pi, Form::Tabbed | Form::Boxed) | (Agent::Agy, Form::Question) => Some("esc"),
        _ => return Err("Send what you are writing, or cancel it, first.".into()),
    };
    Ok(close.map(Step::Close).into_iter().chain(then).collect())
}

fn pick(agent: Agent, d: &Dialog, i: usize) -> Result<Vec<Step>, String> {
    // A row without a number between numbered ones is a line of the request, not an answer to it.
    if d.kind == "approval" && d.options[i].num.is_none() && d.options.iter().any(|o| o.num.is_some()) {
        return Err(GONE.into());
    }
    // Its note goes with it on Enter. Closing the notes would clear it.
    if agent == Agent::Codex && note(&d.options[i]).is_some() {
        return if d.typing.is_some() { Ok(vec![key("enter")]) } else { to(d, i, Some("enter")) };
    }
    if let Some(n) = digit(agent, d, i) {
        // In Claude Code's own line a digit is text.
        let line = agent == Agent::Claude && d.form == Form::Question && d.typing.is_some();
        let steps = match d.sel.filter(|&s| line && s > 0) {
            Some(s) => to(d, s - 1, Some(&n))?,
            None => vec![key(&n)],
        };
        let cleared = noted(agent, d).into_iter().flat_map(|i| [key("esc"), Step::Empty(i)]);
        return listed(agent, d, cleared.chain(steps).collect());
    }
    // Codex' list of models opens the one of their levels on Enter; every other Enter in a list of
    // theirs saves the choice as the default.
    let saves = match agent {
        Agent::Claude => d.picker.selector.is_some(),
        Agent::Codex => d.picker.session.is_some() || d.picker.selector.is_some_and(|s| s != "model"),
        Agent::Agy | Agent::Pi => false,
    };
    if saves && d.options[i].role != Some("more") {
        let mut steps = to(d, i, None)?;
        steps.push(Step::Session(i));
        return listed(agent, d, steps);
    }
    listed(agent, d, to(d, i, Some("enter"))?)
}

fn toggle(agent: Agent, d: &Dialog, i: usize) -> Result<Vec<Step>, String> {
    if d.form == Form::OneByOne && d.options[i].checked == Some(true) {
        return Err("pi can't take back a choice it already has.".into());
    }
    // Claude Code takes a digit for text in its own line, and ignores it on Submit.
    let own = agent == Agent::Claude && d.sel.is_some_and(|s| d.options[s].role.is_some());
    if let Some(n) = digit(agent, d, i).filter(|_| !own) {
        return listed(agent, d, vec![key(&n)]);
    }
    let takes = if matches!(d.form, Form::OneByOne | Form::Boxed) { "enter" } else { "space" };
    listed(agent, d, to(d, i, Some(takes))?)
}

fn submit(agent: Agent, d: &Dialog) -> Result<Vec<Step>, String> {
    let enter = || Ok(vec![key("enter")]);
    let done = d.options.iter().position(|o| matches!(o.role, Some("submit" | "next" | "done")));
    if let Some(i) = done {
        let review = d.page.as_ref().is_some_and(|p| p.review);
        if review && matches!(d.form, Form::Tabbed | Form::Boxed) {
            return enter();
        }
        return pick(agent, d, i);
    }
    let written = d.typing.as_deref().is_some_and(|t| !t.is_empty());
    match (agent, d.form) {
        (_, Form::Input | Form::Editor) => enter(),
        (Agent::Pi, Form::Boxed) if d.multi => {
            // One question: its Confirm page says nothing new.
            let one = d.page.as_ref().is_some_and(|p| p.total == 2);
            listed(agent, d, if one { vec![key("tab"), Step::At(1), key("enter")] } else { vec![key("tab")] })
        }
        (Agent::Agy, Form::Question) if d.multi && !written => {
            // Enter on the last row opens its line instead.
            let last = d.sel.filter(|&i| i > 0 && d.options[i].role == Some("other"));
            listed(agent, d, last.map_or_else(enter, |i| to(d, i - 1, Some("enter")))?)
        }
        _ if d.typing.is_some() => enter(),
        _ => Err(GONE.into()),
    }
}

fn page(agent: Agent, d: &Dialog, by: i64) -> Result<Vec<Step>, String> {
    let there = |p: &&Page| p.guessed || (0..p.total as i64).contains(&(p.at as i64 + by));
    d.page.as_ref().filter(there).ok_or("There is no such question.")?;
    let (back, on) = match (agent, d.form) {
        (_, Form::OneByOne) => return Err("pi asks these one after another; it can't go back.".into()),
        // In its line of notes the arrows move in the text, and Tab empties it.
        (Agent::Codex, _) if d.typing.is_some() => ("ctrl+p", "ctrl+n"),
        (_, Form::Rpiv) => ("shift+tab", "tab"),
        _ => ("left", "right"),
    };
    let turn = if by < 0 { back } else { on };
    match (agent, d.form) {
        (_, Form::Input) | (Agent::Codex, _) => Ok(vec![key(turn)]),
        // In its line of text they move in the text, and on Submit they do nothing.
        (Agent::Claude, _) => {
            let last = d.options.iter().position(|o| o.role.is_some()).unwrap_or(0);
            match d.sel.filter(|&i| last > 0 && i >= last) {
                Some(_) => to(d, last - 1, Some(turn)),
                None => Ok(vec![key(turn)]),
            }
        }
        _ => listed(agent, d, vec![key(turn)]),
    }
}

/// pi's own line holds one row, and drops the breaks of what is pasted: they become spaces.
fn one_line(agent: Agent, d: &Dialog, text: &str) -> String {
    if agent == Agent::Pi && matches!(d.form, Form::Input | Form::OneByOne | Form::Boxed | Form::Rpiv) {
        return text.split(['\r', '\n']).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    }
    text.to_owned()
}

/// Into the line of the CLI's own row, or into the notes of choice `on`.
fn write(agent: Agent, d: &Dialog, text: &str, on: Option<usize>) -> Result<Vec<Step>, String> {
    let on = on.filter(|_| agent == Agent::Codex && d.form == Form::Question);
    let own = on.or_else(|| d.options.iter().position(|o| o.role == Some("other")));
    if d.picker.selector.is_some() {
        return Err("Search the list in the terminal.".into());
    }
    if text.trim().is_empty() {
        return match own {
            // An optional field may stay empty.
            _ if d.form == Form::Input && d.typing.as_deref() == Some("") => submit(agent, d),
            // What was written there before is taken back.
            Some(i) if d.multi && d.form != Form::OneByOne => {
                let mut steps = open(agent, d, i)?;
                steps.push(Step::Typing);
                // vg takes an emptied line only on Enter.
                steps.extend((d.form == Form::Boxed).then(|| key("enter")));
                steps.push(Step::Empty(i));
                Ok(steps)
            }
            _ => Err("Write an answer first.".into()),
        };
    }
    let mut steps = match own {
        // The line is open on another row, whose answer it would be.
        Some(i) if on.is_some() && d.typing.is_some() && d.sel != on => {
            let mut steps = vec![Step::Close("tab")];
            steps.extend(to(d, i, Some("tab"))?);
            steps
        }
        Some(i) => open(agent, d, i)?,
        None if d.typing.is_some() => Vec::new(),
        None => return Err("Choose an answer before sending a message.".into()),
    };
    steps.extend([Step::Typing, Step::Paste(one_line(agent, d, text))]);
    Ok(steps)
}

/// The line of row `own` open, whatever it holds.
fn open(agent: Agent, d: &Dialog, own: usize) -> Result<Vec<Step>, String> {
    match agent {
        // A note belongs to the row it was opened on, which stays the answer.
        Agent::Codex => match d.typing.as_deref() {
            Some("") => Ok(Vec::new()),
            Some(_) => Ok(vec![Step::Close("tab"), key("tab")]),
            None => to(d, own, Some("tab")),
        },
        _ if d.typing.is_some() && d.sel == Some(own) => Ok(Vec::new()),
        Agent::Agy => match digit(agent, d, own) {
            Some(n) => Ok(vec![key(&n)]),
            None => to(d, own, Some("enter")),
        },
        _ => to(d, own, matches!(d.form, Form::OneByOne | Form::Tabbed | Form::Boxed).then_some("enter")),
    }
}

/// What the person wrote beside a choice of Codex'.
pub fn note(o: &Opt) -> Option<&str> {
    o.note.as_deref().filter(|n| !n.trim().is_empty())
}

/// A question of Codex' one came back to shows its old note without the keys being in it. The note
/// would go along with another choice, and the first Esc only clears it.
fn noted(agent: Agent, d: &Dialog) -> Option<usize> {
    let has = |o: &Opt| note(o).is_some() || o.role == Some("other") && !o.desc.is_empty();
    d.options.iter().position(has).filter(|_| agent == Agent::Codex && d.form == Form::Question && d.typing.is_none())
}

fn cancel(agent: Agent, d: &Dialog) -> Vec<Step> {
    let mut steps: Vec<Step> = noted(agent, d).into_iter().flat_map(|i| [key("esc"), Step::Empty(i)]).collect();
    // The first Esc only closes the line, or clears the search.
    let closes = match (agent, d.form) {
        (Agent::Codex | Agent::Agy, Form::Question) | (Agent::Pi, Form::Tabbed | Form::Boxed) => true,
        _ => agent == Agent::Agy && d.picker.selector.is_some(),
    };
    if closes && d.typing.is_some() {
        steps.push(Step::Close("esc"));
    }
    steps.push(key("esc"));
    // agy's Esc leaves a question for the next one; behind the last it would stop the turn.
    if let Some(p) = d.page.as_ref().filter(|_| agent == Agent::Agy) {
        steps.extend((p.at + 1..p.total).flat_map(|i| [Step::At(i), key("esc")]));
    }
    steps
}

/// The terminal a dialog is in.
pub trait Terminal {
    /// The dialog on its screen now.
    fn read(&mut self) -> Result<Option<Dialog>, String>;
    fn keys(&mut self, keys: &[String]) -> Result<(), String>;
    /// Text, whole, without the Enter.
    fn paste(&mut self, text: &str) -> Result<(), String>;
    /// Whether the person gave this up meanwhile.
    fn stopped(&self) -> bool;
    /// Whether the end of `text` stands in the agent's line, and has pushed its question off the screen.
    fn ends(&mut self, _text: &str) -> Result<bool, String> {
        Ok(false)
    }
    /// Until this is over a stop cuts no key short: what goes in has to come out again.
    fn whole(&mut self, _on: bool) {}
    /// How long a program that shows nothing of what went in is waited for.
    fn patience(&self) -> Duration;
}

/// How long a key may take to show, and the gap between two of pi's lists.
pub const SHOWS: Duration = Duration::from_secs(2);
pub const BETWEEN: Duration = Duration::from_secs(1);
pub const LOOK: Duration = Duration::from_millis(8);

/// Types an "x" and takes it back, whatever comes up in between. A program takes its input in order:
/// once the "x" shows, everything that went in before it has been taken. `seen` says what it found;
/// None when that took too long.
pub fn probe<P, T: Terminal, R>(
    at: &mut P,
    t: impl Fn(&mut P) -> &mut T,
    mut seen: impl FnMut(&mut P) -> Result<Option<R>, String>,
) -> Result<Option<R>, String> {
    t(at).whole(true);
    let by = Instant::now() + t(at).patience();
    let mut found = t(at).keys(&["x".to_owned()]).map(|()| None);
    while let Ok(None) = found {
        found = seen(at);
        if t(at).stopped() || Instant::now() > by {
            break;
        }
        std::thread::sleep(LOOK);
    }
    // herdr-core answers in order: once it has answered the look, it has the key.
    let gone = t(at).keys(&["backspace".to_owned()]).and_then(|()| t(at).read());
    t(at).whole(false);
    if t(at).stopped() {
        return Err(crate::hand::STOPPED.into());
    }
    gone?;
    found
}

/// Does the steps for `d`. A step whose dialog is no longer the one that shows ends it, and so does
/// one that has no effect in time: nothing is typed after that. `left` is what stood in the CLI's own
/// line and had to leave it.
pub fn run(d: &Dialog, steps: Vec<Step>, t: &mut impl Terminal, left: &mut Option<String>) -> Result<(), String> {
    let mut at = Place { t, id: d.id(), d: d.clone() };
    for step in steps {
        match step {
            Step::Keys(keys) => {
                at.here()?;
                at.t.keys(&keys)?;
            }
            Step::On(i) => {
                let (id, label) = (at.id.clone(), d.options[i].label.clone());
                let there = |d: &Dialog| match d.sel {
                    // On a row below the pane's edge. A request isn't answered unseen.
                    None => d.kind != "approval",
                    Some(sel) if d.id() != id => d.options[sel].label == label,
                    sel => sel == Some(i),
                };
                at.until(SHOWS, there)?.ok_or("The agent's cursor didn't move. Try again.")?;
            }
            Step::At(i) => at.page(
                |d, was| d.form == was.form && d.page.as_ref().is_some_and(|p| p.at == i),
                "The agent didn't go to the next question.",
            )?,
            Step::Close(key) => {
                let had = at.here()?.typing;
                // On a page one comes back to, Codex' first Tab only goes into its notes.
                let tries = if key == "tab" { 3 } else { 1 };
                let mut open = true;
                for _ in 0..tries {
                    at.t.keys(&[key.to_owned()])?;
                    open = at.until(SHOWS / tries, |d| d.typing.is_none())?.is_none();
                    if !open {
                        break;
                    }
                }
                if open {
                    return Err("The agent kept its line open. Check the terminal.".into());
                }
                keep(left, had);
            }
            Step::Typing => {
                // pi opens the line of its one-by-one question in its place.
                let opened = |d: &Dialog, was: &Dialog| {
                    (d.typing.is_some() || d.blind)
                        && (d.id() == was.id() || d.same(was) || was.form == Form::OneByOne && d.form == Form::Input)
                };
                at.page(opened, "The agent didn't open a line to write in.")?;
                let had = at.here()?.typing.unwrap_or_default();
                if !had.is_empty() {
                    // Twice a line: the text of one, then the break before it.
                    at.t.keys(&times("ctrl+u", 2 * had.lines().count().max(1) - 1))?;
                    at.until(SHOWS, |d| d.typing.as_deref() == Some(""))?
                        .ok_or("The agent's line didn't empty. Check the terminal.")?;
                    keep(left, Some(had));
                }
            }
            Step::Empty(i) => drop(
                at.until(SHOWS, |d| {
                    d.options.get(i).is_some_and(|o| o.checked != Some(true) && o.desc.is_empty() && note(o).is_none())
                })?
                .ok_or("The agent kept what was written. Check the terminal.")?,
            ),
            Step::Paste(text) => {
                let blind = at.here()?.blind;
                at.t.paste(&text)?;
                if blind {
                    // The line is under the pane's edge: the Enter goes in behind it, unseen.
                    at.t.keys(&["enter".to_owned()])?;
                    at.passed()?;
                    continue;
                }
                // The Enter only once the text is seen in this line: into whatever else came up
                // meanwhile it would be an answer.
                let by = Instant::now() + SHOWS;
                let (_, sel) = loop {
                    if let Some(line) = at.line(&text)? {
                        break line;
                    }
                    if Instant::now() > by {
                        let line = probe(&mut at, |at| at.t, |at| at.line(&text))?.ok_or(SILENT)?;
                        if line.0 == "x" {
                            return Err("The agent didn't take the text. Check the terminal.".into());
                        }
                        break line;
                    }
                    std::thread::sleep(LOOK);
                };
                at.t.keys(&["enter".to_owned()])?;
                at.entered(&text, sel)?;
            }
            Step::Session(i) => {
                let label = &d.options[i].label;
                let ready = |d: &Dialog| d.picker.session.is_some() && d.sel.is_some_and(|s| d.options[s].label == *label);
                let now = at.until(SHOWS, ready)?.ok_or(NOT_FOR_SESSION)?;
                at.t.keys(&[now.picker.session.ok_or(NOT_FOR_SESSION)?.to_owned()])?;
            }
            Step::Message(_) => return Err("Answer this in a message.".into()),
        }
    }
    Ok(())
}

/// What a look at the screen gave after the key that sends or chooses: a Stop from then on is for what
/// that started, and says nothing against it.
pub fn unless_stopped<T>(look: Result<T, String>) -> Result<Option<T>, String> {
    match look {
        Err(e) if e == crate::hand::STOPPED => Ok(None),
        look => look.map(Some),
    }
}

fn keep(left: &mut Option<String>, had: Option<String>) {
    *left = had.filter(|t| !t.trim().is_empty()).or(left.take());
}

/// The dialog the steps are for.
struct Place<'a, T> {
    t: &'a mut T,
    d: Dialog,
    id: String,
}

impl<T: Terminal> Place<'_, T> {
    fn read(&mut self) -> Result<Option<Dialog>, String> {
        if self.t.stopped() {
            return Err(crate::hand::STOPPED.into());
        }
        self.t.read()
    }

    /// Whether it is still the one that shows. A list longer than the pane has other rows once its
    /// cursor moves.
    fn still(&self, now: &Dialog) -> bool {
        if now.same(&self.d) {
            return true;
        }
        let scrolls = self.d.more.is_some() || matches!(now.kind, "model" | "effort" | "menu");
        let at = |d: &Dialog| d.page.as_ref().map(|p| p.at);
        now.id() == self.id
            || scrolls
                && (now.form, now.kind, at(now)) == (self.d.form, self.d.kind, at(&self.d))
                && (&now.q, &now.header, &now.detail) == (&self.d.q, &self.d.header, &self.d.detail)
    }

    /// What the line `text` goes into holds, and the row it is; None while it is empty, or doesn't show.
    fn line(&mut self, text: &str) -> Result<Option<(String, Option<usize>)>, String> {
        let held = match self.read()? {
            Some(d) if !self.still(&d) => return Err(GONE.into()),
            Some(d) => d.typing.map(|t| (t, d.sel)),
            None => {
                let behind = format!("{text}x");
                let shows = if self.t.ends(text)? { Some(text) } else { self.t.ends(&behind)?.then_some(&*behind) };
                shows.map(|t| (t.to_owned(), None))
            }
        };
        Ok(held.filter(|(t, _)| !t.is_empty()))
    }

    /// Until the question has gone, or its page. One with several answers stays.
    fn passed(&mut self) -> Result<(), String> {
        let by = Instant::now() + self.t.patience();
        while Instant::now() < by {
            match unless_stopped(self.read())?.flatten() {
                Some(d) if self.still(&d) && !d.multi => std::thread::sleep(LOOK),
                _ => return Ok(()),
            }
        }
        Err(SILENT.into())
    }

    /// Until the text has left the line, with its question or for the next one. A line that keeps it
    /// after the Enter was taken is emptied: a text that is handed back must not go in later.
    fn entered(&mut self, text: &str, sel: Option<usize>) -> Result<(), String> {
        let mut was = None;
        // None: it has gone.
        let left = |at: &mut Self| match at.line(text) {
            Err(e) if e == GONE || e == crate::hand::STOPPED => Ok(None),
            line => line.map(|l| l.filter(|(_, row)| *row == sel || row.is_none()).map(|(t, _)| t)),
        };
        let by = Instant::now() + SHOWS;
        while Instant::now() < by {
            was = left(self)?;
            if was.is_none() {
                return Ok(());
            }
            std::thread::sleep(LOOK);
        }
        let taken = probe(self, |at| at.t, |at| Ok(Some(left(at)?).filter(|now| *now != was)));
        match unless_stopped(taken)? {
            None | Some(Some(None)) => return Ok(()),
            Some(None) => return Err(SILENT.into()),
            Some(Some(Some(_))) => {}
        }
        let mut keys = vec!["ctrl+e".to_owned()];
        keys.extend(times("ctrl+u", 2 * text.lines().count().max(1)));
        self.t.keys(&keys)?;
        self.until(SHOWS, |d| d.typing.as_deref().is_none_or(str::is_empty))?.ok_or(SILENT)?;
        Err("The agent left the text in its line. Check the terminal.".into())
    }

    /// It, as it is now. Between two of its lists pi shows neither for a moment.
    fn here(&mut self) -> Result<Dialog, String> {
        self.until(BETWEEN, |_| true)?.ok_or_else(|| GONE.into())
    }

    /// It, once it is `so`; None when that takes too long.
    fn until(&mut self, within: Duration, so: impl Fn(&Dialog) -> bool) -> Result<Option<Dialog>, String> {
        let by = Instant::now() + within;
        loop {
            match self.read()? {
                Some(d) if !self.still(&d) => return Err(GONE.into()),
                Some(d) if so(&d) => return Ok(Some(d)),
                _ if Instant::now() > by => return Ok(None),
                _ => std::thread::sleep(LOOK),
            }
        }
    }

    /// Goes on to the page the last key opened, once one is `so` for the page before it.
    fn page(&mut self, so: impl Fn(&Dialog, &Dialog) -> bool, late: &str) -> Result<(), String> {
        let by = Instant::now() + SHOWS;
        loop {
            if let Some(d) = self.read()?.filter(|d| so(d, &self.d)) {
                (self.id, self.d) = (d.id(), d);
                return Ok(());
            }
            if Instant::now() > by {
                return Err(format!("{late} Check the terminal."));
            }
            std::thread::sleep(LOOK);
        }
    }
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
