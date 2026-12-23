//! Sessions: which agent a terminal runs, where its transcript is, who is watching.
//!
//! While no chat view is on screen nothing here wakes up on its own: the transcript is
//! followed by the OS file watcher, statuses by the core's event stream. The screen is read
//! while a view shows it: often while the agent works, else every TICK_IDLE (herdr-core tells
//! nobody that a menu opened there, nor macOS that a file held open was written). An agent
//! on another machine (or, on Windows, in WSL) is read through herdr-core (host.rs):
//! there is no watcher there, so its transcript is read every POLL_IDLE while a view
//! shows it, every POLL_BUSY while it works.

use crate::agent::{Agent, Binding, Proc};
use crate::chat::{Kind, Log, Waiting};
use crate::host::{Core, LOCAL, Look, same_dir, same_path, under};
use crate::screen::dialog::{Dialog, Seen};
use crate::{files, hand, hc, screen, switch};
use notify::{RecursiveMode, Watcher};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{
    Arc, Condvar, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError, TryLockResult, Weak,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TICK: Duration = Duration::from_millis(125);
const TICK_WAITING: Duration = Duration::from_millis(600);
/// The screen of a terminal on another machine is read over the network: less often.
const TICK_ELSEWHERE: Duration = Duration::from_millis(400);
/// Nothing works and nothing was pressed from here: a menu opened in the terminal shows this soon.
const TICK_IDLE: Duration = Duration::from_secs(1);
/// Right after keys, from one read to the next: about 8, 15, 30 ms after them, then as the last.
const QUICK: [Duration; 3] = [Duration::from_millis(8), Duration::from_millis(7), Duration::from_millis(15)];
const QUICK_ELSEWHERE: Duration = Duration::from_millis(100);
/// How long it is read that often while the keys change nothing, and once they did: the rest of
/// the frame, or the next of several keys (32 ms apart), may follow.
const HURRY: Duration = Duration::from_millis(600);
const HURRY_ON: Duration = Duration::from_millis(100);
const POLL_BUSY: Duration = Duration::from_millis(700);
const POLL_IDLE: Duration = Duration::from_secs(2);
/// Without a status from the program, a turn counts as working while its
/// transcript grows or a spinner shows, and for this long after.
const SIGNAL: Duration = Duration::from_secs(6);
/// A panel shows once it has been there this long: a dialog that opens, and a program that starts,
/// look like one until they are drawn.
const GLIMPSE: Duration = Duration::from_millis(200);
/// Until herdr-core is asked again what a terminal runs, when it didn't say.
const ASK_AGAIN_MS: u64 = 1000;
/// How long herdr-core says an agent waits before its screen shows as it is, when nothing on it
/// reads as a question.
const UNREAD: Duration = Duration::from_secs(3);
/// How long the screen is read, at TICK, after keys go to the agent from the chat view: what
/// they change (a panel's selection, a menu that closes) shows at once.
pub const LOOK_AFTER_KEYS: Duration = Duration::from_millis(2500);
/// While a message from the chat view goes in (terminal.send can wait seconds): a slash
/// command's panel shows as it opens, not once the send has answered.
pub const LOOK_WHILE_SENDING: Duration = Duration::from_secs(15);
/// How long after a turn began its message is surely in pi's file.
const WRITTEN_BY: Duration = Duration::from_secs(1);
const FIRST_PAGE: usize = 60;
const MAX_READ: u64 = 16 << 20;
const STALE_INDEX: Duration = Duration::from_secs(30);

/// What a panic left behind is still the state: without this, one would end every chat.
fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Client {
    /// To the thread that writes to it: one that stops reading holds up nobody else.
    out: Sender<Arc<str>>,
    pub visible: AtomicBool,
    pub terminal: Mutex<Option<String>>,
}

impl Client {
    pub fn new(mut out: TcpStream) -> Arc<Client> {
        let _ = out.set_write_timeout(Some(Duration::from_secs(3)));
        let (to, lines) = channel::<Arc<str>>();
        std::thread::spawn(move || {
            for line in lines {
                if out.write_all(line.as_bytes()).is_err() {
                    // Its reader ends too, and the view connects again.
                    let _ = out.shutdown(Shutdown::Both);
                    return;
                }
            }
        });
        Arc::new(Client { out: to, visible: AtomicBool::new(true), terminal: Mutex::new(None) })
    }

    pub fn send(&self, v: &Value) -> bool {
        self.out.send(line(v)).is_ok()
    }
}

fn line(v: &Value) -> Arc<str> {
    let mut line = v.to_string();
    line.push('\n');
    line.into()
}

fn broadcast(subs: &mut Vec<Arc<Client>>, v: &Value) {
    if subs.is_empty() {
        return;
    }
    let line = line(v);
    subs.retain(|c| c.out.send(line.clone()).is_ok());
}

/// Written by what drives the agent's own picker (switch.rs) or writes in a line of its dialog: no
/// other keys or messages go in between, and no screen read meanwhile is shown.
#[derive(Default)]
pub struct Menu {
    lock: RwLock<()>,
    taken: AtomicU64,
}

impl Menu {
    pub fn try_read(&self) -> TryLockResult<RwLockReadGuard<'_, ()>> {
        self.lock.try_read()
    }

    #[cfg(test)]
    pub fn write(&self) -> std::sync::LockResult<RwLockWriteGuard<'_, ()>> {
        self.taken.fetch_add(1, Ordering::Relaxed);
        self.lock.write()
    }

    pub fn try_write(&self) -> TryLockResult<RwLockWriteGuard<'_, ()>> {
        let g = self.lock.try_write();
        if !matches!(g, Err(TryLockError::WouldBlock)) {
            self.taken.fetch_add(1, Ordering::Relaxed);
        }
        g
    }

    /// How often it was written, while nobody writes.
    fn free(&self) -> Option<u64> {
        let blocked = matches!(self.lock.try_read(), Err(TryLockError::WouldBlock));
        (!blocked).then(|| self.taken.load(Ordering::Relaxed))
    }
}

/// Where a transcript stood, for what it gains after that.
#[derive(Clone, Debug, Default)]
pub struct Mark {
    path: Option<PathBuf>,
    entries: usize,
}

/// What of a terminal outlives the views on it: who types there, and what went in.
#[derive(Default)]
pub struct Hands {
    pub menu: Menu,
    /// How often a list read or a switch was told to stop.
    pub stops: AtomicU64,
    /// The last texts that went to the agent from here: it may put them back in its box.
    pub sent: Mutex<Vec<String>>,
    /// What is on its way in, in the order it was sent.
    pub queue: Arc<hand::Queue>,
}

/// The binds a session is owed: now, and once more at a time.
#[derive(Default)]
struct Rebinds {
    now: bool,
    at: Option<Instant>,
    /// A thread is on it.
    running: bool,
}

pub struct Session {
    pub terminal: String,
    /// The machine it is read through, when that isn't this computer's own files.
    core: Option<Arc<Core>>,
    st: Mutex<State>,
    /// One bind at a time: two at once would each watch a folder and keep one.
    binding: Mutex<()>,
    /// One read of the transcript at a time; the state isn't held while it reads.
    pumping: Mutex<()>,
    /// Wakes the screen reader (tick), which waits on it with the state.
    wake: Condvar,
    rebinds: Mutex<Rebinds>,
    rebind: Condvar,
    hands: Arc<Hands>,
}

impl std::ops::Deref for Session {
    type Target = Hands;
    fn deref(&self) -> &Hands {
        &self.hands
    }
}

