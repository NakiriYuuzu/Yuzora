//! Two pis, or two Codexes, in one folder: which session is whose, and that finding out doesn't hold
//! up the pi.

use super::props::Scratch;
use super::*;

/// A pi "t1" beside another in its folder: what its hc answers, and the two's sessions.
struct TwoPis {
    dir: Scratch,
    hub: Arc<Hub>,
    s: Arc<Session>,
}

impl TwoPis {
    fn new(what: &str) -> TwoPis {
        let dir = Scratch::new(what);
        let hc = dir.0.join("hc");
        let script = r#"#!/bin/sh
d=$(dirname "$0")
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":\([0-9]*\).*/\1/')
  case $line in
    *terminal.get*) f=get; [ -f "$d/late" ] && cat "$d/late" >> "$(cat "$d/late.to")" && rm "$d/late";;
    *terminal.list*) f=list;;
    *'"lines":0'*) f=screen;;
    *) f=history; echo >> "$d/scrolled";;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$(cat "$d/$f")"
done
"#;
        std::fs::write(&hc, script).unwrap();
        std::fs::set_permissions(&hc, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        std::fs::create_dir_all(dir.0.join(".pi/agent/sessions/--work-proj--")).unwrap();
        let hub = Hub::new(hc, dir.0.clone());
        let s = hub.session("t1");
        let two = TwoPis { dir, hub, s };
        two.beside(true);
        two.turns(0);
        two
    }

    fn beside(&self, other: bool) {
        let pi = json!({"address": "t2", "exit_code": null, "foreground": {"argv": ["pi"], "cwd": "/work/proj"}});
        let list = if other { json!([pi]) } else { json!([]) };
        std::fs::write(self.dir.0.join("list"), json!({"terminals": list}).to_string()).unwrap();
    }

    /// t1's pi ended this many turns.
    fn turns(&self, n: u64) {
        self.get(n, "done", Duration::ZERO);
    }

    fn get(&self, n: u64, state: &str, ago: Duration) {
        let since = (SystemTime::now() - ago).duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        let get = json!({"address": "t1", "created_ms": 1_000_000, "exit_code": null, "turn": n,
            "status": {"state": state}, "status_ms": since,
            "foreground": {"argv": ["pi"], "name": "node", "pid": 4_000_003, "cwd": "/work/proj"}});
        std::fs::write(self.dir.0.join("get"), get.to_string()).unwrap();
    }

    /// t1's screen, and what is scrolled off above it.
    fn shows(&self, above: &str, screen: &str) {
        let put = |f: &str, text: String| {
            std::fs::write(self.dir.0.join(f), json!({"text": text, "complete": true}).to_string()).unwrap()
        };
        put("screen", screen.into());
        put("history", format!("{above}\n{screen}"));
    }

    /// t1's pi is at work in the turn after n, for a while: it isn't scrolled, and its screen
    /// moves on.
    fn streams(&self, n: u64, screen: &str, then: &str) {
        self.get(n, "working", WRITTEN_BY);
        self.shows("", screen);
        let then = json!({"text": then, "complete": false, "why": "working"});
        std::fs::write(self.dir.0.join("history"), then.to_string()).unwrap();
    }

    fn file(&self, session: &str) -> PathBuf {
        self.dir.0.join(format!(".pi/agent/sessions/--work-proj--/2026-01-01T00-00-00-000Z_{session}.jsonl"))
    }

    /// Its pi writes what isn't a message.
    fn replies(&self, session: &str) {
        let mut f = std::fs::File::options().append(true).open(self.file(session)).unwrap();
        writeln!(f, "{{}}").unwrap();
    }

    /// The session's pi writes to it as the next bind asks for the terminal.
    fn writes_meanwhile(&self, session: &str) {
        std::fs::write(self.dir.0.join("late.to"), self.file(session).to_str().unwrap()).unwrap();
        std::fs::write(self.dir.0.join("late"), "{}\n").unwrap();
    }

    /// The person says this in that session.
    fn say(&self, session: &str, text: &str) {
        let path = self.file(session);
        let mut f = std::fs::File::options().create(true).append(true).open(&path).unwrap();
        if f.metadata().unwrap().len() == 0 {
            writeln!(f, "{}", json!({"type": "session", "id": session, "cwd": "/work/proj"})).unwrap();
        }
        writeln!(f, "{}", json!({"type": "message", "message": {"role": "user", "content": text}})).unwrap();
    }

    /// Binds: the session shown, and how often the pi was scrolled for it.
    fn bind(&self) -> (Option<String>, usize) {
        let scrolled = || std::fs::read_to_string(self.dir.0.join("scrolled")).unwrap_or_default().lines().count();
        let before = scrolled();
        self.hub.bind(&self.s);
        (self.s.st.lock().unwrap().session(), scrolled() - before)
    }
}

