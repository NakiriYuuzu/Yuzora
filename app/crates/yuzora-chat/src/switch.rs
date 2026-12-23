//! Models and efforts, changed in the agent's own picker: opened, read and closed here, from the
//! first key to the last, with a fresh read of the screen between steps. The chat doesn't show
//! that picker (hub.rs, Session::menu), only what comes of it.

use crate::agent::Agent;
use crate::chat::Waiting;
use crate::hand::Hand;
use crate::hub::{Hub, LOOK_WHILE_SENDING, Session};
use crate::screen::{self, Shown, dialog::Dialog};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLockWriteGuard};
use std::time::{Duration, Instant};

pub const BUSY: &str = "The model is being changed. Try again in a moment.";
pub const WORKING: &str = "Wait for the current turn to finish before changing models.";
pub const DRAFT: &str = "Something is typed in the terminal. Send or clear it first.";
const LOST: &str = "The agent's list didn't answer. Check the terminal.";
const STOPPED: &str = "Stopped before the model was changed.";
const LOW: &str = "The terminal is too low to switch safely. Make its pane taller.";
const LOW_LIST: &str = "The terminal is too low to show the list. Make the pane taller.";
const UNLISTED: &str = " isn't in the agent's list any more.";
const NO_LEVELS: &str = "This model has no effort levels.";
/// How long the whole of it may take: a list of a hundred models is read at 32 ms a row.
const PATIENCE: Duration = Duration::from_secs(12);
/// How long a key's effect may take to show, and a list to open or close, on a machine that is
/// busy with other things. Every wait ends as soon as the screen says so.
const ANSWERS: Duration = Duration::from_millis(1500);
const OPENS: Duration = Duration::from_secs(3);
/// A list that stays as it is this long without its keys under it has no room for them.
const KEYLESS: Duration = Duration::from_secs(1);
/// A question that is there this long is no redraw.
const STAYS: Duration = Duration::from_millis(60);
/// A screen that is neither the list nor the input box for this long is no redraw.
const SETTLES: Duration = Duration::from_millis(400);
/// A terminal with fewer rows has no room for any agent's list.
const LEAST_ROWS: u64 = 12;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pair {
    pub model: Option<String>,
    pub effort: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Model {
    label: String,
    desc: String,
    /// The levels it takes, none of them for one without; None where that hasn't been seen.
    efforts: Option<Vec<String>>,
}

impl Model {
    /// Its name with the version in it: Claude Code's short rows say it in what follows ("Opus",
    /// "Opus 5.6 · For complex work"), pi's end in the provider.
    fn called(&self) -> &str {
        let digit = |s: &str| s.contains(|c: char| c.is_ascii_digit());
        let head = self.desc.split(" · ").next().unwrap_or("");
        let label = self.label.split(" [").next().unwrap_or("");
        if !digit(label) && digit(head) && head.len() <= 40 { head } else { label }
    }
}

/// What an agent's picker lists.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    models: Vec<Model>,
    /// Of the model it had when they were read, for one whose own aren't known.
    efforts: Vec<String>,
    /// Read here from the first row to the last, by the agent that runs in the terminal now.
    whole: bool,
    /// The model the agent had then, where no row was found for it: reading it again won't help.
    lacks: Option<String>,
}

/// What an agent had before the switches from here, and since when it is something else.
#[derive(Default)]
pub struct Old(Option<(Vec<String>, Instant)>);

#[derive(Default)]
pub struct Late {
    pub model: Old,
    pub effort: Old,
}

/// How long after a switch the agent's status line may still name the old model or effort: Codex
/// plays its highest levels over it.
const REDRAWS: Duration = Duration::from_secs(20);

impl Old {
    pub fn add(&mut self, said: [Option<String>; 2]) {
        let (old, at) = self.0.get_or_insert_with(|| (Vec::new(), Instant::now()));
        old.extend(said.into_iter().flatten());
        *at = Instant::now();
    }

    /// Whether what the status line says was replaced from here, and not by what the agent `has`.
    pub fn replaced(&mut self, says: &str, has: Option<&str>) -> bool {
        let Some((old, at)) = &self.0 else { return false };
        let was = |v: &str| old.iter().any(|o| squash(o) == squash(v));
        let current = has.is_some_and(|has| squash(has) == squash(says));
        // Back to one it had: the line may name that one first, then the one between.
        if current && was(says) {
            return false;
        }
        let behind = !current && at.elapsed() < REDRAWS && was(says);
        if !behind {
            self.0 = None;
        }
        behind
    }
}

/// A line in which an agent says what model or effort it was set to.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub model: Option<String>,
    pub effort: Option<String>,
    /// For new sessions too.
    saved: bool,
}

impl Told {
    fn of(words: &str) -> Option<Told> {
        let after = |starts: &[&str]| starts.iter().find_map(|s| words.strip_prefix(s));
        let saved = !words.contains(" for ") && !words.contains("this session only");
        if let Some(rest) = after(&["Set effort level to ", "Effort set to "]) {
            let word = rest.split([' ', ':', '`', '.']).next().map(level).filter(|l| rank(l).is_some())?;
            return Some(Told { model: None, effort: Some(word), saved });
        }
        let set = after(&["Set model to ", "Model set to ", "Model changed to "]);
        let rest = set.or_else(|| after(&["Kept model as "]))?;
        let beside = rest.split_once(" with ").and_then(|(_, l)| l.trim_start_matches('`').split([' ', '`']).next());
        let name = [" for ", " with ", " and ", ". "].iter().fold(rest, |s, end| s.split(end).next().unwrap_or(s));
        let name = name.trim_matches(['`', '.', ' ']);
        // "gpt-6-luna low", "Gemini Helium (High)"
        let last = name.rsplit_once(' ').map(|(name, l)| (name, l.trim_matches(['(', ')'])));
        let (name, own) = last.filter(|(_, l)| rank(&level(l)).is_some()).map_or((name, None), |(n, l)| (n, Some(l)));
        let effort = own.or(beside).map(level).filter(|l| rank(l).is_some());
        Some(Told { model: Some(name.to_owned()), effort, saved: saved && set.is_some() })
    }
}

/// Every such line on the screen, and whether nothing but the input box follows the last one.
pub(crate) fn told(agent: Agent, screen: &str) -> (Vec<Told>, bool) {
    let mark = if agent == Agent::Codex { "• " } else { "⎿" };
    let lines: Vec<&str> = screen.lines().map(str::trim).collect();
    let (mut all, mut last) = (Vec::new(), false);
    for (i, first) in lines.iter().enumerate().filter_map(|(i, l)| Some((i, l.strip_prefix(mark)?))) {
        let more = lines[i + 1..].iter().take_while(|l| !l.is_empty() && !l.starts_with(mark) && !l.starts_with('─'));
        let words: Vec<&str> = std::iter::once(first.trim()).chain(more.copied()).collect();
        let next = lines[i + words.len()..].iter().find(|l| !l.is_empty());
        let Some(told) = Told::of(&words.join(" ")) else { continue };
        last = next.is_none_or(|l| l.starts_with(['─', '›', '❯', '>']));
        all.push(told);
    }
    (all, last)
}