impl Session {
    /// Waits until a bind is due; false when none is owed, and the thread that asks may end.
    fn rebind_due(&self) -> bool {
        let mut owed = lock(&self.rebinds);
        loop {
            if std::mem::take(&mut owed.now) {
                return true;
            }
            let Some(at) = owed.at else {
                owed.running = false;
                return false;
            };
            let left = at.saturating_duration_since(Instant::now());
            if left.is_zero() {
                owed.at = None;
                return true;
            }
            owed = self.rebind.wait_timeout(owed, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    fn look(&self) -> &dyn Look {
        match &self.core {
            Some(c) => &**c,
            None => &LOCAL,
        }
    }
}

/// A path as watched: its real path, without Windows' `\\?\` (which canonicalize adds and
/// the events may not carry).
fn real(p: &Path) -> Option<PathBuf> {
    let r = std::fs::canonicalize(p).ok()?;
    Some(PathBuf::from(crate::host::plain(&r.to_string_lossy())))
}

/// What changed paths touch: (the transcript's folder, a file that names the conversation).
/// Paths compare as the OS does (Windows: any case, either slash, with or without `\\?\`).
fn hits<'a>(watching: Option<&Path>, side: impl IntoIterator<Item = &'a Path>, paths: &[PathBuf]) -> (bool, bool) {
    let binding = side.into_iter().any(|f| paths.iter().any(|p| same_path(p, f)));
    let transcript = watching.is_some_and(|d| paths.iter().any(|p| under(p, d) || under(d, p)));
    (transcript, binding)
}

/// A file beside the transcript, watched under key (the file itself, or its folder
/// where the OS loses a file that is replaced, or the file isn't made yet).
struct SideWatch {
    path: PathBuf,
    key: PathBuf,
    file: PathBuf,
}

#[derive(Default)]
struct State {
    agent: Option<Agent>,
    foreground: Option<(i64, bool)>,
    // Closing a sibling does not make its recent transcript ours.
    shared: bool,
    /// Beside another of its kind, when path was last known to be this one's: the turns the terminal had
    /// ended, and when path was last written before that.
    vouched: Option<Vouch>,
    /// The agent the view says the terminal runs (its program key), for where the
    /// foreground can't be told (Windows).
    hint: Option<Agent>,
    cwd: String,
    /// The home folder on the agent's machine.
    home: Option<PathBuf>,
    path: Option<PathBuf>,
    /// The conversation /new or /clear left, and when it was last written: the agent has another
    /// now, which has no transcript before its first message.
    left: Option<(PathBuf, Option<SystemTime>)>,
    watching: Option<PathBuf>,
    side: Vec<SideWatch>,
    offset: u64,
    partial: Vec<u8>,
    log: Log,
    /// Counts the binds: a screen read before one is another agent's.
    bound: u64,
    context_limit: Option<u64>,
    status: Value,
    status_version: u64,
    subs: Vec<Arc<Client>>,
    ticking: bool,
    /// The screen shows the line the agent animates while it works.
    spinning: bool,
    prompt: Value,
    /// The dialog of `prompt` as last read, and the id it was sent with.
    asked: Option<(String, Box<Dialog>)>,
    seen: Seen,
    /// A panel the agent opened (/usage, …) and how full its footer says the context is.
    panel: Value,
    /// Something couldn't go in: the terminal shows as it is until its input box is free.
    forced: Option<Forced>,
    /// Since when a panel is there that isn't shown yet.
    glimpsed: Option<Instant>,
    /// Since when herdr-core says the agent waits.
    waits_since: Option<Instant>,
    /// When herdr-core said it works no longer.
    stopped: Option<Instant>,
    screen: Value,
    /// Read the screen once even if nothing works: a chat view just opened.
    glance: bool,
    signal: Option<Instant>,
    /// A message was just sent from the chat view: a turn should start.
    expect: Option<Instant>,
    /// Read the screen often until then: keys or a message just went in from the chat view.
    look: Option<Instant>,
    /// Read it at QUICK until then, and how many of those reads there were.
    hurry: Option<Instant>,
    quick: usize,
    /// When the last read of the screen began, or keys went in: the next one is due from there.
    since: Option<Instant>,
    /// The agent's own list of models or levels, while it is open and until it says what was chosen.
    picking: Option<Picking>,
    /// The lines on its screen that say what model or effort was set; None: what is there is known.
    told: Option<Vec<switch::Told>>,
    /// Nothing said what was chosen in the agent's own list: not what its first screen says either.
    unsaid: bool,
    /// What was chosen last in the agent's picker from here, and the model it said it had then.
    picked: Option<(switch::Pair, Option<String>)>,
    /// What the agent had before the last switches from here, and when the last was.
    late: switch::Late,
    /// The full name of the model of `picked`.
    picked_as: Option<String>,
    /// The full names of the models in the agent's list.
    names: Vec<String>,
    /// Goes up with each reading that names another model or effort, and what that was.
    rev: u64,
    last: switch::Pair,
    /// The views know that nothing works any more.
    settled: bool,
    /// The agent left the terminal; its conversation stays.
    ended: bool,
    /// Its last view left: it is on its way out of the map, and keeps no watch.
    closed: bool,
    /// Another machine's transcript is being read on a timer.
    polling: bool,
    /// Another machine's side files, and when each was last written.
    side_seen: Vec<(PathBuf, Option<SystemTime>)>,
}

/// What to show of a terminal something couldn't go in to.
enum Forced {
    /// Its next reading says which of the two.
    Asked,
    /// No input box.
    View,
    /// A box with this in it.
    Draft(String),
}

/// The agent's own list of models or levels.
struct Picking {
    kind: &'static str,
    /// Its page as last read, and the one that got an Esc from here.
    id: String,
    left: Option<String>,
    /// The model whose levels it showed.
    of: Option<String>,
    /// What the agent had when it opened.
    had: switch::Pair,
    closed: Option<Instant>,
}

/// How long an agent may take to say what was chosen in its own list.
const SAYS: Duration = Duration::from_secs(2);
/// A screen no reader knows shows once it has been there this long.
const RAW: Duration = Duration::from_secs(1);

/// The model and effort a status line names.
fn named(line: &Value) -> switch::Pair {
    let says = |key: &str| line[key].as_str().map(str::to_owned);
    switch::Pair { model: says("model"), effort: says("effort") }
}

/// Whether the name an agent gives its model ("claude-opus-5-6") is that of a row ("Opus 5.6").
fn names(said: &str, row: &str) -> bool {
    let row = switch::squash(row);
    !row.is_empty() && switch::squash(said).contains(&row)
}

type Vouch = (Option<u64>, Option<SystemTime>);

impl State {
    fn usage(&self) -> Value {
        let mut usage = self.log.usage.json();
        if let Some(limit) = self.context_limit {
            usage["limit"] = json!(limit);
        }
        usage
    }

    // A delayed terminal.get can be the first to see a completed turn.
    // Notify the pane here too, even if its transcript hasn't changed.
    fn apply_status(&mut self, status: Value) -> bool {
        self.status_version += 1;
        if status == self.status {
            return false;
        }
        let was = self.activity();
        if status["state"] != self.status["state"] {
            self.waits_since = (status["state"] == "blocked").then(Instant::now);
            self.stopped = (self.status["state"] == "working").then(Instant::now);
        }
        self.status = status;
        let now = self.activity();
        if now != was {
            broadcast(&mut self.subs, &json!({"ev": "state", "working": now.0, "blocked": now.1}));
        }
        now.0 && !was.0
    }

    /// (working, blocked): the program's own word when it gives one.
    fn activity(&self) -> (bool, bool) {
        if self.ended {
            return (false, false);
        }
        match self.status["state"].as_str() {
            Some("working") => (true, false),
            Some("blocked") => (false, true),
            Some(_) => (false, false),
            None => {
                let recent = self.signal.is_some_and(|t| t.elapsed() < SIGNAL);
                let expecting = self.expect.is_some_and(|t| t.elapsed() < SIGNAL);
                // One in the conversation leaves the agent at work.
                let waits = !self.prompt.is_null() && self.prompt["via"].is_null();
                ((self.log.turn_open && recent || expecting) && !waits, waits)
            }
        }
    }

    /// Whether to read the screen at all: an agent is there.
    fn reading(&self) -> bool {
        !self.ended && (self.agent.is_some() || self.busy())
    }

    /// Whether to read it often: something works or waits, a menu or a panel is open (an agent
    /// that reports its state may not call a menu blocked: /model), a message or keys were just
    /// sent (they may open or change one), or a view just opened.
    fn busy(&self) -> bool {
        let (w, b) = self.activity();
        w || b
            || self.glance
            || self.glimpsed.is_some()
            || self.forced.is_some()
            || self.picking.is_some()
            || !self.panel.is_null()
            || !self.prompt.is_null()
            || self.expect.is_some_and(|t| t.elapsed() < SIGNAL)
            || self.looking_closely()
            || self.behind()
    }

    /// The turn is over and the transcript doesn't say so yet: its last reply is still to come.
    fn behind(&self) -> bool {
        self.log.turn_open && self.stopped.is_some_and(|t| t.elapsed() < SIGNAL)
    }

    fn looking_closely(&self) -> bool {
        self.look.is_some_and(|t| Instant::now() < t)
    }

    fn hurrying(&self) -> bool {
        self.hurry.is_some_and(|t| Instant::now() < t)
    }

    /// From one read of the screen to the next.
    fn pace(&self, elsewhere: bool) -> Duration {
        let close = self.activity().0 || self.looking_closely() || self.behind() || self.glimpsed.is_some();
        match (self.hurrying(), close) {
            (true, _) if elsewhere => QUICK_ELSEWHERE,
            (true, _) => QUICK[self.quick.min(QUICK.len() - 1)],
            (_, true) if elsewhere => TICK_ELSEWHERE,
            (_, true) => TICK,
            _ if self.busy() => TICK_WAITING,
            _ if elsewhere => POLL_IDLE,
            _ => TICK_IDLE,
        }
    }

    /// The model and effort the agent has now, as its screen or its transcript names them.
    fn now(&self) -> switch::Pair {
        let said = |key: &str, log: &Option<String>| self.screen[key].as_str().map(str::to_owned).or(log.clone());
        switch::Pair { model: said("model", &self.log.model), effort: said("effort", &self.log.effort) }
    }

    /// The status line as just read, without what a switch from here has replaced: one that is
    /// animated names the old model or level for seconds.
    fn footer(&mut self, mut line: Value) -> Value {
        let now = self.now();
        for (key, late, has) in
            [("model", &mut self.late.model, now.model), ("effort", &mut self.late.effort, now.effort)]
        {
            let Some(says) = line[key].as_str().map(|says| switch::spelled(&self.names, says)) else { continue };
            if late.replaced(&says, has.as_deref()) {
                line.as_object_mut().map(|l| l.remove(key));
            } else {
                line[key] = json!(says);
            }
        }
        line
    }

    /// What the agent has since a switch from here: its transcript and its status line say it
    /// later, or, where that has no room for it, not at all.
    fn switched(&mut self, to: switch::Pair, called: Option<String>) {
        let (now, line) = (self.now(), named(&self.screen));
        // pi's status line is never behind.
        let plays = self.agent != Some(Agent::Pi);
        (self.picking, self.told, self.unsaid) = (None, None, false);
        let mut gone = vec!["effort"];
        if plays {
            self.late.effort.add([now.effort, line.effort]);
        }
        if to.model.is_some() {
            gone.extend(["model", "win", "remaining", "statusLeft"]);
            if plays {
                self.late.model.add([now.model, line.model]);
            }
        }
        if let Some(screen) = self.screen.as_object_mut() {
            gone.iter().for_each(|key| drop(screen.remove(*key)));
        }
        self.log.effort.clone_from(&to.effort);
        if to.model.is_some() {
            self.log.model = called.or(to.model.clone());
            self.picked_as.clone_from(&self.log.model);
            self.picked = Some((to, self.log.model.clone()));
        } else if let Some((picked, _)) = &mut self.picked {
            picked.effort = to.effort;
        }
    }

    /// Follows the agent's own list while the person has it open. Once it is closed, what the agent
    /// has is not known until the agent says it. Whether its list has to be read again for that.
    fn follow(&mut self, shown: &screen::Shown, says: Option<switch::Told>) -> bool {
        if let screen::Shown::Asked(d) = shown
            && let Some(kind) = d.picker.selector
        {
            let was = self.picking.take().filter(|p| p.closed.is_none());
            let of = switch::levels_of(d).or(was.as_ref().and_then(|p| p.of.clone()).filter(|_| kind == "effort"));
            let (left, had) = was.map_or_else(|| (None, self.now()), |p| (p.left, p.had));
            self.picking = Some(Picking { kind, id: d.id(), left, of, had, closed: None });
            return false;
        }
        if !matches!(shown, screen::Shown::Nothing) {
            return false;
        }
        if let Some(says) = says {
            let to = switch::Pair {
                model: says.model.map(|m| switch::spelled(&self.names, &m)),
                effort: says.effort.or_else(|| self.now().effort),
            };
            self.switched(to, None);
            return false;
        }
        let now = self.now();
        let Some(p) = &mut self.picking else { return false };
        let closed = *p.closed.get_or_insert_with(Instant::now);
        let turned = |now: &Option<String>, had: &Option<String>| now.is_some() && now != had;
        if p.left.as_ref() == Some(&p.id) || turned(&now.model, &p.had.model) || turned(&now.effort, &p.had.effort) {
            self.picking = None;
            return false;
        }
        if closed.elapsed() < SAYS {
            return false;
        }
        let model = (p.kind == "model" || p.of.is_some()) && self.screen["model"].is_null();
        let effort = self.screen["effort"].is_null();
        self.picking = None;
        if model {
            (self.log.model, self.picked, self.unsaid) = (None, None, true);
        }
        if effort {
            self.log.effort = None;
        }
        model || effort
    }

    /// What the agent just said it was set to, at the end of its conversation.
    fn news(&mut self, text: &str, shown: &screen::Shown) -> Option<switch::Told> {
        let agent = self.agent.filter(|_| matches!(shown, screen::Shown::Nothing))?;
        let (now, last) = switch::told(agent, text);
        // A list that was open before the first look at the conversation: the line under it is its own.
        let chose = |p: &Picking| p.left.as_ref() != Some(&p.id);
        let first = || self.picking.as_ref().is_some_and(chose).then(Vec::new);
        let before = self.told.replace(now).or_else(first)?;
        switch::news(&before, self.told.as_deref()?).filter(|_| last).cloned()
    }

    /// Counts the readings that name another model or effort.
    fn count(&mut self) {
        let now = self.now();
        if now != self.last {
            self.last = now;
            self.rev += 1;
        }
    }

    /// What to show of a terminal something couldn't go in to, and whether at once.
    fn force(&mut self, shown: screen::Shown, text: &str) -> (screen::Shown, bool) {
        let (Some(agent), Some(forced)) = (self.agent, self.forced.take()) else { return (shown, false) };
        match shown {
            screen::Shown::Asked(d) if !d.in_conversation() => (screen::Shown::Asked(d), false),
            screen::Shown::Panel(p) => {
                self.forced = Some(forced);
                (screen::Shown::Panel(p), true)
            }
            shown => {
                let held = screen::typed(agent, text);
                self.forced = match (forced, held) {
                    (_, None) => Some(Forced::View),
                    // Something else altogether is no edit of it: what the agent writes in an empty box.
                    (Forced::Draft(old), Some(now)) if !now.starts_with(&old) && !old.starts_with(&now) => None,
                    (_, Some(now)) if now.is_empty() => None,
                    (_, Some(now)) => Some(Forced::Draft(now)),
                };
                if self.forced.is_none() {
                    return (shown, false);
                }
                let rows: Vec<&str> = text.lines().map(str::trim_end).collect();
                (screen::Shown::raw(&rows), true)
            }
        }
    }

    /// What was chosen holds while the agent names no other model.
    fn recheck_picked(&mut self) {
        let Some(now) = self.now().model else { return };
        if let Some((_, then)) = &mut self.picked
            && then.as_ref() != Some(&now)
        {
            if self.picked_as.as_deref().is_some_and(|m| names(&now, m)) {
                *then = Some(now);
            } else {
                self.picked = None;
            }
        }
    }

    /// The agent, or its conversation, is another: nothing its screen showed holds.
    fn forget_screen(&mut self) {
        self.spinning = false;
        self.prompt = Value::Null;
        self.panel = Value::Null;
        self.screen = Value::Null;
        self.glimpsed = None;
        self.seen = Seen::default();
        (self.asked, self.forced, self.picking, self.told) = (None, None, None, None);
        self.late = Default::default();
        self.unsaid = false;
    }

    /// The panel to show: not one that has only just come. A screen no reader knows may be one the
    /// agent is about to draw over.
    fn glimpse(&mut self, panel: Value, now: Instant) -> Value {
        let least = if panel["raw"] == true { RAW } else { GLIMPSE };
        if !panel.is_null() && self.panel.is_null() && now - *self.glimpsed.get_or_insert(now) < least {
            return Value::Null;
        }
        self.glimpsed = None;
        panel
    }

    /// Another transcript, or none: read from its start. The same process still has its model.
    fn empty(&mut self, same: bool) {
        self.offset = 0;
        self.partial.clear();
        let old = std::mem::take(&mut self.log);
        if same {
            (self.log.model, self.log.effort) = (old.model, old.effort);
        }
        self.bound += 1;
        self.forget_screen();
        self.glance = true;
    }

    fn live(&self) -> Value {
        let (w, b) = self.activity();
        json!({"ev": "live", "prompt": self.prompt, "panel": self.panel, "screen": self.screen,
               "working": w, "blocked": b, "ended": self.ended, "modelRev": self.rev})
    }

    fn session(&self) -> Option<String> {
        self.agent.zip(self.path.as_deref()).and_then(|(a, p)| a.session_id(p))
    }

    fn looking(&self) -> bool {
        self.subs.iter().any(|c| c.visible.load(Ordering::Relaxed))
    }
}

/// A connection kept open, and None until it is needed again.
type Kept = Arc<Mutex<Option<hc::Conn>>>;

pub struct Hub {
    pub hc: hc::Bin,
    pub home: PathBuf,
    /// herdr-core runs its terminals somewhere this process can't read directly (WSL on Windows).
    core_elsewhere: bool,
    cores: Mutex<HashMap<Option<String>, Arc<Core>>>,
    /// A connection for each machine: a slow one holds up its own terminals only.
    rpc: Mutex<HashMap<Option<String>, Kept>>,
    /// What each agent's model picker showed last, by the machine it runs on.
    pub choices: Mutex<HashMap<(&'static str, Option<String>), switch::Choices>>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    /// By terminal, until it is removed: a view that watches again finds what still goes in.
    hands: Mutex<HashMap<String, Arc<Hands>>>,
    statuses: Mutex<HashMap<String, Value>>,
    /// Whether files are watched.
    watches: AtomicBool,
    /// Each with its own watcher: on macOS one that is given another folder starts again, and
    /// what was written just then goes unsaid.
    watched: Mutex<HashMap<PathBuf, (usize, notify::RecommendedWatcher)>>,
    /// By folder; none while it is read for the first time.
    indexes: Mutex<HashMap<String, Option<Arc<files::Index>>>>,
    me: Weak<Hub>,
}

impl Hub {
    #[cfg(test)]
    pub fn new(hc: PathBuf, home: PathBuf) -> Arc<Hub> {
        Hub::with(hc::Bin::at(hc), home, false)
    }

    pub fn with(hc: hc::Bin, home: PathBuf, core_elsewhere: bool) -> Arc<Hub> {
        Arc::new_cyclic(|me| Hub {
            hc,
            home,
            core_elsewhere,
            cores: Mutex::new(HashMap::new()),
            rpc: Mutex::new(HashMap::new()),
            choices: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
            hands: Mutex::new(HashMap::new()),
            statuses: Mutex::new(HashMap::new()),
            watches: AtomicBool::new(false),
            watched: Mutex::new(HashMap::new()),
            indexes: Mutex::new(HashMap::new()),
            me: me.clone(),
        })
    }

    pub fn start(self: &Arc<Self>) {
        self.watches.store(true, Ordering::Relaxed);
        let (a, b) = (Arc::downgrade(self), Arc::downgrade(self));
        let bin = self.hc.clone();
        std::thread::spawn(move || {
            hc::follow(
                bin,
                move |terms| {
                    if let Some(h) = a.upgrade() {
                        h.on_snapshot(terms)
                    }
                },
                move |t, ty, data| {
                    if let Some(h) = b.upgrade() {
                        h.on_event(t, ty, data)
                    }
                },
            )
        });
    }

    /// For what answers at once: one call at a time goes over a connection. Keys and messages take a Hand.
    pub fn rpc(&self, method: &str, params: Value) -> Result<Value, String> {
        let on = params["terminal"].as_str().and_then(|t| t.split_once('/')).map(|(machine, _)| machine.to_owned());
        let conn = lock(&self.rpc).entry(on).or_default().clone();
        let mut g = lock(&conn);
        for attempt in 0..2 {
            if g.is_none() {
                *g = Some(hc::Conn::open(&self.hc)?);
            }
            match g.as_mut().unwrap().call(method, params.clone()) {
                Ok(v) => return Ok(v),
                Err(e) if e.starts_with("hc connect") => {
                    *g = None;
                    if attempt == 1 || e.starts_with(hc::LATE) {
                        return Err(e);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Err("hc connect closed".into())
    }

    fn hands(&self, terminal: &str) -> Arc<Hands> {
        lock(&self.hands).entry(terminal.to_owned()).or_default().clone()
    }

    pub fn queue(&self, terminal: &str) -> Arc<hand::Queue> {
        self.hands(terminal).queue.clone()
    }

    fn session(&self, terminal: &str) -> Arc<Session> {
        let mut map = lock(&self.sessions);
        // A closed session is on its way out: a new view gets a new one.
        if let Some(s) = map.get(terminal).filter(|s| !lock(&s.st).closed) {
            return s.clone();
        }
        let s = Arc::new(Session {
            terminal: terminal.to_string(),
            core: self.core_of(terminal),
            st: Mutex::new(State::default()),
            binding: Mutex::new(()),
            pumping: Mutex::new(()),
            wake: Condvar::new(),
            rebinds: Mutex::default(),
            rebind: Condvar::new(),
            hands: self.hands(terminal),
        });
        map.insert(terminal.to_string(), s.clone());
        s
    }

    /// The machine a terminal is read through: another machine's ("box/t3"), or herdr-core's
    /// own where that isn't this computer (WSL); None for this computer's files.
    fn core_of(&self, terminal: &str) -> Option<Arc<Core>> {
        let on = match terminal.split_once('/') {
            Some((machine, _)) => Some(machine.to_string()),
            None if self.core_elsewhere => None,
            None => return None,
        };
        let mut cores = lock(&self.cores);
        Some(cores.entry(on.clone()).or_insert_with(|| Arc::new(Core::new(self.hc.clone(), on))).clone())
    }

    pub fn existing(&self, terminal: &str) -> Option<Arc<Session>> {
        lock(&self.sessions).get(terminal).cloned()
    }

    fn client_session(&self, client: &Client) -> Option<Arc<Session>> {
        let t = lock(&client.terminal).clone()?;
        self.existing(&t)
    }

    /// The client now follows terminal (which the view says runs hint); answers request
    /// id with its snapshot.
    pub fn watch(&self, client: &Arc<Client>, terminal: &str, hint: Option<Agent>, id: &Value) {
        self.unwatch(client);
        *lock(&client.terminal) = Some(terminal.to_string());
        loop {
            let s = self.session(terminal);
            if let Some(status) = lock(&self.statuses).get(terminal) {
                let mut st = lock(&s.st);
                if st.status_version == 0 {
                    st.apply_status(status.clone());
                }
            }
            lock(&s.st).hint = hint;
            self.bind(&s);
            let mut st = lock(&s.st);
            if st.closed {
                // Its last view left while this one came in.
                continue;
            }
            st.subs.push(client.clone());
            if st.log.turn_open {
                // A look at the screen tells whether the turn still runs.
                st.signal = Some(Instant::now());
            }
            st.glance = true;
            // Answered under the lock: no event about the session reaches the view before its snapshot.
            client.send(&json!({"id": id, "state": snapshot(&s.terminal, &st)}));
            drop(st);
            self.kick(&s);
            return;
        }
    }

    pub fn unwatch(&self, client: &Arc<Client>) {
        let Some(t) = lock(&client.terminal).take() else { return };
        let Some(s) = self.existing(&t) else { return };
        let (empty, dir, side) = {
            let mut st = lock(&s.st);
            st.subs.retain(|c| !Arc::ptr_eq(c, client));
            let empty = st.subs.is_empty();
            // Closed under the lock: a watch taken for it from now on is let go, not kept.
            st.closed |= empty;
            if empty { (true, st.watching.take(), std::mem::take(&mut st.side)) } else { (false, None, Vec::new()) }
        };
        if empty {
            let mut map = lock(&self.sessions);
            if map.get(&t).is_some_and(|e| Arc::ptr_eq(e, &s)) {
                map.remove(&t);
            }
            drop(map);
            if let Some(d) = dir {
                self.unwatch_dir(&d);
            }
            for w in side {
                self.unwatch_dir(&w.key);
            }
        }
    }

    pub fn set_visible(&self, client: &Arc<Client>, on: bool) {
        client.visible.store(on, Ordering::Relaxed);
        if let Some(s) = self.client_session(client)
            && on
        {
            {
                let mut st = lock(&s.st);
                if st.log.turn_open {
                    st.signal = Some(Instant::now());
                }
                st.glance = true;
            }
            self.kick(&s);
            // Another agent may have started there meanwhile; nothing says so until its first turn.
            self.rebind_later(&s.terminal, 0);
            if s.core.is_some() {
                // Read now, not on the next poll.
                let (Some(hub), s) = (self.me.upgrade(), s.clone()) else { return };
                std::thread::spawn(move || hub.pump(&s, false));
            }
        }
    }

    /// No session id is reported by the terminal. With several pis or Codexes in a
    /// folder the transcript's timestamp alone can put it in the wrong pane.
    fn shares_folder(&self, own: Agent, terminal: &str, cwd: &str) -> bool {
        let Ok(list) = self.rpc("terminal.list", json!({})) else { return true };
        list["terminals"].as_array().into_iter().flatten().any(|t| {
            if t["address"].as_str() == Some(terminal) || t["name"].as_str() == Some(terminal) {
                return false;
            }
            let hint = t["status"]["app"].as_str().and_then(Agent::from_program);
            let (agent, _, there) = runs(t, hint, cfg!(windows));
            let elsewhere = t["address"].as_str().is_some_and(|a| machine(a) != machine(terminal));
            agent == Some(own) && !elsewhere && same_dir(&there, cwd)
        })
    }

    /// The transcripts the other terminals of that machine show.
    fn taken(&self, s: &Session) -> Vec<PathBuf> {
        let core = |s: &Session| s.core.as_ref().map(Arc::as_ptr);
        let all: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        let others = all.iter().filter(|o| o.terminal != s.terminal && core(o) == core(s));
        others.filter_map(|o| Some(lock(&o.st)).filter(|st| !st.ended)?.path.clone()).collect()
    }

    /// The session of a pi or a Codex beside another in its folder, and what vouches for it from now on.
    /// bound is what its last bind found; echoed is the one session, of the folder's, whose last
    /// message is in a screen's text.
    ///
    /// herdr-core reads history by scrolling an idle pi, and holds its keys and messages for the
    /// seconds that takes. So it is read only when the session may be another: another's last
    /// message is on the screen, or a turn ended that the file bound has nothing of.
    fn beside_others(
        &self,
        (s, own): (&Session, Agent),
        (previous, vouched): (Option<PathBuf>, Option<Vouch>),
        now: Vouch,
        status: &Value,
        echoed: impl Fn(&str) -> Option<PathBuf>,
    ) -> (Option<PathBuf>, Option<Vouch>) {
        let (terminal, look) = (s.terminal.as_str(), s.look());
        let written = previous.as_deref().and_then(|p| look.modified(p));
        let previous = previous.filter(|_| written.is_some());
        let gained = previous.is_some() && vouched.is_some_and(|(_, then)| then != written);
        let known = gained || vouched.is_some_and(|(turn, _)| turn == now.0);
        let find = |shown: &Value| echoed(shown["text"].as_str().unwrap_or(""));
        let what = |lines: u32| json!({"terminal": terminal, "lines": lines});
        let on_screen = find(&self.rpc("terminal.read", what(0)).unwrap_or_default());
        if on_screen.is_none() && known || on_screen.is_some() && on_screen == previous {
            return (previous, Some(now));
        }
        // Codex's locate takes nothing from a screen that two of them may show.
        if let Some(path) = on_screen.as_deref().filter(|_| own == Agent::Codex) {
            let written = look.modified(path);
            return (on_screen, Some((now.0, written)));
        }
        // On a connection of its own: the other terminals' screens are read over rpc()'s.
        let all = hc::Conn::open(&self.hc).and_then(|mut c| c.call("terminal.read", what(120))).unwrap_or_default();
        let whole = all["complete"] == true;
        // At work it isn't scrolled: its screen has to do, unless its own file has gained too.
        let at_work = matches!(status["state"].as_str(), Some("working" | "blocked"));
        let found = if whole { find(&all) } else { on_screen.filter(|_| at_work && !gained) };
        match found {
            Some(path) => {
                let written = look.modified(&path);
                (Some(path), Some((now.0, written)))
            }
            None => (previous, (known || whole).then_some(now)),
        }
    }

    /// Which agent and conversation the terminal runs now; reloads when it changed.
    fn bind(&self, s: &Arc<Session>) {
        let _one = lock(&s.binding);
        if !self.existing(&s.terminal).is_some_and(|e| Arc::ptr_eq(&e, s)) {
            // Nobody watches it any more (a late rebind): nothing to load or watch.
            return;
        }
        let (status_version, bound) = {
            let st = lock(&s.st);
            (st.status_version, st.path.clone().filter(|_| told_apart(st.agent, s)))
        };
        // Before the turns are counted: what a turn writes after this shows as written since.
        let written = bound.as_deref().and_then(|p| s.look().modified(p));
        let info = match self.rpc("terminal.get", json!({"terminal": s.terminal})) {
            Ok(info) if !info.is_null() => info,
            Err(e) if hc::gone(&e) => return self.end(s),
            // That says nothing about the agent: what is bound stays.
            _ => return self.rebind_later(&s.terminal, ASK_AGAIN_MS),
        };
        let hint = lock(&s.st).hint;
        let (agent, pid, cwd) = runs(&info, hint, cfg!(windows));
        let born = info["created_ms"].as_u64().map(|ms| UNIX_EPOCH + Duration::from_millis(ms));
        let home = match &s.core {
            Some(c) => c.home(),
            None => Some(self.home.clone()),
        };
        let r = pid.map(|(pid, own)| Proc { pid, own, cwd: &cwd, born });
        let others = if told_apart(agent, s) { self.taken(s) } else { Vec::new() };
        let mut binding = Binding { others: &others, ..Binding::default() };
        let mut shared = false;
        if let Some(own) = agent.filter(|_| told_apart(agent, s)) {
            binding.requested = requested(own, &info["foreground"]["argv"]).or_else(|| requested(own, &info["argv"]));
            let was = {
                let st = lock(&s.st);
                st.shared && st.foreground == pid && same_dir(&st.cwd, &cwd)
            };
            shared = binding.requested.is_none() && (was || self.shares_folder(own, &s.terminal, &cwd));
        }
        let locate = |binding: Binding| match (agent, &r, &home) {
            (Some(a), Some(r), Some(h)) => a.locate(r, s.look(), h, binding),
            _ => None,
        };
        // A Codex on its daemon has two that began since it did once it was given /new.
        let by_screen = shared || agent == Some(Agent::Codex);
        let (mut path, mut vouched) = (None, None);
        if let Some(own) = agent.filter(|_| by_screen) {
            let same = {
                let st = lock(&s.st);
                (st.agent == agent && st.foreground == pid).then_some(st.vouched)
            };
            let bound = same.map(|vouched| (bound, vouched)).unwrap_or_default();
            (path, vouched) = if turn_just_began(&info) {
                // Its message is on the screen before it is in its file, and another may have
                // been told the same.
                self.rebind_later(&s.terminal, WRITTEN_BY.as_millis() as u64);
                bound
            } else {
                self.beside_others((s, own), bound, (info["turn"].as_u64(), written), &info["status"], |screen| {
                    locate(Binding { screen: Some(screen), ..binding })
                })
            };
        }
        if path.is_none() && !shared {
            path = locate(binding);
            vouched = path.as_deref().filter(|_| by_screen).map(|p| (info["turn"].as_u64(), s.look().modified(p)));
        }
        let side = match (agent, &r, &home) {
            (Some(a), Some(r), Some(h)) => a.side_files(r, s.look(), h),
            _ => Vec::new(),
        };
        {
            let mut st = lock(&s.st);
            if home.is_some() {
                st.home = home.clone();
            }
            if !cwd.is_empty() {
                st.cwd = cwd;
            }
            // Don't roll back a newer status event while locating a transcript.
            if info["status"].is_object() && st.status_version == status_version {
                st.apply_status(info["status"].clone());
            }
        }
        let (bound, was, old, left) = {
            let st = lock(&s.st);
            (st.agent, st.foreground, st.path.clone(), st.left.clone())
        };
        if agent.is_none() && bound.is_some() {
            // A command the agent runs in the foreground for a moment leaves its process there. The
            // terminal's own program in front (its shell), or no such process: it left.
            let front = info["foreground"]["pid"].as_i64();
            let shell = front.is_some() && front == info["pid"].as_i64();
            let there = !shell && was.is_some_and(|(pid, _)| s.look().process_start(pid).is_some());
            if !there || finished(&info) {
                self.end(s);
            }
            return;
        }
        let same = bound == agent && was.is_some() && was == pid;
        if let (true, Some(left)) = (same, &left) {
            // Until it has a transcript of its own, or the one it left is written again.
            path = path.filter(|p| (p, s.look().modified(p)) != (&left.0, left.1));
        } else if same && path.is_none() && side.iter().all(|f| s.look().modified(f).is_none()) {
            // On its way out it lets go of its conversation before it ends.
            path = old;
        }
        self.set_side(s, side);
        let context_limit = if agent == Some(Agent::Claude) && s.core.is_none() {
            crate::context::claude_limit(&self.home)
        } else {
            None
        };
        let mut st = lock(&s.st);
        st.shared = shared;
        st.vouched = vouched;
        st.foreground = agent.and(pid);
        let back = std::mem::take(&mut st.ended);
        if back {
            // Its conversation is read again, without what was cut short.
            st.path = None;
        }
        if !same {
            st.picked = None;
            if let Some(agent) = agent.filter(|_| back || was.is_some()) {
                self.forget_choices(&s.terminal, agent);
            }
        }
        if !same || path.is_some() {
            st.left = None;
        }
        if st.agent == agent && st.path == path && !back {
            // It may just have started, and its screen says what it runs.
            st.glance |= !same || st.log.model.is_none();
            drop(st);
            self.kick(s);
            return;
        }
        let old = st.watching.take();
        st.agent = agent;
        st.empty(same);
        st.context_limit = context_limit;
        st.signal = path.as_deref().and_then(modified_at);
        st.path = path.clone();
        drop(st);
        if let Some(d) = old {
            self.unwatch_dir(&d);
        }
        if s.core.is_some() {
            self.poll_start(s);
        } else if let Some(p) = &path
            && let Some(d) = self.watch_dir(p)
        {
            self.keep_watch(s, p, d);
        }
        self.pump(s, true);
        let mut st = lock(&s.st);
        let snap = snapshot(&s.terminal, &st);
        broadcast(&mut st.subs, &json!({"ev": "snapshot", "state": snap}));
        drop(st);
        // pump starts the screen reader only when the transcript had something; the glance above needs it too.
        self.kick(s);
    }

    /// The agent is no longer in the terminal: the conversation stays, what waited for an answer
    /// goes, and the screen, which is the shell's now, isn't read until an agent is back.
    fn end(&self, s: &Session) {
        let mut st = lock(&s.st);
        if st.agent.is_none() {
            st.apply_status(Value::Null);
        }
        if st.agent.is_none() || st.ended {
            return;
        }
        st.ended = true;
        st.bound += 1;
        st.foreground = None;
        st.forget_screen();
        st.glance = false;
        (st.waits_since, st.stopped, st.signal, st.expect) = (None, None, None, None);
        (st.look, st.hurry, st.picked, st.left) = (None, None, None, None);
        let mut changed = Vec::new();
        st.log.gone(&mut changed);
        changed.sort_unstable();
        changed.dedup();
        let (entries, live) = (entries_msg(&st, &changed), st.live());
        broadcast(&mut st.subs, &entries);
        broadcast(&mut st.subs, &live);
    }

    /// A message or a command went in from the chat view. After /new or /clear the agent has
    /// another conversation, which it writes with the first message: until then an answer to the
    /// old one's question would go to the new one.
    pub fn sent(&self, terminal: &str, text: &str) {
        let Some(s) = self.existing(terminal).filter(|_| matches!(text.trim(), "/new" | "/clear")) else { return };
        let Some(path) = lock(&s.st).path.clone() else { return };
        let written = s.look().modified(&path);
        let old = {
            let mut st = lock(&s.st);
            // At work it refuses the command, or keeps it for later.
            if st.activity().0 || st.path.as_ref() != Some(&path) {
                return;
            }
            st.path = None;
            st.left = Some((path, written));
            st.empty(true);
            let snap = snapshot(&s.terminal, &st);
            broadcast(&mut st.subs, &json!({"ev": "snapshot", "state": snap}));
            st.watching.take()
        };
        if let Some(d) = old {
            self.unwatch_dir(&d);
        }
        self.kick(&s);
    }

    /// Keeps a watch taken on path's folder, or lets it go: the session closed, moved to
    /// another transcript, or got one from another thread first.
    fn keep_watch(&self, s: &Session, path: &Path, dir: PathBuf) {
        let mut st = lock(&s.st);
        if st.closed || st.watching.is_some() || st.path.as_deref() != Some(path) {
            drop(st);
            self.unwatch_dir(&dir);
        } else {
            st.watching = Some(dir);
        }
    }

    /// Watches the files beside the transcript the agent wants watched; a file that
    /// isn't there yet is tried again on the next bind.
    fn set_side(&self, s: &Arc<Session>, want: Vec<PathBuf>) {
        if s.core.is_some() {
            // Not watched there: the poll looks whether one was written (side_moved).
            if lock(&s.st).side_seen.iter().map(|(p, _)| p).eq(want.iter()) {
                return;
            }
            let seen: Vec<_> = want.into_iter().map(|p| (s.look().modified(&p), p)).map(|(m, p)| (p, m)).collect();
            lock(&s.st).side_seen = seen;
            return;
        }
        let old = {
            let mut st = lock(&s.st);
            if st.side.iter().map(|w| &w.path).eq(want.iter()) {
                return;
            }
            std::mem::take(&mut st.side)
        };
        for w in old {
            self.unwatch_dir(&w.key);
        }
        let mut side = Vec::new();
        for path in want {
            if let Some((key, file)) = self.watch_file(&path) {
                side.push(SideWatch { path, key, file });
            }
        }
        let mut st = lock(&s.st);
        if st.closed {
            drop(st);
            for w in side {
                self.unwatch_dir(&w.key);
            }
        } else {
            st.side = side;
        }
    }

    /// Reads what the transcript gained; sends the entries that changed.
    fn pump(&self, s: &Arc<Session>, quiet: bool) {
        let _one = lock(&s.pumping);
        // A read on another machine carries at most a few MiB: read on until it has it all.
        for _ in 0..64 {
            if !self.pump_once(s, quiet) {
                break;
            }
        }
    }

    /// One read, outside the state's lock; whether there is more to read.
    fn pump_once(&self, s: &Arc<Session>, quiet: bool) -> bool {
        let (path, agent, offset) = {
            let st = lock(&s.st);
            let (Some(path), Some(agent)) = (st.path.clone(), st.agent) else { return false };
            (path, agent, st.offset)
        };
        // A long transcript is read from its last MAX_READ bytes, from the first whole line;
        // after that, all it gained, however much: nothing else would read the rest.
        let Some(chunk) = s.look().read_from(&path, offset, MAX_READ) else { return false };
        let mut st = lock(&s.st);
        if st.path.as_ref() != Some(&path) || st.agent != Some(agent) || st.offset != offset {
            // Bound to another one, or read by another thread, meanwhile.
            return false;
        }
        let mut reset = false;
        if chunk.len < offset {
            st.offset = 0;
            st.partial.clear();
            st.log = Log::default();
            reset = true;
        }
        if chunk.bytes.is_empty() {
            return false;
        }
        let more = chunk.start + (chunk.bytes.len() as u64) < chunk.len;
        // A tail starts mid-line (nothing is held at offset 0).
        let tail = st.offset == 0 && chunk.start > 0;
        st.offset = chunk.start + chunk.bytes.len() as u64;
        // Read on from the unfinished line left last time; a first read (up to 16 MiB) isn't copied.
        let data = if st.partial.is_empty() {
            chunk.bytes
        } else {
            let mut d = std::mem::take(&mut st.partial);
            d.extend_from_slice(&chunk.bytes);
            d
        };
        let from = if tail { memchr::memchr(b'\n', &data).map_or(data.len(), |i| i + 1) } else { 0 };
        let before = (st.log.turn_open, st.log.model.clone(), st.log.effort.clone(), st.log.usage.clone());
        // agy: <conversation>/.system_generated/logs/transcript_full.jsonl.
        // A remote URI must never name a file on this computer.
        if agent == Agent::Agy && s.core.is_none() {
            st.log.uploads = path.ancestors().nth(3).map(|dir| dir.join(".user_uploaded"));
        }
        let home = st.home.as_deref().unwrap_or(&self.home).to_string_lossy().into_owned();
        if s.core.is_none() && !st.cwd.is_empty() && st.cwd != home {
            st.log.workspace = Some(PathBuf::from(&st.cwd));
        }
        let mut changed = Vec::new();
        let mut start = from;
        let mut lines = Vec::new();
        for end in memchr::memchr_iter(b'\n', &data[from..]).map(|i| from + i) {
            lines.extend(std::str::from_utf8(&data[start..end]));
            start = end + 1;
        }
        for d in agent.parse_all(&lines).into_iter().flatten() {
            agent.apply(&mut st.log, &d, &home, &mut changed);
        }
        st.partial = data[start..].to_vec();
        st.recheck_picked();
        st.count();
        let moved = before != (st.log.turn_open, st.log.model.clone(), st.log.effort.clone(), st.log.usage.clone());
        if before.3 != st.log.usage
            && let Some(screen) = st.screen.as_object_mut()
        {
            screen.remove("remaining");
            screen.remove("statusLeft");
        }
        if changed.is_empty() && !reset && !moved {
            return more;
        }
        st.signal = Some(Instant::now());
        if !quiet {
            let msg = if reset {
                json!({"ev": "snapshot", "state": snapshot(&s.terminal, &st)})
            } else {
                changed.sort_unstable();
                changed.dedup();
                entries_msg(&st, &changed)
            };
            broadcast(&mut st.subs, &msg);
        }
        drop(st);
        self.kick(s);
        more
    }

    /// Starts the screen reader if the agent works (or waits on a menu) and a chat view is on
    /// screen; one that runs looks again how long it has to wait.
    fn kick(&self, s: &Arc<Session>) {
        {
            let mut st = lock(&s.st);
            if st.ticking {
                s.wake.notify_one();
                return;
            }
            if !st.reading() || !st.looking() {
                return;
            }
            st.ticking = true;
        }
        let (Some(hub), s) = (self.me.upgrade(), s.clone()) else { return };
        std::thread::spawn(move || hub.tick(&s));
    }

    fn tick(&self, s: &Arc<Session>) {
        loop {
            let mut st = lock(&s.st);
            loop {
                let over = !st.reading() || !st.looking();
                if !over && st.busy() {
                    st.settled = false;
                } else if !std::mem::replace(&mut st.settled, true) {
                    // A fast turn may never show a spinner. When the fallback
                    // activity window expires there may be no more file events.
                    let estimated = !st.status["state"].is_string() && (st.expect.is_some() || st.log.turn_open);
                    if st.spinning || estimated {
                        let (w, b) = st.activity();
                        st.spinning = false;
                        broadcast(&mut st.subs, &json!({"ev": "live", "working": w, "blocked": b}));
                    }
                }
                if over {
                    st.ticking = false;
                    return;
                }
                if st.glance {
                    // Taken now, not after the read: a view that opens during the read gets a
                    // read of its own, and a read that fails isn't tried again at once.
                    st.glance = false;
                    break;
                }
                // Keys that go in while it waits, and a view that opens, cut the wait short.
                let due = st.since.map_or(Duration::ZERO, |t| st.pace(s.core.is_some()).saturating_sub(t.elapsed()));
                if due.is_zero() {
                    break;
                }
                st = s.wake.wait_timeout(st, due).unwrap_or_else(|e| e.into_inner()).0;
            }
            st.since = Some(Instant::now());
            st.quick += 1;
            let bound = st.bound;
            drop(st);
            if s.core.is_none() {
                // Another machine's transcript is read by poll.
                self.retry_watch(s);
                self.pump(s, false);
            }
            // The screen only, no history: everything read here is at its bottom. History of a
            // full-screen app (Claude Code) is read by scrolling it: seconds a read, and a
            // scroll moves the selection of a panel it shows (/config).
            // The lock isn't held for it: a remote read takes most of a second, and what is typed
            // would find no gap. What was read while somebody typed is thrown away.
            let Some(free) = s.menu.free() else { continue };
            let r = match self.rpc("terminal.read", json!({"terminal": s.terminal, "lines": 0})) {
                Ok(r) => r,
                Err(e) => {
                    if hc::gone(&e) {
                        self.end(s);
                    }
                    continue;
                }
            };
            let text = r["text"].as_str().unwrap_or("");
            let spinning = screen::working(text);
            let mut st = lock(&s.st);
            if st.bound != bound || s.menu.free() != Some(free) {
                continue;
            }
            let usage = screen::footer(st.agent, text);
            let blocked = st.waits_since.is_some_and(|t| t.elapsed() > UNREAD);
            let shown = screen::read(st.agent, text, &st.log.waiting, blocked);
            let (mut shown, at_once) = st.force(shown, text);
            if let screen::Shown::Asked(d) = &mut shown {
                st.seen.place(d);
                // The same page with less of it in view is still the one that was sent.
                let known = st.asked.take().filter(|(_, old)| old.same(d));
                st.asked = Some((known.map_or_else(|| d.id(), |(id, _)| id), d.clone()));
            } else {
                (st.seen, st.asked) = (Seen::default(), None);
            }
            if let Some(names) = st.agent.and_then(|agent| self.saw(&s.terminal, agent, &shown)) {
                st.names = names;
            }
            if spinning {
                st.signal = Some(Instant::now());
            }
            let was = (st.log.model.clone(), st.log.effort.clone());
            let says = st.news(text, &shown);
            let usage = st.footer(usage);
            if st.agent == Some(Agent::Claude) {
                let unsaid = st.unsaid;
                claude_says(&mut st.log, text, &usage, unsaid);
            }
            // What covers the footer, or a part of it, leaves what it said last.
            let covered = match &shown {
                screen::Shown::Nothing => false,
                screen::Shown::Asked(d) => !d.in_conversation(),
                screen::Shown::Panel(_) => true,
            };
            let keep = if covered { screen::keep_covered } else { screen::keep_context };
            let usage = keep(usage, &st.screen);
            let mut changed = spinning != st.spinning || usage != st.screen;
            (st.spinning, st.screen) = (spinning, usage);
            st.recheck_picked();
            if st.follow(&shown, says)
                && let Some(agent) = st.agent
            {
                self.unsure(&s.terminal, agent);
            }
            let rev = st.rev;
            st.count();
            if was != (st.log.model.clone(), st.log.effort.clone()) {
                let msg = entries_msg(&st, &[]);
                broadcast(&mut st.subs, &msg);
            }
            let (mut prompt, panel) = shown.json();
            if let Some((id, _)) = &st.asked {
                prompt["id"] = json!(id);
            }
            if at_once {
                st.glimpsed = Some(Instant::now() - RAW);
            }
            let panel = st.glimpse(panel, Instant::now());
            if prompt != st.prompt || panel != st.panel {
                if st.hurrying() {
                    st.hurry = Some(Instant::now() + HURRY_ON);
                }
                changed = true;
                (st.prompt, st.panel) = (prompt, panel);
            }
            if changed || rev != st.rev {
                let msg = st.live();
                broadcast(&mut st.subs, &msg);
            }
        }
    }

    /// Another machine's transcript has no file watcher here: poll reads it.
    fn poll_start(&self, s: &Arc<Session>) {
        {
            let mut st = lock(&s.st);
            if st.polling || st.closed {
                return;
            }
            st.polling = true;
        }
        let (Some(hub), s) = (self.me.upgrade(), s.clone()) else { return };
        std::thread::spawn(move || hub.poll(&s));
    }

    /// Reads the transcript while a view shows it, more often while the agent works; binds
    /// again when a side file was written (/clear, /resume) and, now and then, while the
    /// agent has no transcript yet. Ends with the session.
    fn poll(&self, s: &Arc<Session>) {
        let mut n: u32 = 0;
        loop {
            let wait = {
                let mut st = lock(&s.st);
                if st.closed {
                    st.polling = false;
                    return;
                }
                if st.busy() { POLL_BUSY } else { POLL_IDLE }
            };
            std::thread::sleep(wait);
            let (looking, unbound) = {
                let st = lock(&s.st);
                (st.looking() && !st.closed, st.agent.is_some() && st.path.is_none())
            };
            if !looking {
                continue;
            }
            n = n.wrapping_add(1);
            self.pump(s, false);
            if self.side_moved(s) || unbound && n.is_multiple_of(4) {
                self.rebind_later(&s.terminal, 0);
            }
        }
    }

    /// Whether a side file on another machine was written since it was last looked at.
    fn side_moved(&self, s: &Session) -> bool {
        let seen = lock(&s.st).side_seen.clone();
        if seen.is_empty() {
            return false;
        }
        let now: Vec<_> = seen.iter().map(|(p, _)| (p.clone(), s.look().modified(p))).collect();
        if now == seen {
            return false;
        }
        let mut st = lock(&s.st);
        if st.side_seen.iter().map(|(p, _)| p).eq(now.iter().map(|(p, _)| p)) {
            st.side_seen = now;
        }
        true
    }

    fn retry_watch(&self, s: &Arc<Session>) {
        let path = {
            let st = lock(&s.st);
            if st.watching.is_some() {
                return;
            }
            st.path.clone()
        };
        if let Some(p) = path
            && let Some(d) = self.watch_dir(&p)
        {
            self.keep_watch(s, &p, d);
        }
    }

    /// Watches the transcript's folder, by its real path: that is what the OS reports.
    fn watch_dir(&self, file: &Path) -> Option<PathBuf> {
        self.watch_key(&real(file.parent()?)?)
    }

    /// Watches one file: (the key it is watched under, its real path). FSEvents
    /// follows a path across rename-over and reports nothing else; inotify would
    /// lose a replaced file, so elsewhere its folder is watched. A file not made yet
    /// (a Claude starting writes its sessions file) is watched by its folder, to see it made.
    fn watch_file(&self, file: &Path) -> Option<(PathBuf, PathBuf)> {
        match real(file) {
            Some(f) => {
                let key = if cfg!(target_os = "macos") { f.clone() } else { f.parent()?.to_path_buf() };
                Some((self.watch_key(&key)?, f))
            }
            None => {
                let dir = real(file.parent()?)?;
                let f = dir.join(file.file_name()?);
                Some((self.watch_key(&dir)?, f))
            }
        }
    }

    fn watch_key(&self, key: &Path) -> Option<PathBuf> {
        if !self.watches.load(Ordering::Relaxed) {
            return None;
        }
        let mut watched = lock(&self.watched);
        if let Some((n, _)) = watched.get_mut(key) {
            *n += 1;
            return Some(key.to_path_buf());
        }
        let me = self.me.clone();
        let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let (Ok(ev), Some(hub)) = (res, me.upgrade()) {
                hub.on_files(&ev.paths);
            }
        })
        .ok()?;
        w.watch(key, RecursiveMode::NonRecursive).ok()?;
        watched.insert(key.to_path_buf(), (1, w));
        Some(key.to_path_buf())
    }

    fn unwatch_dir(&self, dir: &Path) {
        let mut watched = lock(&self.watched);
        let Some((n, _)) = watched.get_mut(dir) else { return };
        *n -= 1;
        // Its thread may be in on_files: it ends once the map is free.
        let _last = if *n == 0 { watched.remove(dir) } else { None };
        drop(watched);
    }

    fn on_files(&self, paths: &[PathBuf]) {
        let sessions: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        for s in sessions {
            let (transcript, binding) = {
                let st = lock(&s.st);
                hits(st.watching.as_deref(), st.side.iter().map(|w| w.file.as_path()), paths)
            };
            if binding {
                // /clear or /resume: a new conversation.
                self.rebind_later(&s.terminal, 0);
            }
            if transcript {
                self.pump(&s, false);
            }
        }
    }

    fn on_snapshot(&self, terms: &[Value]) {
        let all: HashMap<String, Value> =
            terms.iter().filter_map(|t| Some((t["address"].as_str()?.to_string(), t["status"].clone()))).collect();
        *lock(&self.statuses) = all.clone();
        // Any of them may have gone, or run something else, while no events came.
        let watched: Vec<String> = lock(&self.sessions).keys().cloned().collect();
        for t in &watched {
            self.rebind_later(t, 0);
        }
        for (t, status) in all {
            self.set_status(&t, status);
        }
    }

    fn on_event(&self, terminal: &str, ty: &str, data: &Value) {
        match ty {
            "status" => {
                let status = if data.get("status").is_some() { data["status"].clone() } else { data.clone() };
                lock(&self.statuses).insert(terminal.to_string(), status.clone());
                self.set_status(terminal, status);
            }
            "finished" | "removed" | "lost" | "restarted" => {
                lock(&self.statuses).remove(terminal);
                self.set_status(terminal, Value::Null);
                self.rebind_later(terminal, 0);
                if ty == "removed" {
                    lock(&self.hands).remove(terminal);
                }
            }
            "turn" | "title" | "foreground" => self.rebind_later(terminal, 0),
            _ => {}
        }
    }

    fn set_status(&self, terminal: &str, status: Value) {
        let Some(s) = self.existing(terminal) else { return };
        let started = {
            let mut st = lock(&s.st);
            // It asks something now: what, shows at once.
            st.glance |= status["state"] == "blocked" && st.status["state"] != "blocked";
            st.apply_status(status)
        };
        if started {
            // A new turn may be in a new conversation (/clear, /resume).
            self.rebind_later(terminal, 0);
        }
        self.kick(&s);
    }

    /// A message went to the agent from the chat view: read the screen and the
    /// transcript until the turn shows, even before the program says it works.
    pub fn expect_turn(&self, terminal: &str) {
        let Some(s) = self.existing(terminal) else { return };
        lock(&s.st).expect = Some(Instant::now());
        self.kick(&s);
    }

    /// Keys or a message went to the agent from the chat view: read its screen often for a
    /// while, whatever it is doing, so what they open or change shows at once.
    pub fn look(&self, terminal: &str, how_long: Duration) {
        self.set_look(terminal, how_long, false);
    }

    /// As look(), and a longer look is cut short: a message that has gone in no longer needs
    /// LOOK_WHILE_SENDING, which was for while it waited.
    pub fn look_only(&self, terminal: &str, how_long: Duration) {
        self.set_look(terminal, how_long, true);
    }

    fn set_look(&self, terminal: &str, how_long: Duration, shorten: bool) {
        let Some(s) = self.existing(terminal) else { return };
        {
            let mut st = lock(&s.st);
            let until = Instant::now() + how_long;
            if shorten || st.look.is_none_or(|t| t < until) {
                st.look = Some(until);
            }
            st.hurry = Some(Instant::now() + HURRY);
            st.quick = 0;
            st.since = Some(Instant::now());
        }
        self.kick(&s);
    }

    /// The agent in a terminal, and what its transcript has open.
    pub fn asked(&self, terminal: &str) -> (Option<Agent>, Waiting) {
        let Some(s) = self.existing(terminal) else { return (None, Waiting::default()) };
        let st = lock(&s.st);
        (st.agent.filter(|_| !st.ended), st.log.waiting.clone())
    }

    /// Whether a dialog or a panel on this screen would take what is typed.
    pub fn waits(&self, terminal: &str, screen: &str) -> bool {
        let (agent, waiting) = self.asked(terminal);
        match screen::read(agent, screen, &waiting, false) {
            screen::Shown::Nothing => false,
            screen::Shown::Asked(d) => !d.in_conversation(),
            screen::Shown::Panel(_) => true,
        }
    }

    /// One tool call's arguments and output in full.
    pub fn tool(&self, terminal: &str, entry: usize, call: usize) -> Option<Value> {
        lock(&self.existing(terminal)?.st).log.whole(entry, call)
    }

    pub fn rebind_later(&self, terminal: &str, ms: u64) {
        let (Some(hub), Some(s)) = (self.me.upgrade(), self.existing(terminal)) else { return };
        {
            let mut owed = lock(&s.rebinds);
            if ms == 0 {
                owed.now = true;
            } else {
                owed.at = owed.at.max(Some(Instant::now() + Duration::from_millis(ms)));
            }
            if std::mem::replace(&mut owed.running, true) {
                s.rebind.notify_one();
                return;
            }
        }
        std::thread::spawn(move || {
            while s.rebind_due() {
                hub.bind(&s);
            }
        });
    }

    pub fn page(&self, client: &Client, before: usize, count: usize) -> Value {
        let Some(s) = self.client_session(client) else { return json!([]) };
        let st = lock(&s.st);
        let end = before.min(st.log.entries.len());
        let start = end.saturating_sub(count.min(500));
        Value::Array((start..end).map(|i| st.log.entries[i].json(i)).collect())
    }

    pub fn terminal_of(&self, client: &Client) -> Option<String> {
        lock(&client.terminal).clone()
    }

    /// A transcript may stay bound while the agent runs a child. A shell or
    /// a replacement process at the same address must not receive its input.
    pub fn verify_input(&self, terminal: &str) -> Result<(), String> {
        self.verify(terminal, &self.rpc("terminal.get", json!({"terminal": terminal}))?)
    }

    pub fn verify(&self, terminal: &str, info: &Value) -> Result<(), String> {
        if let Some(s) = self.existing(terminal)
            && same_agent(&lock(&s.st), info)
        {
            Ok(())
        } else {
            Err("The foreground program changed. Check this terminal before sending.".into())
        }
    }

    /// The model and effort the agent has, and what was chosen last in its picker from here.
    pub fn now(&self, terminal: &str) -> (switch::Pair, Option<(switch::Pair, Option<String>)>) {
        let Some(s) = self.existing(terminal) else { return Default::default() };
        let st = lock(&s.st);
        (st.now(), st.picked.clone())
    }

    /// What the picker changed, and the model's full name: the header says it at once, and the
    /// screen is read again. Answers the count of readings it is.
    pub fn switched(&self, terminal: &str, to: Option<(switch::Pair, Option<String>)>) -> u64 {
        let Some(s) = self.existing(terminal) else { return 0 };
        let rev = {
            let mut st = lock(&s.st);
            if let Some((to, called)) = to {
                st.switched(to, called);
                st.count();
                let msg = entries_msg(&st, &[]);
                broadcast(&mut st.subs, &msg);
            }
            st.glance = true;
            st.rev
        };
        self.look_only(terminal, LOOK_AFTER_KEYS);
        rev
    }

    /// The full names of the models in the agent's list.
    pub(crate) fn lists(&self, terminal: &str, names: Vec<String>) {
        if let Some(s) = self.existing(terminal) {
            lock(&s.st).names = names;
        }
    }

    /// Row i of a list the agent itself had open was taken: the same as a switch from here.
    pub fn chosen(&self, terminal: &str, d: &Dialog, i: usize) {
        let (Some(agent), Some(row)) = (self.asked(terminal).0, d.options.get(i)) else { return };
        let of = switch::levels_of(d)
            .or_else(|| lock(&self.existing(terminal)?.st).picking.as_ref().and_then(|p| p.of.clone()));
        let to = match d.picker.selector {
            Some("model") => {
                switch::Pair { model: Some(row.label.clone()), effort: d.picker.effort.as_deref().map(switch::level) }
            }
            Some("effort") => switch::Pair { model: of, effort: Some(switch::level(&row.label)) },
            _ => return,
        };
        let lists = lock(&self.choices);
        let called = lists.get(&switch::key(agent, terminal)).and_then(|c| c.called(to.model.as_deref()));
        drop(lists);
        self.switched(terminal, Some((to, called)));
    }

    /// The agent's own list got an Esc from here: what it had stays.
    pub fn kept(&self, terminal: &str) {
        let Some(s) = self.existing(terminal) else { return };
        if let Some(p) = &mut lock(&s.st).picking {
            p.left = Some(p.id.clone());
        }
    }

    /// The dialog on show, and the id it was sent with.
    pub fn prompted(&self, terminal: &str) -> Option<(String, Box<Dialog>)> {
        lock(&self.existing(terminal)?.st).asked.clone()
    }

    /// Row i of d has its tick, from the keys that went in: under the pane's edge no reading has it.
    pub fn ticked(&self, terminal: &str, d: &Dialog, i: usize) {
        let Some(s) = self.existing(terminal) else { return };
        {
            let mut st = lock(&s.st);
            st.seen.ticked(d, i, true);
            st.glance = true;
        }
        self.kick(&s);
    }

    /// Something couldn't go in: the terminal's next reading shows at once, as it is, until its
    /// input box is there and free.
    pub fn show_screen(&self, terminal: &str) {
        let Some(s) = self.existing(terminal) else { return };
        {
            let mut st = lock(&s.st);
            st.forced = Some(Forced::Asked);
            st.glance = true;
        }
        self.kick(&s);
    }

    /// Where the transcript stands now.
    pub fn mark(&self, terminal: &str) -> Mark {
        let Some(s) = self.existing(terminal) else { return Mark::default() };
        self.pump(&s, false);
        let st = lock(&s.st);
        Mark { path: st.path.clone(), entries: st.log.entries.len() }
    }

    /// Whether the transcript got a message of the person's with this text since then, whitespace aside.
    pub fn said(&self, terminal: &str, text: &str, since: &Mark) -> bool {
        let Some(s) = self.existing(terminal) else { return false };
        self.pump(&s, false);
        let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        let st = lock(&s.st);
        // A conversation that is new since then has nothing older.
        let from = if st.path == since.path { since.entries } else { 0 };
        let new = st.log.entries.iter().skip(from).filter(|e| e.kind == Kind::User);
        new.into_iter().any(|e| bare(&e.text) == bare(text))
    }

    /// Asks a list that is read, or a switch, to close what it opened and leave.
    pub fn stop_picker(&self, terminal: &str) {
        self.hands(terminal).stops.fetch_add(1, Ordering::Relaxed);
    }

    /// Where the client's agent is: its session, its folder and the home folder on its machine.
    fn place(&self, client: &Client) -> (Option<Arc<Session>>, PathBuf, PathBuf) {
        let s = self.client_session(client);
        let (home, cwd) = s.as_ref().map_or((None, String::new()), |s| {
            let st = lock(&s.st);
            (st.home.clone(), st.cwd.clone())
        });
        let home = home.unwrap_or_else(|| self.home.clone());
        let cwd = if cwd.is_empty() { home.clone() } else { PathBuf::from(cwd) };
        (s, cwd, home)
    }

    /// The files whose names fit, or {loading} until the folder has been read once.
    pub fn files(&self, client: &Client, q: &str) -> Value {
        let (s, cwd, _) = self.place(client);
        let core = s.and_then(|s| s.core.clone());
        let key = match &core {
            Some(c) => format!("{}\u{0}{}", c.name(), cwd.display()),
            None => cwd.display().to_string(),
        };
        let known = {
            let mut indexes = lock(&self.indexes);
            let known = indexes.get(&key).cloned();
            if known.is_none() {
                indexes.insert(key.clone(), None);
            }
            known
        };
        let stale = |i: &Arc<files::Index>| i.built.elapsed() > STALE_INDEX;
        if known.as_ref().is_none_or(|i| i.as_ref().is_some_and(stale)) {
            self.reindex_later(&key, &cwd, core);
        }
        match known.flatten() {
            Some(idx) => json!(files::search(&idx.paths, q, 20)),
            None => json!({"loading": true}),
        }
    }

    fn reindex_later(&self, key: &str, cwd: &Path, core: Option<Arc<Core>>) {
        let (Some(hub), key, cwd) = (self.me.upgrade(), key.to_string(), cwd.to_path_buf()) else { return };
        // Mark it fresh first so only one rebuild runs.
        if let Some(Some(i)) = lock(&self.indexes).get_mut(&key) {
            *i = Arc::new(files::Index { paths: i.paths.clone(), built: Instant::now() });
        }
        std::thread::spawn(move || {
            let look: &dyn Look = match &core {
                Some(c) => &**c,
                None => &LOCAL,
            };
            let i = Arc::new(files::Index { paths: look.index(&cwd), built: Instant::now() });
            lock(&hub.indexes).insert(key, Some(i));
        });
    }

    pub fn commands(&self, client: &Client) -> Value {
        let (s, cwd, home) = self.place(client);
        let Some(s) = s else { return Value::Array(files::commands(None, &cwd, &home, &LOCAL)) };
        let agent = lock(&s.st).agent;
        Value::Array(files::commands(agent, &cwd, &home, s.look()))
    }

    pub fn codex_skills(&self, client: &Client) -> Vec<Value> {
        let (Some(s), cwd, home) = self.place(client) else { return Vec::new() };
        {
            let st = lock(&s.st);
            if st.agent != Some(Agent::Codex) || st.closed {
                return Vec::new();
            }
            if let Some(items) = &st.log.codex_skills {
                return items.clone();
            }
        }
        files::codex_skills(&cwd, &home, s.look(), s.core.is_none())
    }
}

/// Claude Code's transcript names its model with the first reply and its effort only when that is
/// changed: until then its screen does, and what that said last stays. `unsaid`: another was chosen
/// since it started.
fn claude_says(log: &mut Log, screen: &str, footer: &Value, unsaid: bool) {
    if let Some(level) = footer["effort"].as_str() {
        log.effort = Some(level.to_owned());
    }
    // It says what Claude Code started with: once a reply has come, that may be long ago.
    let fresh = !unsaid && !log.entries.iter().any(|e| e.kind == Kind::Assistant);
    if (log.model.is_none() || log.effort.is_none())
        && fresh
        && let Some((model, effort)) = screen::opening(screen)
    {
        log.model.get_or_insert(model);
        log.effort = log.effort.take().or(effort);
    }
}

/// The machine of a terminal ("box" of "box/t3").
fn machine(terminal: &str) -> Option<&str> {
    terminal.split_once('/').map(|(machine, _)| machine)
}

/// Whether several of that agent in a folder can only be told apart by what they show. pis on another
/// machine aren't: reading their history scrolls them.
fn told_apart(agent: Option<Agent>, s: &Session) -> bool {
    agent == Some(Agent::Codex) || agent == Some(Agent::Pi) && s.core.is_none()
}

/// The session it was started with.
fn requested(agent: Agent, argv: &Value) -> Option<&str> {
    if agent == Agent::Pi {
        return crate::pi::requested(argv);
    }
    let mut args = argv.as_array()?.iter().filter_map(Value::as_str).skip_while(|a| *a != "resume").skip(1);
    args.next().filter(|id| !id.starts_with('-'))
}

/// Whether the terminal's program has ended; one that was killed has no exit code.
fn finished(info: &Value) -> bool {
    info["state"] == "finished" || !info["exit_code"].is_null()
}

/// What a terminal runs, from terminal.get: the agent, the process to start from (and whether
/// it is the agent's own), and the folder. On Windows the core can't tell the foreground: it
/// says nothing, or names the terminal's own program (the shell). There the agent the view
/// names (`hint`) stands in, and it runs below that process.
fn runs(info: &Value, hint: Option<Agent>, windows: bool) -> (Option<Agent>, Option<(i64, bool)>, String) {
    let told = info["foreground"].is_object();
    let fg = if told { &info["foreground"] } else { info };
    let argv: Vec<&str> =
        fg["argv"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let named = Agent::of(&argv, fg["name"].as_str().unwrap_or(""));
    let there = !info.is_null() && !finished(info);
    let agent = named.or(hint.filter(|_| !told || windows)).filter(|_| there);
    let cwd = fg["cwd"].as_str().or(info["cwd"].as_str()).unwrap_or("").to_string();
    (agent, fg["pid"].as_i64().map(|pid| (pid, told && named.is_some())), cwd)
}

/// Whether the program said, less than WRITTEN_BY ago, that it works.
fn turn_just_began(info: &Value) -> bool {
    let since = info["status_ms"].as_u64().map(|ms| UNIX_EPOCH + Duration::from_millis(ms));
    info["status"]["state"] == "working"
        && since.is_some_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age < WRITTEN_BY))
}

fn same_agent(st: &State, info: &Value) -> bool {
    let (agent, foreground, _) = runs(info, st.hint, cfg!(windows));
    !st.closed && agent.is_some() && agent == st.agent && foreground == st.foreground
}

fn snapshot(terminal: &str, st: &State) -> Value {
    let n = st.log.entries.len();
    let from = n.saturating_sub(FIRST_PAGE);
    let entries: Vec<Value> = (from..n).map(|i| st.log.entries[i].json(i)).collect();
    let (w, b) = st.activity();
    json!({
        "terminal": terminal, "agent": st.agent.map(Agent::key), "session": st.session(),
        "total": n, "entries": entries, "working": w, "blocked": b,
        "prompt": st.prompt, "panel": st.panel, "screen": st.screen, "model": st.log.model, "effort": st.log.effort,
        "usage": st.usage(), "ended": st.ended, "modelRev": st.rev,
    })
}

/// The entries that changed (possibly none, when only the turn, model or usage moved).
fn entries_msg(st: &State, changed: &[usize]) -> Value {
    let entries: Vec<Value> = changed.iter().map(|&i| st.log.entries[i].json(i)).collect();
    let (w, b) = st.activity();
    json!({"ev": "entries", "total": st.log.entries.len(), "entries": entries, "working": w, "blocked": b,
           "model": st.log.model, "effort": st.log.effort, "usage": st.usage(), "screen":st.screen,
           "agent": st.agent.map(Agent::key), "modelRev": st.rev})
}

fn modified_at(p: &Path) -> Option<Instant> {
    let age = std::fs::metadata(p).ok()?.modified().ok()?;
    let age = SystemTime::now().duration_since(age).unwrap_or_default();
    Instant::now().checked_sub(age)
}

#[cfg(test)]
mod bench;
#[cfg(all(test, unix))]
mod life;
#[cfg(all(test, unix))]
mod two_pis;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_or_replaced_agents_do_not_receive_input() {
        let st = State { agent: Some(Agent::Codex), foreground: Some((42, true)), ..State::default() };
        let view = |name: &str, pid| json!({"foreground":{"name":name,"pid":pid,"argv":[name]}});
        assert!(same_agent(&st, &view("codex", 42)));
        assert!(!same_agent(&st, &view("codex", 43)));
        assert!(!same_agent(&st, &view("zsh", 42)));
        assert!(!same_agent(&st, &view("claude", 42)));
        let mut ended = view("codex", 42);
        ended["exit_code"] = json!(0);
        assert!(!same_agent(&st, &ended));
    }

    #[test]
    fn without_a_status_a_turn_works_only_while_something_shows_it() {
        let mut st = State::default();
        st.log.turn_open = true;
        assert_eq!(st.activity(), (false, false));
        st.signal = Some(Instant::now());
        assert_eq!(st.activity(), (true, false));
        st.signal = None;
        st.expect = Some(Instant::now());
        assert_eq!(st.activity(), (true, false), "a message was just sent");
        st.prompt = json!({"q": "Allow?", "options": ["Yes", "No"], "sel": 0});
        assert_eq!(st.activity(), (false, true));
        st.status = json!({"state": "idle"});
        assert_eq!(st.activity(), (false, false));
    }

    /// Bug: every message sent from the chat had its screen read at TICK for 15 s, as long as
    /// LOOK_WHILE_SENDING, however soon terminal.send answered.
    #[test]
    fn a_send_that_answered_cuts_its_close_look_short() {
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), std::env::temp_dir().join("yzc-look"));
        let s = hub.session("t1");
        let until = || s.st.lock().unwrap().look.unwrap();
        hub.look("t1", LOOK_WHILE_SENDING);
        hub.look("t1", LOOK_AFTER_KEYS);
        assert!(until() > Instant::now() + LOOK_AFTER_KEYS, "keys don't cut a send's look short");
        hub.look_only("t1", LOOK_AFTER_KEYS);
        assert!(until() <= Instant::now() + LOOK_AFTER_KEYS);
    }

    #[test]
    fn the_snapshot_and_entries_carry_the_agent_its_model_and_usage() {
        let mut st = State { agent: Some(Agent::Claude), ..Default::default() };
        st.path = Some(PathBuf::from("/h/.claude/projects/x/9f9786ab-91db-4339-a646-b0b8dada8d60.jsonl"));
        st.log.usage = crate::chat::Usage { ctx: Some(35_946), win: Some(200_000) };
        st.log.model = Some("claude-opus-5-5".into());
        let snap = snapshot("t1", &st);
        assert_eq!(snap["model"], "claude-opus-5-5");
        assert_eq!(snap["ended"], false);
        assert_eq!(snap["agent"], "claude");
        assert_eq!(snap["session"], "9f9786ab-91db-4339-a646-b0b8dada8d60");
        let usage = json!({"ctx": 35_946, "win": 200_000});
        assert_eq!(snap["usage"], usage);
        let ev = entries_msg(&st, &[]);
        assert_eq!((ev["ev"].as_str(), ev["agent"].as_str()), (Some("entries"), Some("claude")));
        assert_eq!(ev["usage"], usage);
        assert_eq!(ev["model"], "claude-opus-5-5");
        assert_eq!(ev["entries"], json!([]));
    }

    #[test]
    fn a_line_written_in_pieces_is_read_once_it_ends() {
        let dir = std::env::temp_dir().join(format!("yzc-pieces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("transcript_full.jsonl");
        let user = |t: &str| {
            json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{t}</USER_REQUEST>")})
                .to_string()
                + "\n"
        };
        let first = user("first");
        let second = user("second");
        let mut text = first.as_bytes().to_vec();
        // A line that isn't UTF-8 is passed over; the lines around it are still read.
        text.extend_from_slice(b"\xff\xfe\n");
        text.extend_from_slice(&second.as_bytes()[..10]);
        std::fs::write(&path, &text).unwrap();
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Agy);
            st.path = Some(path.clone());
        }
        hub.pump(&s, true);
        let texts = |s: &Session| s.st.lock().unwrap().log.entries.iter().map(|e| e.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&s), ["first"], "half a line waits");
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(&second.as_bytes()[10..]).unwrap();
        hub.pump(&s, true);
        assert_eq!(texts(&s), ["first", "second"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_transcript_is_read_from_its_last_whole_lines() {
        let dir = std::env::temp_dir().join(format!("yzc-tail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("transcript_full.jsonl");
        let filler = json!({"type": "CONVERSATION_HISTORY", "content": "x".repeat(1 << 20)}).to_string() + "\n";
        let mut text = filler.repeat((MAX_READ as usize >> 20) + 2);
        let user = |t: &str| {
            json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{t}</USER_REQUEST>")})
                .to_string()
                + "\n"
        };
        text.push_str(&user("late"));
        std::fs::write(&path, &text).unwrap();
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Agy);
            st.path = Some(path.clone());
        }
        hub.pump(&s, true);
        {
            let st = s.st.lock().unwrap();
            assert_eq!(st.offset, text.len() as u64);
            assert_eq!(st.log.entries.len(), 1);
            assert_eq!(st.log.entries[0].text, "late");
            assert!(st.partial.is_empty());
        }
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(user("next").as_bytes()).unwrap();
        hub.pump(&s, true);
        assert_eq!(s.st.lock().unwrap().log.entries.len(), 2, "then only what was appended");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yzc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A view on a loopback socket, and the socket's other end (kept open so sends succeed).
    fn view() -> (Arc<Client>, TcpStream) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let out = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        (Client::new(out), l.accept().unwrap().0)
    }

    #[cfg(unix)]
    /// A stand-in for hc in dir that counts the times it was started. With answers it
    /// replies to each request by method (null for others); without, it exits at once.
    fn fake_hc(dir: &Path, answers: &[(&str, Value)]) -> PathBuf {
        let path = dir.join("hc");
        let mut script = String::from("#!/bin/sh\necho >> \"$0.starts\"\n");
        if !answers.is_empty() {
            script.push_str("while IFS= read -r line; do\n  printf '%s\\n' \"$line\" >> \"$0.asked\"\n  id=$(printf '%s' \"$line\" | sed 's/.*\"id\":\\([0-9]*\\).*/\\1/')\n  case $line in\n");
            for (method, result) in answers {
                script.push_str(&format!("    *'\"{method}\"'*) printf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":'\"$id\"',\"result\":{result}}}';;\n"));
            }
            script.push_str(
                "    *) printf '{\"jsonrpc\":\"2.0\",\"id\":%s,\"result\":null}\\n' \"$id\";;\n  esac\ndone\n",
            );
        }
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    fn starts(hc: &Path) -> usize {
        std::fs::read_to_string(hc.with_extension("starts")).map_or(0, |s| s.lines().count())
    }

    #[test]
    fn an_append_longer_than_one_read_is_read_to_its_end() {
        let dir = temp("long-append");
        let path = dir.join("transcript_full.jsonl");
        let user = |t: &str| {
            json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{t}</USER_REQUEST>")})
                .to_string()
                + "\n"
        };
        std::fs::write(&path, user("first")).unwrap();
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Agy);
            st.path = Some(path.clone());
        }
        hub.pump(&s, true);
        let filler =
            json!({"type": "CONVERSATION_HISTORY", "content": "x".repeat(MAX_READ as usize)}).to_string() + "\n";
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all((filler + &user("last")).as_bytes()).unwrap();
        // One write, one event: the one pump that follows reads all of it.
        hub.pump(&s, true);
        let st = s.st.lock().unwrap();
        let texts: Vec<&str> = st.log.entries.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["first", "last"]);
        drop(st);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_screen_read_that_fails_is_not_tried_again_at_once() {
        let dir = temp("read-fails");
        let hc = fake_hc(&dir, &[]);
        let hub = Hub::new(hc.clone(), dir.clone());
        let (client, _peer) = view();
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.subs.push(client);
            st.glance = true;
        }
        hub.kick(&s);
        let stopped = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            !s.st.lock().unwrap().ticking
        });
        // One look (hc connect, tried twice), and with nothing working, no more.
        assert!(stopped, "the screen reader is still going after {} tries", starts(&hc));
        assert_eq!(starts(&hc), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_menu_shows_after_the_terminal_moves_to_a_new_conversation() {
        let dir = temp("rebind");
        let menu = " Allow command?\n\n ❯ 1. Allow once\n   2. Deny\n\n Enter to confirm · Esc to cancel";
        let fg = json!({"foreground": {"argv": ["claude"], "name": "2.1.339", "pid": 4242, "cwd": "/tmp"}});
        let hc = fake_hc(&dir, &[("terminal.get", fg), ("terminal.read", json!({"text": menu}))]);
        let hub = Hub::new(hc, dir.clone());
        let (client, _peer) = view();
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Claude);
            st.path = Some(dir.join("before-clear.jsonl"));
            st.subs.push(client);
        }
        // /clear: the new conversation has no transcript yet.
        hub.bind(&s);
        let shown = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            !s.st.lock().unwrap().prompt.is_null()
        });
        assert!(shown, "the menu on the screen never reached the view");
        assert_eq!(
            s.st.lock().unwrap().prompt["options"],
            json!([{"label": "Allow once", "n": 1}, {"label": "Deny", "n": 2}])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A session on a terminal that shows `screen`, and what its hc was asked with "method".
    #[cfg(unix)]
    fn showing(what: &str, agent: Agent, screen: &str) -> (Arc<Hub>, Arc<Session>, impl Fn(&str) -> Vec<Value>) {
        let dir = temp(what);
        let fg = json!({"foreground": {"argv": [agent.key()], "name": agent.key(), "pid": 4242, "cwd": "/tmp"}});
        let hc = fake_hc(&dir, &[("terminal.get", fg), ("terminal.read", json!({"text": screen}))]);
        let asked = hc.with_extension("asked");
        let hub = Hub::new(hc, dir);
        let s = hub.session("t1");
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(agent);
            st.foreground = Some((4242, true));
            st.subs.push(view().0);
        }
        (hub, s, move |method| {
            let lines = std::fs::read_to_string(&asked).unwrap_or_default();
            let all = lines.lines().map(|l| serde_json::from_str::<Value>(l).unwrap());
            all.filter(|v| v["method"] == method).map(|v| v["params"].clone()).collect()
        })
    }

    /// Nothing a CLI waits on goes unseen: rows no grammar reads show as they are, but not the
    /// frame a program draws for a moment while it starts.
    #[cfg(unix)]
    #[test]
    fn a_screen_nothing_reads_shows_once_it_stays_or_the_agent_is_blocked() {
        let odd = "────────────────\n Pick a thing\n\n   [a]  [b]";
        let (hub, s, asked) = showing("odd", Agent::Claude, odd);
        s.st.lock().unwrap().glance = true;
        hub.kick(&s);
        let shown = || s.st.lock().unwrap().panel["lines"].to_string();
        assert!((0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            shown().contains("[a]  [b]")
        }));
        assert!(asked("terminal.read").len() >= 2, "seen twice before it shows");

        let idle = "● Done\n────────────────\n❯ \n────────────────\n  ? for shortcuts";
        let live = |s, blocked| screen::live(Some(Agent::Claude), s, &Waiting::default(), blocked).1;
        assert!(live(idle, false).is_null() && live(idle, true).is_null(), "its input box is free");
        assert_eq!(live("● Done\n  odd", true)["lines"], json!(["● Done", "  odd"]));
    }

    #[test]
    fn a_folder_watched_for_a_view_that_left_is_let_go() {
        let dir = temp("leak");
        let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.clone());
        hub.watches.store(true, Ordering::Relaxed);
        let (client, _peer) = view();
        hub.watch(&client, "t1", None, &Value::Null);
        let s = hub.existing("t1").unwrap();
        s.st.lock().unwrap().path = Some(dir.join("t.jsonl"));
        // The view leaves while the screen reader sleeps; awake, it looks for the folder again.
        hub.unwatch(&client);
        hub.retry_watch(&s);
        assert!(hub.watched.lock().unwrap().is_empty(), "a folder stays watched for nobody");
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// Bug: on Windows the watcher's paths and the watched ones differ in case and in
    /// `\\?\`, so a transcript's change was never seen.
    #[test]
    fn changed_paths_match_as_the_os_compares_them() {
        let side = [PathBuf::from(r"C:\Users\me\.claude\sessions\4242.json")];
        let files = || side.iter().map(PathBuf::as_path);
        let dir = PathBuf::from(r"C:\Users\me\proj");
        let event = |p: &str| vec![PathBuf::from(p)];
        assert_eq!(hits(Some(&dir), files(), &event(r"\\?\C:\users\ME\proj\t.jsonl")), (true, false));
        assert_eq!(
            hits(Some(Path::new(r"\\?\C:\Users\me\proj")), files(), &event(r"C:\users\me\proj\t.jsonl")),
            (true, false)
        );
        assert_eq!(hits(Some(&dir), files(), &event("C:/Users/me/proj/t.jsonl")), (true, false));
        assert_eq!(
            hits(Some(&dir), files(), &event(r"C:\Users\me\project\t.jsonl")),
            (false, false),
            "a sibling folder"
        );
        assert_eq!(hits(None, files(), &event(r"\\?\c:\users\me\.claude\sessions\4242.json")), (false, true));
        assert_eq!(hits(None, files(), &event(r"C:\Users\me\.claude\sessions\42.json")), (false, false));
        // Elsewhere a path's case is its own.
        assert_eq!(hits(Some(Path::new("/home/me/proj")), files(), &event("/home/me/Proj/t.jsonl")), (false, false));
        assert_eq!(hits(Some(Path::new("/home/me/proj")), files(), &event("/home/me/proj/t.jsonl")), (true, false));
        assert_eq!(
            hits(Some(Path::new("/home/me/proj/t.jsonl")), files(), &event("/home/me/proj")),
            (true, false),
            "the folder itself"
        );
    }

    /// Bug: a sessions file that wasn't made yet (Claude starting) couldn't be watched, so
    /// nothing bound the chat once it was written.
    #[cfg(unix)]
    #[test]
    fn a_side_file_made_after_it_is_watched_binds_again() {
        let dir = temp("side-later");
        let sessions = dir.join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        let hc = fake_hc(&dir, &[]);
        let hub = Hub::new(hc.clone(), dir.clone());
        hub.watches.store(true, Ordering::Relaxed);
        let s = hub.session("t1");
        let file = sessions.join("4242.json");
        hub.set_side(&s, vec![file.clone()]);
        assert_eq!(s.st.lock().unwrap().side.len(), 1, "watched before it exists");
        // FSEvents can report what happened just before a watch began: let that pass.
        std::thread::sleep(Duration::from_millis(300));
        let before = starts(&hc);
        std::fs::write(&file, r#"{"sessionId":"x"}"#).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while starts(&hc) == before && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(starts(&hc) > before, "its making binds again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    mod props {
        use super::*;
        use crate::chat::Usage;
        use proptest::prelude::*;

        const SAY: [&str; 6] = ["hi", "你好，世界", "emoji 🙂👍", "a\nb", "全形ＡＢＣ", "e\u{301}"];

        /// A line of one of the kinds an agent writes, saying say; or one that isn't JSON or UTF-8.
        fn line(agent: Agent, kind: u8, say: &str, n: u8) -> Vec<u8> {
            let id = format!("c{}", n % 3);
            let v = match (agent, kind % 6) {
                (_, 5) => return if n.is_multiple_of(2) { b"not json".to_vec() } else { vec![0xff, b'{', 0xe4, 0xbd] },
                (Agent::Agy, 0) => {
                    json!({"type": "USER_INPUT", "created_at": "2026-12-08T10:00:00Z", "content": format!("<USER_REQUEST>{say}</USER_REQUEST>")})
                }
                (Agent::Agy, 1) => {
                    json!({"type": "PLANNER_RESPONSE", "thinking": say, "model": say, "input_tokens": n, "tool_calls": [{"name": "run_command", "args": {"CommandLine": say}}]})
                }
                (Agent::Agy, 2) => json!({"type": "RUN_COMMAND", "source": "MODEL", "status": "DONE", "content": say}),
                (Agent::Agy, 3) => json!({"type": "PLANNER_RESPONSE", "content": say}),
                (Agent::Agy, _) => {
                    json!({"type": "ERROR_MESSAGE", "error": format!("{say}\nRetries remaining: {}", n % 2)})
                }
                (Agent::Claude, 0) => {
                    json!({"type": "user", "message": {"role": "user", "content": say}, "timestamp": "t"})
                }
                (Agent::Claude, 1) => {
                    json!({"type": "assistant", "message": {"model": say, "content": [{"type": "thinking", "thinking": say}], "usage": {"input_tokens": n}}})
                }
                (Agent::Claude, 2) => {
                    json!({"type": "assistant", "message": {"model": "m", "content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": say}}]}})
                }
                (Agent::Claude, 3) => {
                    json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": say}]}})
                }
                (Agent::Claude, _) => {
                    json!({"type": "assistant", "message": {"model": "m", "content": [{"type": "text", "text": say}], "stop_reason": "end_turn"}})
                }
                (Agent::Codex, 0) => {
                    json!({"type": "event_msg", "payload": {"type": "task_started", "model_context_window": n}})
                }
                (Agent::Codex, 1) => {
                    json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": say}]}})
                }
                (Agent::Codex, 2) => {
                    json!({"type": "response_item", "payload": {"type": "function_call", "call_id": id, "name": "shell", "arguments": json!({"cmd": say}).to_string()}})
                }
                (Agent::Codex, 3) => {
                    json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": id, "output": say}})
                }
                (Agent::Codex, _) => {
                    json!({"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": say}]}})
                }
                (Agent::Pi, 0) => json!({"type": "message", "message": {"role": "user", "content": say}}),
                (Agent::Pi, 1) => {
                    json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "thinking", "thinking": say}], "usage": {"input": n}}})
                }
                (Agent::Pi, 2) => {
                    json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "toolCall", "id": id, "name": "bash", "arguments": {"command": say}}], "stopReason": "toolUse"}})
                }
                (Agent::Pi, 3) => {
                    json!({"type": "message", "message": {"role": "toolResult", "toolCallId": id, "content": [{"type": "text", "text": say}]}})
                }
                (Agent::Pi, _) => json!({"type": "model_change", "modelId": say}),
            };
            v.to_string().into_bytes()
        }

        /// What a view gets from a log: every entry, the usage, whether a turn is open.
        fn seen(log: &Log) -> (Vec<Value>, Usage, bool) {
            let entries = log.entries.iter().enumerate().map(|(i, e)| e.json(i)).collect();
            (entries, log.usage.clone(), log.turn_open)
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(1024))]

            /// A transcript written in pieces cut anywhere (inside a line, inside a character),
            /// read after some of the pieces, reads as the whole of it read at once: no line
            /// lost, none read twice.
            #[test]
            fn a_transcript_read_in_pieces_reads_as_a_whole(
                agent in 0usize..4,
                lines in prop::collection::vec((any::<u8>(), 0usize..SAY.len(), any::<u8>()), 1..24),
                cuts in prop::collection::vec((any::<prop::sample::Index>(), any::<bool>()), 0..10),
            ) {
                let agent = [Agent::Agy, Agent::Claude, Agent::Codex, Agent::Pi][agent];
                let data: Vec<u8> = lines.iter().flat_map(|&(k, s, n)| [line(agent, k, SAY[s], n), vec![b'\n']].concat()).collect();
                let mut whole = Log::default();
                let mut ch = Vec::new();
                for l in data.split(|&b| b == b'\n').filter_map(|l| std::str::from_utf8(l).ok()) {
                    agent.feed(&mut whole, l, "/h", &mut ch);
                }

                let dir = temp("pieces");
                let path = dir.join("t.jsonl");
                std::fs::write(&path, "").unwrap();
                let hub = Hub::new(PathBuf::from("/nonexistent/hc"), PathBuf::from("/h"));
                let s = hub.session("t1");
                {
                    let mut st = s.st.lock().unwrap();
                    st.agent = Some(agent);
                    st.path = Some(path.clone());
                }
                let mut at: Vec<(usize, bool)> = cuts.iter().map(|(i, p)| (i.index(data.len() + 1), *p)).collect();
                at.sort_unstable();
                at.push((data.len(), true));
                let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                let mut from = 0;
                for (to, read) in at {
                    f.write_all(&data[from..to]).unwrap();
                    from = to;
                    if read {
                        hub.pump(&s, true);
                    }
                }
                let st = s.st.lock().unwrap();
                prop_assert_eq!(seen(&st.log), seen(&whole));
                prop_assert!(st.partial.is_empty());
                drop(st);
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }
}