impl Drop for TwoPis {
    /// A bind still owed finds nobody watching.
    fn drop(&mut self) {
        self.hub.sessions.lock().unwrap().clear();
    }
}

fn is(session: &str, scrolled: usize) -> (Option<String>, usize) {
    (Some(session.into()), scrolled)
}

/// Bug: beside another pi in its folder, every bind read the history, for which herdr-core
/// scrolls the pi and holds its keys: a card, a message and Stop came seconds late.
#[test]
fn a_pi_beside_another_is_scrolled_once_not_every_turn() {
    let two = TwoPis::new("two-pis");
    two.say("theirs", "their question");
    two.shows("", "");
    assert_eq!(two.bind(), (None, 1), "nothing said here yet");
    assert_eq!(two.bind(), (None, 0), "nor since");
    two.say("ours", "our question");
    two.shows("", "our question");
    assert_eq!(two.bind().0.as_deref(), Some("ours"));
    for n in 1..5 {
        // A turn whose reply is taller than the screen, while the other pi is used too.
        two.say("theirs", &format!("their question {n}"));
        two.say("ours", &format!("our question {n}"));
        two.turns(n);
        two.shows(&format!("our question {n}"), "a long reply");
        assert_eq!(two.bind(), is("ours", 0), "turn {n}");
        assert_eq!(two.bind(), is("ours", 0), "a tab switch after turn {n}");
    }
    // The turn's last line was written while the bind before its end ran.
    two.writes_meanwhile("ours");
    assert_eq!(two.bind(), is("ours", 0));
    two.turns(5);
    assert_eq!(two.bind(), is("ours", 0));
}

/// Bug: told the same as the other pi, this one showed the other's conversation: its message
/// was on the screen a moment before it was in its own file.
#[test]
fn a_pi_told_the_same_as_another_waits_for_its_own_file() {
    let two = TwoPis::new("two-pis-told-the-same");
    two.shows("", "");
    two.say("theirs", "ok");
    assert_eq!(two.bind(), (None, 1));
    let told_ok = |n| {
        two.shows("", "ok");
        two.get(n, "working", Duration::ZERO);
    };
    told_ok(0);
    assert_eq!(two.bind(), (None, 0));
    two.say("ours", "ok");
    two.say("ours", "our question");
    two.turns(1);
    two.shows("", "our question");
    assert_eq!(two.bind().0.as_deref(), Some("ours"));
    told_ok(1);
    assert_eq!(two.bind(), is("ours", 0));
}

/// Bug: a history read the pi's own work cut short was tried again at every bind after it.
#[test]
fn a_pi_beside_another_is_known_by_its_last_message_on_the_screen() {
    let two = TwoPis::new("two-pis-cut-short");
    two.say("theirs", "their question");
    two.say("ours", "our question");
    two.streams(0, "a long reply", "a long reply");
    assert_eq!(two.bind(), (None, 1));
    two.streams(1, "our question", "a long reply");
    assert_eq!(two.bind(), is("ours", 1));
    two.turns(2);
    two.shows("", "our question");
    assert_eq!(two.bind(), is("ours", 0));
    two.shows("our question", "a long reply");
    assert_eq!(two.bind(), is("ours", 0));
}