/// An agent's name for its model as its list has it: "haiku" and "claude-haiku-5-5" are "Haiku 5.5".
pub(crate) fn spelled(names: &[String], says: &str) -> String {
    let bare = squash(says);
    let bare = bare.strip_prefix("claude").unwrap_or(&bare);
    let is = |same: &dyn Fn(&str) -> bool| {
        let mut fits: Vec<&String> = names.iter().filter(|n| same(&squash(n))).collect();
        fits.dedup_by_key(|n| squash(n));
        <[&String; 1]>::try_from(fits).ok().map(|[n]| n.clone())
    };
    let dated = |n: &str| bare.strip_prefix(n).is_some_and(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()));
    let alias = !bare.is_empty() && bare.chars().all(char::is_alphabetic);
    is(&|n| n == bare || dated(n))
        .or_else(|| is(&|n| alias && n.strip_prefix(bare).is_some_and(|v| v.bytes().all(|b| b.is_ascii_digit()))))
        .unwrap_or_else(|| says.to_owned())
}

/// The last line that came since. The conversation moves up: what is left of the old lines is their end.
pub(crate) fn news<'a>(before: &[Told], now: &'a [Told]) -> Option<&'a Told> {
    let known = (0..=now.len()).rev().find(|&n| before.ends_with(&now[..n])).unwrap_or(0);
    now.last().filter(|_| known < now.len())
}

/// The model a page of Codex's levels is for.
pub(crate) fn levels_of(d: &Dialog) -> Option<String> {
    d.q.strip_prefix("Select Reasoning Level for ").map(str::to_owned)
}

pub(crate) fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Choices {
    /// Keeps the efforts already known of the models it still has.
    fn learn(&mut self, mut new: Vec<Model>) {
        for m in new.iter_mut().filter(|m| m.efforts.is_none()) {
            if let Some(old) = self.models.iter_mut().find(|o| o.label == m.label) {
                m.efforts = old.efforts.take();
            }
        }
        self.models = new;
    }

    pub(crate) fn names(&self) -> Vec<String> {
        self.models.iter().map(|m| m.called().to_owned()).collect()
    }

    fn efforts_of(&self, model: Option<&str>) -> &[String] {
        self.row(model).and_then(|m| m.efforts.as_ref()).unwrap_or(&self.efforts)
    }

    fn row(&self, label: Option<&str>) -> Option<&Model> {
        self.models.iter().find(|m| Some(m.label.as_str()) == label)
    }

    /// The full name of the model of that row.
    pub(crate) fn called(&self, row: Option<&str>) -> Option<String> {
        self.row(row).map(|m| m.called().to_owned())
    }

    /// The row of the model the agent names so: "claude-opus-5-6" is "Opus 5.6", not "Opus 5".
    fn named(&self, name: &str) -> Option<&Model> {
        let name = squash(name);
        let fits = |m: &&Model| {
            let called = squash(m.called());
            !called.is_empty() && name.contains(&called)
        };
        // "Default (recommended)" is one of the others too: that one says more.
        self.models.iter().filter(fits).max_by_key(|m| {
            (squash(m.called()).len(), !m.label.starts_with("Default"), std::cmp::Reverse(m.label.len()))
        })
    }

    /// What the agent has now, as its rows call it.
    fn current(&self, now: &Pair, picked: Option<&str>) -> Pair {
        let named = now.model.as_deref().and_then(|n| self.named(n));
        // Two rows may stand for one model: it is the one that was chosen here, while the agent
        // still has that model.
        let picked = self.row(picked).filter(|r| named.is_some_and(|n| n.called() == r.called()));
        let row = picked.or(named);
        Pair {
            model: row.map(|m| m.label.clone()).or_else(|| now.model.clone()),
            effort: now.effort.as_deref().map(level).filter(|_| row.is_none_or(|m| m.efforts != Some(Vec::new()))),
        }
    }

    fn json(&self, now: &Pair, fresh: bool) -> Value {
        let models: Vec<Value> = self
            .models
            .iter()
            .map(|m| {
                let mut v = json!({"label": m.label});
                if !m.desc.is_empty() {
                    v["desc"] = json!(m.desc);
                }
                if Some(&m.label) == now.model.as_ref() {
                    v["current"] = json!(true);
                }
                if let Some(efforts) = &m.efforts {
                    v["efforts"] = json!(efforts);
                }
                v
            })
            .collect();
        json!({"models": models, "efforts": self.efforts_of(now.model.as_deref()),
               "current": {"model": now.model, "effort": now.effort}, "fresh": fresh})
    }
}

/// A level as the agents' status lines write it: "Extra high (current)" is "xhigh".
pub(crate) fn level(s: &str) -> String {
    let s = s.split(" (").next().unwrap_or(s).trim().to_lowercase();
    if s == "extra high" { "xhigh".into() } else { s }
}

fn rank(level: &str) -> Option<usize> {
    screen::LEVELS.iter().position(|l| *l == level)
}