/// Property tests: each guards a bug the hub once had. A chat view is a loopback
/// connection whose far end the test reads; herdr-core is a script that answers
/// terminal.get with what the test says the terminal runs.
#[cfg(all(test, unix))]
pub(crate) mod props {
    use super::*;
    use proptest::prelude::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicUsize;

    static CASE: AtomicUsize = AtomicUsize::new(0);

    /// A folder for one case, removed when the case ends.
    pub(crate) struct Scratch(pub(crate) PathBuf);

    impl Scratch {
        pub(crate) fn new(what: &str) -> Scratch {
            let n = CASE.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("yzc-{what}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A chat view: the hub's end of a loopback connection, and ours. It is not on
    /// screen, so nothing starts reading the (absent) terminal.
    pub(crate) fn viewer() -> (Arc<Client>, BufReader<TcpStream>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let ours = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let theirs = l.accept().unwrap().0;
        // As the server's own connections are: a mark right after a snapshot isn't held for an ACK.
        theirs.set_nodelay(true).unwrap();
        let client = Client::new(theirs);
        client.visible.store(false, Ordering::Relaxed);
        (client, BufReader::new(ours))
    }

    /// What the view was sent since it last looked.
    pub(crate) fn received(s: &Session, from: &mut BufReader<TcpStream>) -> Vec<Value> {
        broadcast(&mut s.st.lock().unwrap().subs, &json!({"ev": "mark"}));
        let mut got = Vec::new();
        loop {
            let mut line = String::new();
            from.read_line(&mut line).unwrap();
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["ev"] == "mark" {
                return got;
            }
            got.push(v);
        }
    }

    /// A terminal "t1" with an agent's picker in it: tests/tui.pl, which says what `set` can be.
    #[cfg(unix)]
    pub(crate) fn tui(dir: &Path, set: &str) -> Arc<Hub> {
        let hc = dir.join("hc");
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tui.pl"), &hc).unwrap();
        std::fs::set_permissions(&hc, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        std::fs::write(dir.join("hc.set"), set).unwrap();
        let hub = Hub::new(hc, dir.to_path_buf());
        let s = hub.session("t1");
        let mut st = s.st.lock().unwrap();
        st.agent = Agent::from_program(set.split_whitespace().next().unwrap().trim_start_matches("agent="));
        st.foreground = Some((4242, true));
        drop(st);
        hub
    }

    /// A view of it on screen.
    pub(crate) fn watching(s: &Session) -> BufReader<TcpStream> {
        let (client, from) = viewer();
        client.visible.store(true, Ordering::Relaxed);
        *client.terminal.lock().unwrap() = Some(s.terminal.clone());
        s.st.lock().unwrap().subs.push(client);
        from
    }

    /// The next prompt the view is sent whose row `sel` is under the cursor, and how long it took.
    #[cfg(unix)]
    pub(crate) fn highlights(from: &mut BufReader<TcpStream>, sel: u64) -> Duration {
        let t = Instant::now();
        loop {
            let mut line = String::new();
            from.read_line(&mut line).unwrap();
            if serde_json::from_str::<Value>(&line).unwrap()["prompt"]["sel"] == sel {
                return t.elapsed();
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn keys_wake_the_screen_reader_from_a_long_wait() {
        let dir = Scratch::new("wake");
        let hub = tui(&dir.0, "agent=claude");
        let s = hub.existing("t1").unwrap();
        let mut from = watching(&s);
        let key = |k: &str| {
            let prompt = s.st.lock().unwrap().prompt.clone();
            crate::press(&hub, "t1", &json!({"op": "keys", "keys": [k], "prompt": prompt})).unwrap()
        };
        key("alt+p");
        highlights(&mut from, 4);
        // The menu waits, and nobody has touched it for a while: read at TICK_WAITING.
        let ends = Instant::now() + Duration::from_secs(5);
        while Instant::now() < ends {
            {
                let mut st = s.st.lock().unwrap();
                (st.look, st.hurry) = (None, None);
            }
            std::thread::sleep(Duration::from_millis(20));
            if s.st.lock().unwrap().since.is_some_and(|t| t.elapsed() > Duration::from_millis(150)) {
                break;
            }
        }
        key("up");
        let took = highlights(&mut from, 3);
        assert!(took < Duration::from_millis(300), "{took:?}");
        // Closed, with nothing at work: it is read now and then, for a menu opened in the terminal;
        // not at all once no view shows it.
        key("esc");
        let ends = Instant::now() + Duration::from_secs(10);
        while s.st.lock().unwrap().busy() && Instant::now() < ends {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(s.st.lock().unwrap().pace(false), TICK_IDLE);
        hub.rpc("terminal.keys", json!({"terminal": "t1", "keys": ["alt+p"]})).unwrap();
        highlights(&mut from, 4);
        hub.rpc("terminal.keys", json!({"terminal": "t1", "keys": ["esc"]})).unwrap();
        s.st.lock().unwrap().subs[0].visible.store(false, Ordering::Relaxed);
        let ends = Instant::now() + Duration::from_secs(10);
        while s.st.lock().unwrap().ticking && Instant::now() < ends {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!s.st.lock().unwrap().ticking);
    }

    /// An "hc" that answers every request with the JSON in answer beside it.
    pub(super) fn fake_hc(dir: &Path) -> PathBuf {
        let script = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$(cat 'ANSWER')"
done
"#;
        let bin = dir.join("hc");
        std::fs::write(&bin, script.replace("ANSWER", &dir.join("answer").to_string_lossy())).unwrap();
        std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        bin
    }

    #[test]
    fn finishing_a_turn_during_a_rebind_notifies_the_original_pane_once() {
        let dir = Scratch::new("rebind-done");
        let hub = Hub::new(fake_hc(&dir.0), dir.0.clone());
        let s = hub.session("t2");
        let (client, mut from) = viewer();
        {
            let mut st = s.st.lock().unwrap();
            st.agent = Some(Agent::Codex);
            st.status = json!({"state":"working"});
            st.subs.push(client);
        }
        let info = json!({"status":{"state":"done"}, "cwd":dir.0,
            "foreground":{"name":"codex","argv":["codex"],"pid":4_000_003,"cwd":dir.0}});
        std::fs::write(dir.0.join("answer"), info.to_string()).unwrap();
        hub.bind(&s);
        hub.on_event("t2", "status", &info["status"]);
        assert_eq!(received(&s, &mut from), [json!({"ev":"state","working":false,"blocked":false})]);
    }

    #[test]
    fn a_quick_reply_without_a_status_or_spinner_still_clears_thinking() {
        let dir = Scratch::new("no-spinner");
        let hub = Hub::new(dir.0.join("missing"), dir.0.clone());
        let s = hub.session("t1");
        let (client, mut from) = viewer();
        client.visible.store(true, Ordering::Relaxed);
        {
            let mut st = s.st.lock().unwrap();
            st.subs.push(client);
            st.ticking = true;
            st.expect = Some(Instant::now() - SIGNAL - Duration::from_millis(1));
        }
        hub.tick(&s);
        let events = received(&s, &mut from);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["working"], false);
    }

    /// What a terminal can run in the foreground.
    #[derive(Clone, Copy, Debug)]
    enum Runs {
        /// Claude Code in one of two conversations (/clear, /resume switch them).
        Claude(usize),
        Pi,
        /// A command the agent started, for a moment.
        Command,
        /// The agent quit; the shell is back.
        Quit,
        /// The terminal's own program ended.
        Exited,
    }

    const CONVERSATIONS: [&str; 2] = ["0f6c1e7a-1111-4111-8111-000000000001", "0f6c1e7a-2222-4222-8222-000000000002"];
    const PI_SESSION: &str = "0f6c1e7a-3333-4333-8333-000000000003";
    fn runs() -> impl Strategy<Value = Runs> {
        let gone = prop_oneof![Just(Runs::Quit), Just(Runs::Exited)];
        prop_oneof![(0..2usize).prop_map(Runs::Claude), Just(Runs::Pi), Just(Runs::Command), gone]
    }

    /// An age, kept clear of SIGNAL so the clock can't tip a case.
    fn age() -> impl Strategy<Value = Option<Duration>> {
        prop::option::of(prop_oneof![0..5_000u64, 7_000..60_000u64].prop_map(Duration::from_millis))
    }

    proptest! {
        // Each case starts a stand-in hc and binds up to eight times.
        #![proptest_config(ProptestConfig::with_cases(24))]

        /// Bugs: after /clear, /resume or another agent, the view kept the old conversation's
        /// status, menu, panel and footer; and binding the same conversation again sent the
        /// whole snapshot again. A new conversation comes with none of the old screen; the
        /// same one sends nothing. Nor did a chat say that its agent had quit: it went on reading
        /// the shell's screen as the agent's. The conversation stays then, and nothing else.
        #[test]
        fn a_new_conversation_starts_clean_and_the_same_one_sends_nothing(steps in prop::collection::vec(runs(), 1..8)) {
            let dir = Scratch::new("bind");
            let home = &dir.0;
            let cwd = home.join("proj");
            std::fs::create_dir_all(&cwd).unwrap();
            let cwd = cwd.to_string_lossy().into_owned();
            for (c, id) in CONVERSATIONS.iter().enumerate() {
                let p = home.join(".claude/projects/p");
                std::fs::create_dir_all(&p).unwrap();
                let line = json!({"type": "user", "timestamp": "2026-12-08T10:00:00Z", "message": {"content": format!("conversation {c}")}});
                std::fs::write(p.join(format!("{id}.jsonl")), line.to_string() + "\n").unwrap();
            }
            let pi = home.join(".pi/agent/sessions").join(crate::pi::folder(&cwd));
            std::fs::create_dir_all(&pi).unwrap();
            std::fs::write(pi.join(format!("2026-01-01T00-00-00-000Z_{PI_SESSION}.jsonl")), json!({"type": "session", "cwd": cwd}).to_string() + "\n").unwrap();
            std::fs::create_dir_all(home.join(".claude/sessions")).unwrap();

            let hub = Hub::new(fake_hc(home), home.clone());
            let s = hub.session("t1");
            let (client, mut from) = viewer();
            s.st.lock().unwrap().subs.push(client);
            let mut bound: Option<(&str, &str)> = None;
            let mut ended = false;
            // Both are there for as long as the test: whether an agent quit goes by its process.
            let claude_pid = i64::from(std::os::unix::process::parent_id());
            for r in steps {
                if !ended {
                    // What the screen showed for whatever ran before.
                    let mut st = s.st.lock().unwrap();
                    st.spinning = true;
                    st.prompt = json!({"q": "Allow?", "options": ["Yes", "No"], "sel": 0});
                    st.panel = json!({"lines": ["Usage"], "hint": "esc close"});
                    st.screen = json!({"ctxPct": 12.0});
                }
                let fg = |argv: &[&str], name: &str, pid: i64| json!({"argv": argv, "name": name, "cwd": cwd, "pid": pid});
                let answer = match r {
                    Runs::Claude(c) => {
                        std::fs::write(crate::claude::session_file(claude_pid, home), json!({"sessionId": CONVERSATIONS[c]}).to_string()).unwrap();
                        json!({"cwd": cwd, "foreground": fg(&["claude"], "2.1.0", claude_pid)})
                    }
                    Runs::Pi => json!({"cwd": cwd, "foreground": fg(&["pi"], "node", std::process::id() as i64)}),
                    Runs::Command => json!({"cwd": cwd, "foreground": fg(&["git", "status"], "git", 4_000_002)}),
                    Runs::Quit => json!({"cwd": cwd, "pid": 4_000_003, "foreground": fg(&["-zsh"], "zsh", 4_000_003)}),
                    Runs::Exited => json!({"cwd": cwd, "foreground": fg(&["-zsh"], "zsh", 4_000_003), "exit_code": 0}),
                };
                std::fs::write(home.join("answer"), answer.to_string()).unwrap();
                hub.bind(&s);
                let want = match r {
                    Runs::Claude(c) => Some(("claude", CONVERSATIONS[c])),
                    Runs::Pi => Some(("pi", PI_SESSION)),
                    _ => bound,
                };
                let quits = matches!(r, Runs::Quit | Runs::Exited) && bound.is_some();
                let back = ended && matches!(r, Runs::Claude(_) | Runs::Pi);
                let got = received(&s, &mut from);
                if quits && !ended {
                    let last = got.last().unwrap();
                    prop_assert_eq!((&last["ev"], &last["ended"], &last["working"]), (&json!("live"), &json!(true), &json!(false)));
                    for k in ["prompt", "panel", "screen"] {
                        prop_assert_eq!(&last[k], &Value::Null, "{} after {:?} on {:?}", k, r, bound);
                    }
                    let st = s.st.lock().unwrap();
                    prop_assert!(!st.reading() && st.session().as_deref() == bound.map(|b| b.1));
                } else if want == bound && !back {
                    prop_assert!(got.is_empty(), "{:?} on {:?} sent {:?}", r, bound, got);
                } else {
                    prop_assert_eq!(got.len(), 1, "{:?} on {:?} sent {:?}", r, bound, got);
                    prop_assert_eq!(&got[0]["ev"], "snapshot");
                    let state = &got[0]["state"];
                    prop_assert_eq!(state["agent"].as_str(), want.map(|w| w.0));
                    prop_assert_eq!(state["session"].as_str(), want.map(|w| w.1));
                    prop_assert_eq!(&state["ended"], &json!(false));
                    for k in ["prompt", "panel", "screen"] {
                        prop_assert_eq!(&state[k], &Value::Null, "{} after {:?} on {:?}", k, r, bound);
                    }
                    prop_assert!(!s.st.lock().unwrap().spinning, "spinning after {:?} on {:?}", r, bound);
                    let texts: Vec<&str> = state["entries"].as_array().unwrap().iter().filter_map(|e| e["t"].as_str()).collect();
                    let said = match r { Runs::Claude(c) => vec![format!("conversation {c}")], _ => vec![] };
                    prop_assert_eq!(texts, said);
                }
                (bound, ended) = (want, quits || ended && !back);
            }
        }
    }

    proptest! {
        // Each case watches a folder for real, which takes the OS most of a second.
        #![proptest_config(ProptestConfig::with_cases(4))]

        /// Bug: the OS reports a transcript by its real path (/private/tmp/…); its folder was
        /// watched by the path it was reached through (/tmp/…), so nothing written was read.
        #[test]
        fn a_transcript_reached_through_links_is_followed(depth in 1..4usize, name in "[a-z]{1,8}", text in "[a-z]{1,12}") {
            let dir = Scratch::new("link");
            let mut via = dir.0.join("real").join(&name);
            std::fs::create_dir_all(&via).unwrap();
            for i in 0..depth {
                let link = dir.0.join(format!("link{i}"));
                std::os::unix::fs::symlink(&via, &link).unwrap();
                via = link;
            }
            let transcript = via.join("t.jsonl");
            std::fs::write(&transcript, "").unwrap();
            let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.0.clone());
            hub.watches.store(true, Ordering::Relaxed);
            let s = hub.session("t1");
            let (client, mut from) = viewer();
            let watching = hub.watch_dir(&transcript);
            {
                let mut st = s.st.lock().unwrap();
                st.agent = Some(Agent::Claude);
                st.path = Some(transcript.clone());
                st.watching = watching;
                st.subs.push(client);
            }
            let line = json!({"type": "user", "timestamp": "2026-12-08T10:00:00Z", "message": {"content": text}});
            std::fs::OpenOptions::new().append(true).open(&transcript).unwrap().write_all(format!("{line}\n").as_bytes()).unwrap();
            hub.on_files(&[std::fs::canonicalize(&transcript).unwrap()]);
            let got = received(&s, &mut from);
            let texts: Vec<&str> =
                got.iter().flat_map(|m| m["entries"].as_array().into_iter().flatten()).filter_map(|e| e["t"].as_str()).collect();
            prop_assert_eq!(texts, vec![text.as_str()]);
        }
    }

    proptest! {
        /// Bug: with no status from the program, an open turn counted as working until the
        /// transcript closed it, which some never do. It works while the screen or the
        /// transcript shows it, or just after a message was sent; a menu means it waits on
        /// you. The program's own word, when it gives one, decides.
        #[test]
        fn without_a_status_a_turn_works_only_while_something_shows_it(
            open in any::<bool>(),
            signal in age(),
            expect in age(),
            menu in any::<bool>(),
            word in prop::option::of(prop::sample::select(&["working", "blocked", "idle", "done"][..])),
        ) {
            let now = Instant::now();
            let mut st = State::default();
            st.log.turn_open = open;
            st.signal = signal.map(|a| now.checked_sub(a).unwrap());
            st.expect = expect.map(|a| now.checked_sub(a).unwrap());
            if menu {
                st.prompt = json!({"q": "Allow?", "options": ["Yes", "No"], "sel": 0});
            }
            if let Some(w) = word {
                st.status = json!({"state": w});
            }
            let recent = |a: Option<Duration>| a.is_some_and(|a| a < SIGNAL);
            let want = match word {
                Some(w) => (w == "working", w == "blocked"),
                None => (!menu && (open && recent(signal) || recent(expect)), menu),
            };
            let snap = snapshot("t1", &st);
            prop_assert_eq!((snap["working"].as_bool(), snap["blocked"].as_bool()), (Some(want.0), Some(want.1)));
        }
    }
}

/// Agents this computer's files don't have: on another machine, or where herdr-core
/// can't tell what a terminal runs (Windows).
#[cfg(all(test, unix))]
mod elsewhere {
    use super::props::{Scratch, fake_hc, received, viewer};
    use super::*;

    fn put(path: &Path, lines: &[Value]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
    }

    fn said(text: &str) -> Value {
        json!({"type": "user", "timestamp": "2026-12-08T10:00:00Z", "message": {"content": text}})
    }

    /// The texts of the entries in what a view was sent.
    fn texts(got: &[Value]) -> Vec<String> {
        got.iter()
            .flat_map(|m| m["entries"].as_array().or(m["state"]["entries"].as_array()).into_iter().flatten())
            .filter_map(|e| e["t"].as_str().map(str::to_string))
            .collect()
    }

    /// Bug: an agent in a Space on another machine (terminal "box/t1") was looked for in
    /// this computer's files, so its chat stayed empty. It is found and read on its machine.
    #[test]
    fn an_agent_on_another_machine_is_read_there() {
        let dir = Scratch::new("there");
        let (here, there) = (dir.0.join("here"), dir.0.join("there"));
        let cwd = there.join("proj");
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        let sid = "0f6c1e7a-4444-4444-8444-000000000004";
        let transcript = there.join(".claude/projects/p").join(format!("{sid}.jsonl"));
        put(&transcript, &[said("hello there")]);
        let pid = 4_000_010;
        std::fs::create_dir_all(there.join(".claude/sessions")).unwrap();
        std::fs::write(crate::claude::session_file(pid, &there), json!({"sessionId": sid}).to_string()).unwrap();
        let fg = json!({"argv": ["claude"], "name": "2.1.0", "cwd": cwd, "pid": pid});
        std::fs::write(dir.0.join("answer"), json!({"cwd": cwd, "foreground": fg}).to_string()).unwrap();

        let hub = Hub::new(fake_hc(&dir.0), here);
        hub.cores.lock().unwrap().insert(Some("box".into()), Arc::new(crate::host::tests::machine_here("box", &there)));
        assert!(hub.session("t1").core.is_none(), "this computer's own terminal");
        let wsl = Hub::with(hc::Bin::at(PathBuf::from("/nonexistent/hc")), dir.0.clone(), true);
        assert!(wsl.session("t1").core.as_ref().is_some_and(|c| c.name().is_empty()), "herdr-core's own machine (WSL)");
        let s = hub.session("box/t1");
        assert!(s.core.is_some());
        let (client, mut from) = viewer();
        s.st.lock().unwrap().subs.push(client);
        hub.bind(&s);
        let got = received(&s, &mut from);
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0]["state"]["agent"], "claude");
        assert_eq!(texts(&got), ["hello there"]);
        // It gains a line there; the next read sends it.
        put(&transcript, &[said("and more")]);
        hub.pump(&s, false);
        assert_eq!(texts(&received(&s, &mut from)), ["and more"]);
        // /clear there: the sessions file names another conversation, and the poll binds again.
        let next = "0f6c1e7a-5555-4555-8555-000000000005";
        put(&there.join(".claude/projects/p").join(format!("{next}.jsonl")), &[said("a new one")]);
        std::thread::sleep(Duration::from_millis(1100));
        std::fs::write(crate::claude::session_file(pid, &there), json!({"sessionId": next}).to_string()).unwrap();
        assert!(hub.side_moved(&s));
        hub.bind(&s);
        assert_eq!(texts(&received(&s, &mut from)), ["a new one"]);
        s.st.lock().unwrap().closed = true;
    }

    /// Bug: on Windows herdr-core can't tell what runs in a terminal's foreground, so no
    /// agent was ever found. The program the view names stands in while the terminal
    /// runs; without a sessions file, Claude's newest transcript for the folder since the
    /// terminal was made is the one.
    #[test]
    fn the_program_the_view_names_stands_in_for_an_unknown_foreground() {
        let dir = Scratch::new("hint");
        let home = dir.0.clone();
        let transcript = home.join(".claude/projects/C--work-proj/abc.jsonl");
        put(&transcript, &[said("from windows")]);
        let made = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64 - 60_000;
        let info = |exited: bool| {
            let mut v = json!({"cwd": r"C:\work\proj", "argv": [r"C:\Program Files\PowerShell\7\pwsh.exe"],
                               "pid": 2_000_000_043, "created_ms": made, "foreground": null});
            if exited {
                v["exit_code"] = json!(0);
            }
            std::fs::write(home.join("answer"), v.to_string()).unwrap();
        };
        info(false);
        let hub = Hub::new(fake_hc(&home), home.clone());
        let s = hub.session("t1");
        hub.bind(&s);
        assert_eq!(s.st.lock().unwrap().path, None, "nothing names an agent");
        s.st.lock().unwrap().hint = Some(Agent::Claude);
        hub.bind(&s);
        assert_eq!(s.st.lock().unwrap().path, Some(transcript));
        info(true);
        hub.bind(&s);
        assert!(s.st.lock().unwrap().ended, "the terminal's program ended");
    }

    /// Bug: herdr-core on Windows names the terminal's own shell as its foreground. That
    /// counted as the agent's own process, so a Claude started from the shell had no
    /// sessions file under that pid, read as "starting", and the view stayed empty.
    #[test]
    fn on_windows_a_shell_named_as_the_foreground_is_what_the_agent_runs_below() {
        let shell = json!({"argv": [r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\pwsh.exe", "-NoExit"],
                           "name": "pwsh.exe", "pid": 38672, "cwd": r"F:\Games"});
        let info = json!({"pid": 38672, "cwd": r"F:\Games", "argv": shell["argv"], "foreground": shell});
        let cwd = r"F:\Games".to_string();
        assert_eq!(runs(&info, Some(Agent::Claude), true), (Some(Agent::Claude), Some((38672, false)), cwd.clone()));
        assert_eq!(
            runs(&info, Some(Agent::Claude), false).0,
            None,
            "elsewhere the foreground the core names is what runs"
        );
        let older = json!({"pid": 38672, "cwd": r"F:\Games", "argv": shell["argv"], "foreground": null});
        assert_eq!(runs(&older, Some(Agent::Claude), false), (Some(Agent::Claude), Some((38672, false)), cwd.clone()));
        let claude = json!({"pid": 38672, "cwd": r"F:\Games",
                            "foreground": {"argv": [r"C:\Users\me\.local\bin\claude.exe"], "name": "claude.exe", "pid": 31932}});
        assert_eq!(runs(&claude, None, true), (Some(Agent::Claude), Some((31932, true)), cwd));
        let mut ended = info.clone();
        ended["exit_code"] = json!(0);
        assert_eq!(runs(&ended, Some(Agent::Claude), true).0, None, "the terminal's program ended");
    }
}