#[test]
fn a_pi_beside_another_moves_to_the_session_its_turn_went_to() {
    let two = TwoPis::new("two-pis-new");
    two.say("theirs", "their question");
    two.say("ours", "our question");
    two.shows("", "our question");
    assert_eq!(two.bind(), is("ours", 1));
    // /new, seen as its first turn starts...
    two.say("next", "a fresh start");
    two.streams(0, "a fresh start", "a long reply");
    assert_eq!(two.bind().0.as_deref(), Some("next"));
    two.replies("next");
    two.turns(1);
    two.shows("a fresh start", "a long reply");
    assert_eq!(two.bind(), is("next", 0));
    // ...or only once that ended, its message long off the screen.
    two.say("last", "another start");
    two.say("theirs", "their next question");
    two.turns(2);
    two.shows("another start", "a long reply");
    assert_eq!(two.bind(), is("last", 1));
}

#[test]
fn a_pi_beside_another_never_shows_the_others_session() {
    let two = TwoPis::new("two-pis-same-words");
    two.say("theirs", "ok");
    two.say("ours", "our question");
    // It said "ok" too, before: the other's last message is a row on this screen.
    two.shows("our question", "ok\na reply");
    assert_eq!(two.bind(), (None, 1), "either could be this one's");
    two.shows("ok", "our question\na reply");
    assert_eq!(two.bind().0, None);
    two.shows("", "our question\na reply");
    assert_eq!(two.bind().0.as_deref(), Some("ours"));
    two.shows("our question", "ok\na reply");
    assert_eq!(two.bind().0.as_deref(), Some("ours"));
    two.say("ours", "our next question");
    two.turns(1);
    two.shows("our next question", "ok\na reply");
    assert_eq!(two.bind().0.as_deref(), Some("ours"));
    two.streams(1, "ok\na reply", "ok\na reply");
    two.say("ours", "one more");
    assert_eq!(two.bind().0.as_deref(), Some("ours"));

    // Bound while it was alone in the folder, by the newest file: that vouches for nothing.
    let two = TwoPis::new("two-pis-alone-first");
    two.beside(false);
    two.say("ours", "our question");
    two.say("theirs", "their question");
    two.shows("our question", "a long reply");
    assert_eq!(two.bind(), is("theirs", 0));
    two.beside(true);
    assert_eq!(two.bind(), is("ours", 1));
}

/// Bug: a Codex nothing was said to yet showed the conversation of another in its folder, with its
/// question, and the answer went to the wrong one.
#[test]
fn a_codex_beside_another_is_empty_until_it_has_its_own() {
    let two = TwoPis::new("two-codexes");
    let codex = |f: &str| {
        let path = two.dir.0.join(f);
        std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace("\"pi\"", "\"codex\"")).unwrap();
    };
    codex("list");
    codex("get");
    let day = two.dir.0.join(".codex/sessions/2026/12/23");
    std::fs::create_dir_all(&day).unwrap();
    let file = |id: &str| day.join(format!("rollout-2026-12-23T10-00-00-{id}.jsonl"));
    let say = |id: &str, text: &str| {
        let path = file(id);
        let mut f = std::fs::File::options().create(true).append(true).open(&path).unwrap();
        if f.metadata().unwrap().len() == 0 {
            let meta = json!({"id": id, "cwd": "/work/proj", "timestamp": "2026-12-23T10:00:00Z"});
            writeln!(f, "{}", json!({"type": "session_meta", "payload": meta})).unwrap();
        }
        let content = json!([{"type": "input_text", "text": text}]);
        writeln!(
            f,
            "{}",
            json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": content}})
        )
        .unwrap();
    };
    let (ours, theirs) = ("0198a000-0000-7000-8000-000000000001", "0198a000-0000-7000-8000-000000000002");
    let bound = || {
        two.hub.bind(&two.s);
        two.s.st.lock().unwrap().path.clone()
    };
    say(theirs, "their question");
    two.shows("", "› Ask Codex to do anything");
    assert_eq!(bound(), None, "that is the other's");
    say(ours, "our question");
    two.turns(1);
    codex("get");
    two.shows("", "› our question\n\n• Sure");
    // Bug: with more scrolled off than is read, what the screen itself shows didn't count.
    let above = json!({"text": "• Model changed to gpt-6-luna low", "complete": false});
    std::fs::write(two.dir.0.join("history"), above.to_string()).unwrap();
    assert_eq!(bound(), Some(file(ours)));
    say(theirs, "their next question");
    two.turns(2);
    codex("get");
    two.shows("› our question", "• a long reply");
    assert_eq!(bound(), Some(file(ours)));
}