type Key = (&'static str, Option<String>);

/// Every model of a list, the one the agent has, and the page of it on screen.
type Listed = (Vec<Model>, Option<String>, Box<Dialog>);
/// The effort a switch left, the model's levels where they showed, and what the agent asks first.
type Taken = (Option<String>, Option<Vec<String>>, Option<Value>);

/// The list of the agent in that terminal: two sessions can have different ones.
pub(crate) fn key(agent: Agent, terminal: &str) -> Key {
    (agent.key(), Some(terminal.to_owned()))
}

/// The last one any session of that agent showed on that machine, until its own is read.
fn shared(agent: Agent, terminal: &str) -> Key {
    // With the slash: no terminal is called that.
    (agent.key(), terminal.split_once('/').map(|(machine, _)| format!("{machine}/")))
}

/// The row that shows or hides more of the list, while it hides them.
fn folded(d: &Dialog) -> Option<usize> {
    let last = d.options.len().checked_sub(1)?;
    (d.options[last].role == Some("more") && !d.picker.below).then_some(last)
}

fn rows(d: &Dialog) -> impl Iterator<Item = (usize, Model)> {
    // Codex numbers nine: the others follow the one before.
    let numbered = d.options.iter().enumerate().find_map(|(i, o)| Some(o.num?.saturating_sub(1 + i)));
    let position = d.picker.position.zip(d.sel).map(|((at, _), sel)| (at - 1).saturating_sub(sel));
    let first = position.or(numbered).unwrap_or(0);
    d.options.iter().enumerate().filter(|(_, o)| o.role.is_none()).map(move |(i, o)| {
        let at = o.num.map_or(first + i, |n| n.saturating_sub(1));
        (at, Model { label: o.label.clone(), desc: o.desc.clone(), efforts: None })
    })
}

fn picker(shown: Shown, kind: &str) -> Option<Box<Dialog>> {
    match shown {
        Shown::Asked(d) if d.picker.selector == Some(if kind == "effort" { "effort" } else { "model" }) => Some(d),
        _ => None,
    }
}

/// Where the effort of the list's highlighted row went since `from`.
fn moved(from: Option<&str>) -> impl Fn(Shown, &str) -> Option<Box<Dialog>> {
    move |s, _| picker(s, "model").filter(|d| has(d).as_deref() != from)
}

/// The effort beside the highlighted model.
fn has(d: &Dialog) -> Option<String> {
    d.picker.effort.as_deref().map(level)
}

/// All the levels beside the highlighted model, where they show; none where the list has them for
/// others and not for this one.
fn scale(d: &Dialog, others: bool) -> Option<Vec<String>> {
    match (&d.picker.effort, d.picker.efforts.as_slice()) {
        (None, []) => others.then(Vec::new),
        (_, []) => None,
        (_, levels) => Some(levels.iter().map(|l| level(l)).collect()),
    }
}

/// Whether what the agent shows changes which models it has.
fn unsettles(shown: &Shown) -> bool {
    match shown {
        // pi's /scoped-models, and its /login and /logout.
        Shown::Panel(p) => p["lines"].as_array().is_some_and(|l| l.iter().any(|l| l == "Model Configuration")),
        Shown::Asked(d) => d.q.contains("authentication method") || d.header.contains("authentication method"),
        Shown::Nothing => false,
    }
}

impl Hub {
    /// What the agent shows, for the list of its models.
    /// The full names of its models when it lists all of them.
    pub(crate) fn saw(&self, terminal: &str, agent: Agent, shown: &Shown) -> Option<Vec<String>> {
        if unsettles(shown) {
            self.unsure(terminal, agent);
        } else if let Shown::Asked(d) = shown {
            return self.saw_models(terminal, agent, d);
        }
        None
    }

    /// Its list has to be read again: other models, or nothing says which one the agent has.
    pub(crate) fn unsure(&self, terminal: &str, agent: Agent) {
        if let Some(own) = self.choices.lock().unwrap().get_mut(&key(agent, terminal)) {
            own.whole = false;
        }
    }

    /// Another process of the agent runs there now, perhaps with other models.
    pub(crate) fn forget_choices(&self, terminal: &str, agent: Agent) {
        self.choices.lock().unwrap().remove(&key(agent, terminal));
    }

    /// The person has the agent's model list open, all of it: that is the newest there is.
    pub(crate) fn saw_models(&self, terminal: &str, agent: Agent, d: &Dialog) -> Option<Vec<String>> {
        let whole = !d.picker.above && !d.picker.below && d.typing.is_none() && folded(d).is_none();
        (d.picker.selector == Some("model") && whole).then(|| {
            let new = rows(d).map(|(_, m)| m).collect();
            let mut lists = self.choices.lock().unwrap();
            let own = lists.entry(key(agent, terminal)).or_default();
            own.learn(new);
            own.names()
        })
    }
}

/// The agent's picker, from the first key on. Nothing else types there meanwhile.
struct Drive {
    hand: Hand,
    agent: Agent,
    by: Instant,
    s: Arc<Session>,
    /// How often the session's pickers had been told to stop when this one began.
    stops: u64,
    /// The key that counts is pressed, or it closes what it opened: too late to stop.
    sure: bool,
    /// The command it typed.
    typed: Option<String>,
    /// The lines of what was set that were on the screen before, and whether the agent then said that
    /// what was taken is for new sessions too.
    before: Vec<Told>,
    saved: bool,
    /// What to say when the terminal has no room for the list.
    low: &'static str,
}

impl Drive {
    fn stopped(&self) -> bool {
        self.s.stops.load(Ordering::Relaxed) != self.stops
    }

    fn going(&self) -> Result<(), String> {
        if self.stopped() && !self.sure { Err(STOPPED.into()) } else { Ok(()) }
    }

    fn text(&mut self) -> Result<String, String> {
        self.going()?;
        self.hand.screen()
    }

    fn keys<S: AsRef<str>>(&mut self, keys: &[S]) -> Result<(), String> {
        self.going()?;
        self.hand.keys(keys)
    }

    /// Reads the screen until it says so; None when it doesn't within the time.
    fn until<T>(&mut self, within: Duration, mut f: impl FnMut(Shown, &str) -> Option<T>) -> Result<Option<T>, String> {
        let end = (Instant::now() + within).min(self.by);
        loop {
            let text = self.text()?;
            if let Some(v) = f(screen::read(Some(self.agent), &text, &Waiting::default(), false), &text) {
                return Ok(Some(v));
            }
            if Instant::now() > end {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(6));
        }
    }

    /// The agent's list once it is drawn: read twice the same, with its keys under it. Between two
    /// draws there may be a new title over the old rows, or rows without their keys.
    fn page(
        &mut self,
        within: Duration,
        kind: &str,
        f: impl Fn(&Dialog) -> bool,
    ) -> Result<Option<Box<Dialog>>, String> {
        let session = self.session();
        let mut last: Option<(Box<Dialog>, Instant)> = None;
        let found = self.until(within, |s, text| {
            let d = picker(s, kind).filter(|d| d.sel.is_some() && f(d));
            let same = d.as_ref().zip(last.as_ref()).filter(|(d, (old, _))| *d == old).map(|(_, (_, at))| *at);
            let Some(since) = same else {
                last = d.map(|d| (d, Instant::now()));
                return None;
            };
            let keys =
                text.lines().rev().filter(|l| !l.trim().is_empty()).take(6).any(|l| l.to_lowercase().contains("esc"));
            (keys || since.elapsed() > KEYLESS).then(|| d.filter(|_| keys || !session))
        })?;
        match found {
            Some(None) => Err(self.low.into()),
            Some(d) => Ok(d),
            None => Ok(None),
        }
    }

    /// Whether it has a key of its own for "this session only"; Enter saves a default then.
    fn session(&self) -> bool {
        matches!(self.agent, Agent::Claude | Agent::Codex)
    }

    /// Whether the terminal has no room for the agent's list, or for its rows.
    fn short(&mut self) -> bool {
        let titled = |l: &str| {
            matches!(l.trim(), "Select model" | "Select Model and Effort" | "Switch Model" | "Set Effort")
                || l.trim().starts_with("Select Reasoning Level")
        };
        self.hand.screen().is_ok_and(|text| text.lines().any(titled))
            || self
                .hand
                .call("terminal.get", json!({}))
                .is_ok_and(|t| t["rows"].as_u64().is_some_and(|n| n < LEAST_ROWS))
    }

    fn open(&mut self, kind: &str) -> Result<Box<Dialog>, String> {
        // One key, and nothing left behind in the conversation.
        if self.agent == Agent::Claude && kind == "model" {
            self.keys(&["alt+p"])?;
            if self.until(ANSWERS, |s, _| picker(s, kind))?.is_some() {
                return self.page(OPENS, kind, |_| true)?.ok_or_else(|| LOST.into());
            }
        }
        let command = match (kind, self.agent) {
            ("effort", Agent::Pi) => "thinking",
            ("effort", _) => "effort",
            _ => "model",
        };
        self.command(command)?;
        self.page(OPENS, kind, |_| true)?.ok_or_else(|| LOST.into())
    }

    /// Types a slash command, unless something is typed there already: it would go out with it.
    /// Nothing more to type when the list opens meanwhile: the key for it was only slow.
    fn command(&mut self, name: &str) -> Result<(), String> {
        let agent = self.agent;
        // No agent's own hint starts so, and Codex completes such a draft at the next key.
        if screen::typed(agent, &self.text()?).is_some_and(|t| t.starts_with('/')) {
            return Err(DRAFT.into());
        }
        let whole = format!("/{name}");
        self.typed = Some(whole.clone());
        self.keys(&["/"])?;
        let kind = if name == "model" { "model" } else { "effort" };
        // Claude Code has had a key for it before this one.
        let within = if agent == Agent::Claude && kind == "model" { ANSWERS } else { OPENS };
        let seen = self.until(within, |s, text| match picker(s, kind) {
            Some(_) => Some(Ok(())),
            None => screen::typed(agent, text).filter(|t| t.contains('/')).map(Err),
        })?;
        match seen {
            Some(Ok(())) => return Ok(()),
            Some(Err(typed)) if typed == "/" => {}
            Some(_) => {
                self.typed = None;
                self.keys(&["backspace"])?;
                return Err(DRAFT.into());
            }
            None => {
                self.keys(&["backspace"])?;
                return Err(LOST.into());
            }
        }
        self.keys(&name.chars().map(String::from).collect::<Vec<_>>())?;
        // Enter before the last letter is there takes another command, and leaves that letter behind.
        let there = self.until(OPENS, |s, text| {
            let there = screen::typed(agent, text).is_some_and(|t| t.split_whitespace().next() == Some(whole.as_str()));
            (there || picker(s, kind).is_some()).then_some(there)
        })?;
        match there {
            Some(true) => self.keys(&["enter"]),
            Some(false) => Ok(()),
            None => Err(LOST.into()),
        }
    }

    /// Nothing of the command it typed stays in the agent's box.
    fn clean(&mut self) {
        let (Some(typed), agent) = (self.typed.take(), self.agent) else { return };
        let left = |text: &str| screen::typed(agent, text).is_some_and(|t| !t.is_empty() && typed.contains(t.trim()));
        self.sure = true;
        self.by = Instant::now() + ANSWERS;
        if self.text().is_ok_and(|text| left(&text)) && self.keys(&["ctrl+e", "ctrl+u"]).is_ok() {
            let empty = self.until(ANSWERS, |_, text| screen::typed(agent, text).filter(String::is_empty));
            if !matches!(empty, Ok(Some(_))) {
                self.s.sent.lock().unwrap_or_else(|e| e.into_inner()).push(typed);
            }
        }
    }

    /// The cursor to row i of the list.
    fn row(&mut self, d: Box<Dialog>, i: usize) -> Result<Box<Dialog>, String> {
        let (n, from) = (d.options.len(), d.sel.ok_or(LOST)?);
        if from == i {
            return Ok(d);
        }
        let (on, back) = ((i + n - from) % n, (from + n - i) % n);
        // Every one of them goes round at its ends; of a list out of view, only the rows here are known.
        let whole = !d.picker.above && !d.picker.below;
        let (key, times) = if if whole { on <= back } else { i > from } { ("down", on) } else { ("up", back) };
        self.keys(&vec![key; times])?;
        let (kind, label) = (d.kind, d.options[i].label.clone());
        let there = |s: Shown, _: &str| picker(s, kind).filter(|d| d.sel.is_some_and(|i| d.options[i].label == label));
        self.until(ANSWERS, there)?.ok_or_else(|| LOST.into())
    }

    /// The next rows of a list too long to show at once: those behind the fold, or past the last
    /// one here (and round to the first).
    fn further(&mut self, d: Box<Dialog>) -> Result<Box<Dialog>, String> {
        let old: Vec<String> = d.options.iter().map(|o| o.label.clone()).collect();
        if let Some(i) = folded(&d) {
            self.row(d, i)?;
            self.keys(&["enter"])?;
        } else {
            self.keys(&vec!["down"; d.options.len() - d.sel.ok_or(LOST)?])?;
        }
        // Its cursor goes down row by row: only other rows are the next ones.
        self.page(ANSWERS, "model", |d| !d.options.iter().map(|o| &o.label).eq(&old))?.ok_or_else(|| LOST.into())
    }

    /// pi's other page: the few models set in /scoped-models, or all of them.
    fn scope(&mut self, d: &Dialog) -> Result<Option<Box<Dialog>>, String> {
        self.keys(&["tab"])?;
        self.page(ANSWERS, "model", |now| {
            now.options.len() != d.options.len() || now.options.iter().zip(&d.options).any(|(a, b)| a.label != b.label)
        })
    }

    /// The model's row, wherever in the list it is.
    fn find(&mut self, mut d: Box<Dialog>, label: &str, called: &str) -> Result<(Box<Dialog>, usize), String> {
        let mut seen = std::collections::HashSet::new();
        let mut scoped = d.picker.scope;
        loop {
            // Claude Code has long names for its rows one day and short ones the next.
            let same = |(_, m): &(usize, Model)| {
                self.agent == Agent::Claude && !m.label.starts_with("Default") && m.called() == called
            };
            let exact = d.options.iter().position(|o| o.label == label);
            if let Some(i) = exact.or_else(|| {
                let row = rows(&d).find(same)?.1;
                d.options.iter().position(|o| o.label == row.label)
            }) {
                return Ok((d, i));
            }
            let new = d.options.iter().filter(|o| seen.insert(o.label.clone())).count();
            let more = folded(&d).is_some() || d.picker.above || d.picker.below;
            if new > 0 && more {
                d = self.further(d)?;
                continue;
            }
            let other = if std::mem::take(&mut scoped) { self.scope(&d)? } else { None };
            d = other.ok_or_else(|| format!("{label}{UNLISTED}"))?;
            seen.clear();
        }
    }

    fn models(&mut self, mut d: Box<Dialog>) -> Result<Listed, String> {
        let mut all: BTreeMap<usize, Model> = BTreeMap::new();
        let mut has = None;
        let mut end = false;
        // A list of hundreds is not worth the wait: the rest is a search away in the terminal.
        let enough = Instant::now() + Duration::from_secs(4);
        loop {
            let had = all.len();
            // A page of Codex's with no number on it: a row it shares with the last one says where it is.
            let blind = self.agent == Agent::Codex && d.options.iter().all(|o| o.num.is_none());
            let at = |label: &str| all.iter().find(|(_, m)| m.label == label).map(|(at, _)| *at);
            let from = if blind { d.options.first().and_then(|o| at(&o.label)) } else { Some(0) };
            all.extend(from.into_iter().flat_map(|from| rows(&d).map(move |(i, m)| (from + i, m))));
            has = has.or_else(|| d.options.iter().find(|o| o.checked == Some(true)).map(|o| o.label.clone()));
            end |= from.is_some() && !d.picker.below && folded(&d).is_none();
            let gaps = all.last_key_value().is_some_and(|(last, _)| last + 1 != all.len());
            let more = folded(&d).is_some() || d.picker.above || d.picker.below;
            if !more || (end && !gaps) || (had == all.len() && end) || Instant::now() > enough {
                break;
            }
            d = self.further(d)?;
        }
        Ok((all.into_values().collect(), has, d))
    }

    /// The highlighted model's effort a step of Left or Right further; None at the end of them.
    fn nudge(&mut self, key: &str, d: &Dialog) -> Result<Option<Box<Dialog>>, String> {
        let (from, up) = (has(d), key == "right");
        let from = from.as_deref();
        self.keys(&[key])?;
        if let Some(d) = self.until(Duration::from_millis(40), moved(from))? {
            return Ok(Some(d));
        }
        // The end, or a slow redraw: a step back shows which. From the end it goes back at once,
        // else first on and then back here.
        self.keys(&[if up { "left" } else { "right" }])?;
        let Some(d) = self.until(ANSWERS, moved(from))? else {
            // There and back in one redraw, or there is but one level.
            self.keys(&[key])?;
            return self.until(ANSWERS, moved(from));
        };
        let on = has(&d).as_deref().and_then(rank).zip(from.and_then(rank)).is_some_and(|(to, from)| (to > from) == up);
        let here = |s: Shown, _: &str| picker(s, "model").filter(|d| has(d).as_deref() == from);
        if on {
            self.until(ANSWERS, here)?.ok_or(LOST)?;
        }
        self.keys(&[key])?;
        if on {
            return self.until(ANSWERS, moved(from));
        }
        self.until(ANSWERS, here)?.ok_or(LOST)?;
        Ok(None)
    }

    /// Sets the effort beside the highlighted model, a step at a time: what it takes shows only
    /// there. One the model doesn't take leaves it at the nearest.
    fn beside(&mut self, mut d: Box<Dialog>, want: &str, known: &[String]) -> Result<Box<Dialog>, String> {
        let at = |l: &str| known.iter().position(|k| k == l);
        let over = |l: &str| at(want).zip(at(l)).map_or(rank(want) > rank(l), |(want, l)| want > l);
        let up = |d: &Dialog| has(d).filter(|l| l != want).map(|l| over(&l));
        let Some(first) = up(&d) else { return Ok(d) };
        while up(&d) == Some(first) {
            match self.nudge(if first { "right" } else { "left" }, &d)? {
                Some(next) => d = next,
                None => break,
            }
        }
        Ok(d)
    }

    /// The levels Claude Code's highlighted model takes, lowest first: they show one at a time.
    fn levels(&mut self, mut d: Box<Dialog>) -> Result<Vec<String>, String> {
        let mut all: Vec<String> = Vec::new();
        for key in ["left", "right"] {
            // Ends clamp; one that went round would never end.
            for _ in 0..screen::LEVELS.len() {
                let Some(e) = has(&d) else { break };
                if key == "right" && !all.contains(&e) {
                    all.push(e);
                }
                match self.nudge(key, &d)? {
                    Some(next) => d = next,
                    None => break,
                }
            }
        }
        Ok(all)
    }

    /// Opens what is behind the row under the cursor, or takes it with `key`.
    fn enter(&mut self, d: Box<Dialog>, i: usize) -> Result<Box<Dialog>, String> {
        let id = d.id();
        let (models, session) = (d.kind == "model", self.session());
        let (of, old) = (squash(&d.options[i].label), d.options.iter().map(|o| o.label.clone()).collect::<Vec<_>>());
        match d.options[i].num.filter(|&n| n <= 9 && models) {
            Some(n) => self.keys(&[n.to_string()])?,
            None => {
                self.row(d, i)?;
                self.keys(&["enter"])?;
            }
        }
        let levels = |d: &Dialog| {
            let mut own = d.options.iter().filter(|o| o.role.is_none()).map(|o| &o.label);
            d.id() != id
                && own.clone().any(|l| rank(&level(l)).is_some())
                && (!session || d.picker.session.is_some() || folded(d) == d.sel)
                && !(models
                    && (own.any(|l| old.contains(l)) || levels_of(d).is_some_and(|m| !of.starts_with(&squash(&m)))))
        };
        self.page(ANSWERS, "effort", levels)?.ok_or_else(|| LOST.into())
    }

    /// Codex's levels: a page, with the highest on a page of their own.
    fn pages(&mut self, d: Box<Dialog>) -> Result<Vec<String>, String> {
        let levels = |d: &Dialog| {
            let own = d.options.iter().filter(|o| o.role.is_none()).map(|o| level(&o.label));
            own.filter(|l| rank(l).is_some()).collect::<Vec<_>>()
        };
        let mut all = levels(&d);
        if let Some(i) = folded(&d) {
            all.extend(levels(&*self.enter(d, i)?));
        }
        Ok(all)
    }

    /// Leaves whatever of the picker is open, a page at a time, and nothing else: Esc on an empty
    /// input box does things of its own, so the next one waits for the page to go.
    fn close(&mut self) {
        self.sure = true;
        self.by = Instant::now() + if self.stopped() { ANSWERS } else { OPENS };
        for _ in 0..4 {
            // Read twice the same: between two draws there may be neither the page nor the box.
            let mut last: Option<(Option<String>, Instant)> = None;
            let page = self.until(ANSWERS, |s, _| {
                let unknown = matches!(&s, Shown::Panel(p) if p["raw"] == true);
                let page = match s {
                    Shown::Asked(d) => d.picker.selector.map(|_| d.id()),
                    Shown::Panel(p) => Some(p.to_string()),
                    Shown::Nothing => None,
                };
                let Some((_, since)) = last.as_ref().filter(|(old, _)| *old == page) else {
                    last = Some((page, Instant::now()));
                    return None;
                };
                (!unknown || since.elapsed() > SETTLES).then_some(page)
            });
            let Ok(Some(Some(old))) = page else { return };
            if self.keys(&["esc"]).is_err() {
                return;
            }
            let gone = self.until(ANSWERS, |s, _| match s {
                Shown::Asked(d) => (d.picker.selector.is_none() || d.id() != old).then_some(()),
                Shown::Panel(p) => old.ne(&p.to_string()).then_some(()),
                Shown::Nothing => Some(()),
            });
            if !matches!(gone, Ok(Some(()))) {
                return;
            }
        }
    }

    /// Takes what the picker has under its cursor, for this session wherever it offers that:
    /// None once the input box is back, or the question the agent asks about it.
    fn take(&mut self, d: &Dialog) -> Result<Option<Value>, String> {
        let row = |d: &Dialog| d.sel.map(|i| (d.options[i].label.clone(), d.options[i].role));
        let want = row(d).filter(|(_, role)| *role != Some("more")).ok_or(LOST)?;
        let kind = d.picker.selector.unwrap_or("model");
        // There Enter saves it for every new session, unless the page says otherwise.
        let session = self.session();
        // Once more right before the key that counts: what it takes is what is there now.
        let ready = |now: &Dialog| {
            now.q == d.q
                && row(now).as_ref() == Some(&want)
                && has(now) == has(d)
                && (!session || now.picker.session.is_some())
        };
        let page = self.page(OPENS, kind, ready)?.ok_or(if session { self.low } else { LOST })?;
        self.keys(&[page.picker.session.unwrap_or("enter")])?;
        self.sure = true;
        let (mut free, agent) = (0, self.agent);
        let mut asked: Option<(Box<Dialog>, Instant)> = None;
        let done = self.until(OPENS, |s, text| match s {
            Shown::Nothing => {
                free += 1;
                // A question may take a frame to follow the list.
                (free > 3).then(|| (None, told(agent, text)))
            }
            // Of the list half gone, too, something is left that could be one.
            Shown::Asked(d) if d.picker.selector.is_none() => match &asked {
                Some((old, since)) if *old == d => {
                    (since.elapsed() > STAYS).then(|| (Some(d.json()), Default::default()))
                }
                _ => {
                    asked = Some((d, Instant::now()));
                    None
                }
            },
            _ => None,
        })?;
        let (asks, (told, last)) = done.ok_or(LOST)?;
        self.saved = last && agent != Agent::Agy && news(&self.before, &told).is_some_and(|t| t.saved);
        Ok(asks)
    }

    /// The level by the keys that change it without a list, where there are some. The status line
    /// leads: not when it is behind what the agent `has` (Codex plays it for seconds after Max).
    fn directly(&mut self, levels: &[String], has: Option<&str>, want: &str) -> Result<bool, String> {
        let agent = self.agent;
        let said = |text: &str| screen::footer(Some(agent), text)["effort"].as_str().map(level);
        let Some(mut now) = said(&self.text()?).filter(|l| has.is_none_or(|has| has == l)) else { return Ok(false) };
        let at = |l: &str| levels.iter().position(|x| x == l);
        let key = match (self.agent, at(&now), at(want)) {
            // Its highest is in the list only, and the one before it plays over the status line.
            (Agent::Codex, Some(from), Some(to)) if !matches!(want, "max" | "ultra") => {
                if to > from {
                    "alt+."
                } else {
                    "alt+,"
                }
            }
            (Agent::Pi, _, Some(_)) => "shift+tab",
            _ => return Ok(false),
        };
        // One at a time: there may be levels between that the list doesn't have.
        for _ in 0..levels.len() + 2 {
            if now == want {
                return Ok(true);
            }
            self.keys(&[key])?;
            let was = now;
            let next = self.until(Duration::from_millis(200), |_, text| said(text).filter(|l| *l != was))?;
            let Some(next) = next else { return Ok(false) };
            now = next;
        }
        Ok(false)
    }

    fn effort(&mut self, levels: &[String], has: Option<&str>, want: &str) -> Result<(String, Option<Value>), String> {
        if self.directly(levels, has, want)? {
            return Ok((want.to_owned(), None));
        }
        match self.agent {
            Agent::Claude => {
                let d = self.open("model")?;
                let d = self.beside(d, want, levels)?;
                let got = self::has(&d).ok_or(NO_LEVELS)?;
                Ok((got, self.take(&d)?))
            }
            Agent::Codex => {
                let d = self.open("model")?;
                let i = d.options.iter().position(|o| o.checked == Some(true)).or(d.sel).ok_or(LOST)?;
                let d = self.enter(d, i)?;
                self.level(d, want, true)
            }
            Agent::Pi | Agent::Agy => {
                let d = self.open("effort")?;
                self.level(d, want, true)
            }
        }
    }

    /// Takes a level from a page of them. Without `must`, one it doesn't have leaves the
    /// agent's own choice.
    fn level(&mut self, mut d: Box<Dialog>, want: &str, must: bool) -> Result<(String, Option<Value>), String> {
        let at = |d: &Dialog| d.options.iter().position(|o| o.role.is_none() && level(&o.label) == want);
        let mut i = at(&d);
        if let (None, Some(more)) = (i, folded(&d)) {
            let next = self.enter(d.clone(), more)?;
            i = at(&next);
            if i.is_some() {
                d = next;
            } else {
                self.keys(&["esc"])?;
                let id = d.id();
                d = self.page(ANSWERS, "effort", |d| d.id() == id)?.ok_or(LOST)?;
            }
        }
        let i = match i {
            Some(i) => i,
            None if must => return Err(format!("This model has no {want} effort.")),
            None => d.sel.filter(|&i| d.options[i].role.is_none()).unwrap_or(0),
        };
        let d = if d.picker.track { self.along(d, i)? } else { self.row(d, i)? };
        Ok((level(&d.options[i].label), self.take(&d)?))
    }

    /// The marker of a scale to its label i.
    fn along(&mut self, d: Box<Dialog>, i: usize) -> Result<Box<Dialog>, String> {
        let from = d.sel.ok_or(LOST)?;
        self.keys(&vec![if i > from { "right" } else { "left" }; i.abs_diff(from)])?;
        self.until(ANSWERS, |s, _| picker(s, "effort").filter(|d| d.sel == Some(i)))?.ok_or_else(|| LOST.into())
    }

    /// The model, and with it the effort. `learn`: nothing says yet which levels it has.
    fn model(
        &mut self,
        (label, called): (&str, &str),
        want: Option<&str>,
        now: Option<&str>,
        (known, learn): (&[String], bool),
    ) -> Result<Taken, String> {
        let d = self.open("model")?;
        let others = d.picker.effort.is_some();
        let (d, i) = self.find(d, label, called)?;
        if self.agent == Agent::Codex {
            let d = self.enter(d, i)?;
            // Those behind the fold are read when the levels of this model are asked for, not now.
            let efforts = if folded(&d).is_none() { Some(self.pages(d.clone())?) } else { None };
            let (got, asks) = self.level(d, want.or(now).unwrap_or(""), false)?;
            return Ok((Some(got), efforts, asks));
        }
        let mut d = self.row(d, i)?;
        let (first, mut efforts) = (has(&d), scale(&d, others));
        if learn && self.agent == Agent::Claude && first.is_some() {
            efforts = Some(self.levels(d)?);
            d = self.until(ANSWERS, |s, _| picker(s, "model"))?.ok_or(LOST)?;
        }
        if let Some(want) = want.or(first.as_deref()) {
            d = self.beside(d, want, efforts.as_deref().unwrap_or(known))?;
        }
        let (mut got, asks) = (has(&d), self.take(&d)?);
        if self.agent == Agent::Pi && asks.is_none() {
            got = screen::footer(Some(self.agent), &self.text()?)["effort"].as_str().map(level);
            // A model without levels, or a status line too narrow for them.
            if !self.stopped() && (learn || got.is_none() && !known.is_empty()) {
                let (levels, now) = self.thinking()?;
                (efforts, got) = (Some(levels), now);
                self.close();
            }
        }
        Ok((got, efforts, asks))
    }

    /// pi's page of levels, left open: those of the model it has, none where all it can is "off";
    /// and the one it is on.
    fn thinking(&mut self) -> Result<(Vec<String>, Option<String>), String> {
        let d = self.open("effort")?;
        let levels: Vec<String> = d.options.iter().map(|o| level(&o.label)).collect();
        if matches!(levels.as_slice(), [only] if only == "off") {
            return Ok((Vec::new(), None));
        }
        let now = d.options.iter().position(|o| o.checked == Some(true)).map(|i| levels[i].clone());
        Ok((levels, now))
    }

    /// The first look: every model, and the levels as far as the list shows them; and what of
    /// them the agent has.
    fn look(&mut self) -> Result<(Choices, Pair), String> {
        let mut d = self.open("model")?;
        if self.agent == Agent::Agy {
            return self.walk(d);
        }
        let mut effort = has(&d);
        let mut efforts = Vec::new();
        if self.agent == Agent::Claude {
            // Before the rest of the list: opening that leaves the model it has.
            efforts = self.levels(d)?;
            d = self.until(ANSWERS, |s, _| picker(s, "model"))?.ok_or(LOST)?;
        }
        let (mut models, mut model, mut d) = self.models(d)?;
        // The few models pi was set to show, and the one it has isn't one of them.
        if model.is_none()
            && d.picker.scope
            && let Some(all) = self.scope(&d)?
        {
            (models, model, d) = self.models(all)?;
        }
        let mut own = |label: Option<&str>, efforts: Vec<String>| {
            if let Some(m) = models.iter_mut().find(|m| Some(m.label.as_str()) == label) {
                m.efforts = Some(efforts);
            }
        };
        match self.agent {
            Agent::Claude => own(model.as_deref(), efforts.clone()),
            Agent::Codex => {
                if let Some(label) = &model {
                    let (d, i) = self.find(d, label, label)?;
                    let d = self.enter(d, i)?;
                    efforts = self.pages(d)?;
                    own(Some(label), efforts.clone());
                }
            }
            Agent::Pi => {
                self.close();
                self.by = Instant::now() + PATIENCE;
                (efforts, effort) = self.thinking()?;
                own(model.as_deref(), efforts.clone());
            }
            Agent::Agy => {}
        }
        Ok((Choices { models, efforts, whole: true, lacks: None }, Pair { model, effort }))
    }

    /// agy shows the levels of the model under the cursor only: it goes to each of them, from the one it
    /// has. A low terminal shows one row of many.
    fn walk(&mut self, mut d: Box<Dialog>) -> Result<(Choices, Pair), String> {
        let total = d.picker.position.map_or(d.options.len(), |(_, total)| total);
        let enough = Instant::now() + Duration::from_secs(6);
        let (mut all, mut has, mut efforts) = (BTreeMap::new(), Pair::default(), Vec::new());
        let mut whole = false;
        for n in 1..=total {
            let i = d.sel.ok_or(LOST)?;
            let levels = scale(&d, true).unwrap_or_default();
            if d.options[i].checked == Some(true) {
                has = Pair { model: Some(d.options[i].label.clone()), effort: self::has(&d) };
                efforts.clone_from(&levels);
            }
            for (at, m) in rows(&d) {
                all.entry(at).or_insert(m);
            }
            let label = d.options[i].label.clone();
            if let Some(m) = all.values_mut().find(|m| m.label == label) {
                m.efforts = Some(levels);
            }
            whole = n == total;
            if whole || Instant::now() > enough {
                break;
            }
            self.keys(&["down"])?;
            let next = |d: &Dialog| d.sel.is_some_and(|i| d.options[i].label != label);
            d = self.page(ANSWERS, "model", next)?.ok_or(LOST)?;
        }
        let mut models: Vec<Model> = all.into_values().collect();
        // No scale beside any of them: it has no room.
        if models.iter().all(|m| m.efforts.as_ref().is_none_or(Vec::is_empty)) {
            models.iter_mut().for_each(|m| m.efforts = None);
        }
        Ok((Choices { models, efforts, whole, lacks: None }, has))
    }
}

/// Runs `f` on the agent's picker, alone, once it is `idle` where that matters; closes it when
/// that fails.
fn drive<T>(
    hub: &Hub,
    t: &str,
    (idle, low): (bool, &'static str),
    f: impl FnOnce(&mut Drive, Agent) -> Result<T, String>,
) -> Result<T, String> {
    let s: Arc<Session> = hub.existing(t).ok_or(crate::GONE)?;
    let stops = s.stops.load(Ordering::Relaxed);
    let _alone = alone(&s, stops)?;
    let hand = Hand::on(hub, t)?;
    let (Some(agent), waiting) = hub.asked(t) else { return Err(crate::GONE.into()) };
    let by = Instant::now() + PATIENCE;
    let (s, before) = (s.clone(), Vec::new());
    let mut drive = Drive { hand, agent, by, s, stops, sure: false, typed: None, before, saved: false, low };
    let text = drive.text()?;
    drive.before = told(agent, &text).0;
    match screen::read(Some(agent), &text, &waiting, false) {
        Shown::Panel(_) => return Err(crate::PANEL_OPEN.into()),
        Shown::Asked(d) if !d.in_conversation() => {
            return Err("Answer the agent's question before changing models.".into());
        }
        _ if idle && screen::working(&text) => return Err(WORKING.into()),
        _ => {}
    }
    let mut r = f(&mut drive, agent);
    if let Err(e) = &mut r {
        if e == LOST && drive.short() {
            low.clone_into(e);
        }
        drive.close();
    }
    drive.clean();
    r
}

/// Not in a queue: while one waits its turn to write, the reads that keys take would fail too.
fn alone(s: &Session, stops: u64) -> Result<RwLockWriteGuard<'_, ()>, String> {
    let start = Instant::now();
    loop {
        if let Some(g) = crate::held(s.menu.try_write()) {
            return Ok(g);
        }
        if s.stops.load(Ordering::Relaxed) != stops {
            return Err(STOPPED.into());
        }
        // Another look or switch holds it until it is done; a message only while it goes in.
        let (most, why) = match crate::held(s.menu.try_read()) {
            None => (PATIENCE + OPENS, BUSY),
            Some(_) => (OPENS, "The last message is still going in. Try again in a moment."),
        };
        if start.elapsed() > most {
            return Err(why.into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Opens the agent's own list for the person, as its command would: /model.
pub fn command(hub: &Hub, t: &str, text: &str) -> Result<(), String> {
    let r = drive(hub, t, (false, LOW_LIST), |drive, agent| {
        // Shown as it opens, from the first read after this.
        if agent == Agent::Claude && text == "/model" {
            return drive.open("model").map(drop);
        }
        drive.command(&text[1..])?;
        // Left open: until its list is there, the command is still in the box.
        drive.typed = None;
        Ok(())
    });
    hub.look(t, LOOK_WHILE_SENDING);
    r
}

/// The list there is, and whether it is the own one of this session, read whole. Another's is
/// answered once: it shows at once, and the next time the own one is read.
fn known(hub: &Hub, t: &str, agent: Agent) -> Option<(Choices, bool)> {
    let (now, _) = hub.now(t);
    let mut lists = hub.choices.lock().unwrap();
    if let Some(own) = lists.get(&key(agent, t)) {
        // One without the model the agent has is an old one.
        let has = now.model.is_none_or(|m| own.named(&m).is_some() || own.lacks.as_deref() == Some(&m));
        return (own.whole && has).then(|| (own.clone(), true));
    }
    let other = Choices { whole: false, ..lists.get(&shared(agent, t))?.clone() };
    lists.insert(key(agent, t), other.clone());
    Some((other, false))
}

/// {models, efforts, current, fresh}: as the agent's picker last listed them, or, the first
/// time, as it lists them now. Not `fresh`: another session's, until it is asked for again.
pub fn choices(hub: &Hub, t: &str) -> Result<Value, String> {
    let known = |agent: Option<Agent>| agent.and_then(|a| known(hub, t, a));
    let (list, fresh) = match known(hub.asked(t).0) {
        Some(list) => list,
        None => {
            let look = || {
                drive(hub, t, (true, LOW_LIST), |drive, agent| {
                    // Another look may have read it while this one waited.
                    if let Some((list, true)) = known(Some(agent)) {
                        return Ok((list, None));
                    }
                    let (list, has) = drive.look()?;
                    drive.close();
                    Ok((list, Some((agent, has))))
                })
            };
            // An agent that has just started can miss the first keys.
            let read = look().or_else(|e| if e == LOST { look() } else { Err(e) });
            let Ok((mut list, looked)) = read else {
                hub.switched(t, None);
                return read.map(|_| Value::Null);
            };
            if let Some((agent, mut has)) = looked {
                // Codex's list has the models only.
                has.effort = has.effort.or_else(|| hub.now(t).0.effort.filter(|_| agent == Agent::Codex));
                let called = list.called(has.model.as_deref());
                hub.switched(t, Some((has, called)));
                list.lacks = hub.now(t).0.model.filter(|m| list.named(m).is_none());
                let mut lists = hub.choices.lock().unwrap();
                lists.insert(key(agent, t), list.clone());
                lists.insert(shared(agent, t), list.clone());
                drop(lists);
                hub.lists(t, list.names());
            }
            (list, true)
        }
    };
    let (now, picked) = hub.now(t);
    Ok(list.json(&list.current(&now, row(&picked)), fresh))
}

/// The row that was chosen here last.
fn row(picked: &Option<(Pair, Option<String>)>) -> Option<&str> {
    picked.as_ref()?.0.model.as_deref()
}

/// {ok, model, effort} once the agent has them, or {confirm} with what it asks first.
pub fn switch(hub: &Hub, t: &str, req: &Value) -> Result<Value, String> {
    let (model, effort) = (req["model"].as_str(), req["effort"].as_str().map(level));
    let mut to = Pair { model: model.map(str::to_owned), effort: None };
    let done = drive(hub, t, (true, LOW), |drive, agent| {
        let list = known(hub, t, agent).map(|(list, _)| list);
        let list = list.or_else(|| hub.choices.lock().unwrap().get(&key(agent, t)).cloned()).unwrap_or_default();
        let (now, picked) = hub.now(t);
        let had = list.current(&now, row(&picked));
        let of = model.or(had.model.as_deref());
        let levels = list.efforts_of(of);
        let none = list.row(of).is_some_and(|m| m.efforts == Some(Vec::new()));
        if none && model.is_none() {
            return Err(NO_LEVELS.into());
        }
        let learn = list.whole && levels.is_empty() && !none;
        let mut has = had.effort;
        let mut asks = None;
        if let Some(label) = model {
            let called = list.called(model).unwrap_or_else(|| label.to_owned());
            let (got, efforts, question) =
                drive.model((label, &called), effort.as_deref(), has.as_deref(), (levels, learn))?;
            has.clone_from(&got);
            (to.effort, asks) = (got, question);
            if let (Some(efforts), Some(own)) = (efforts, hub.choices.lock().unwrap().get_mut(&key(agent, t)))
                && let Some(m) = own.models.iter_mut().find(|m| m.label == label)
            {
                m.efforts = Some(efforts);
            }
        }
        if let Some(want) = effort.as_deref()
            && asks.is_none()
            && (model.is_none() || agent == Agent::Pi && has.as_deref().is_some_and(|has| has != want))
        {
            let (got, question) = drive.effort(levels, has.as_deref(), want)?;
            (to.effort, asks) = (Some(got), question);
        }
        let of = model.map(str::to_owned).or(had.model);
        Ok((asks, list.called(model), of.map(|of| (agent, of)), drive.saved))
    });
    match done {
        Ok((None, called, of, saved)) => {
            let rev = hub.switched(t, Some((to.clone(), called)));
            let known = of.and_then(|(agent, of)| {
                hub.choices.lock().unwrap().get(&key(agent, t))?.row(Some(&of))?.efforts.clone()
            });
            let model = to.model.or(hub.now(t).0.model);
            let mut done = json!({"ok": true, "model": model, "effort": to.effort, "rev": rev});
            if let Some(efforts) = known {
                done["efforts"] = json!(efforts);
            }
            if saved {
                done["saved"] = json!(true);
            }
            Ok(done)
        }
        // Not chosen yet: the question shows as any other, and the person answers it.
        Ok((Some(question), ..)) => {
            hub.switched(t, None);
            Ok(json!({"confirm": question}))
        }
        Err(e) => {
            if let (true, Some(agent)) = (e.ends_with(UNLISTED), hub.asked(t).0) {
                // Read again the next time it is asked for.
                let mut lists = hub.choices.lock().unwrap();
                lists.remove(&key(agent, t));
                lists.remove(&shared(agent, t));
            }
            hub.switched(t, None);
            Err(e)
        }
    }
}

#[cfg(test)]
#[path = "switch_tests.rs"]
mod tests;
