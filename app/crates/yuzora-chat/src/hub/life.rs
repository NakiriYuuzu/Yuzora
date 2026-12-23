//! What a chat goes through beyond a turn: agents that leave, conversations left behind, a core
//! or a view that doesn't answer, switches the status line is slow to say.

use super::props::{Scratch, fake_hc, received, tui, viewer, watching};
use super::*;
use std::io::BufRead;

/// An hc that runs `answers` for each request, a shell script with the request in $line and its
/// id in $id, and writes every request to hc.asked.
fn scripted(dir: &Path, answers: &str) -> PathBuf {
    let hc = dir.join("hc");
    let script = format!(
        "#!/bin/sh\nanswer() {{ printf '{{\"jsonrpc\":\"2.0\",\"id\":%s,%s}}\\n' \"$id\" \"$1\"; }}\nwhile IFS= read -r line; do\n  printf '%s\\n' \"$line\" >> \"$0.asked\"\n  id=$(printf '%s' \"$line\" | sed 's/.*\"id\":\\([0-9]*\\).*/\\1/')\n{answers}\ndone\n"
    );
    std::fs::write(&hc, script).unwrap();
    std::fs::set_permissions(&hc, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    hc
}

fn asked(dir: &Path, method: &str) -> usize {
    let all = std::fs::read_to_string(dir.join("hc.asked")).unwrap_or_default();
    all.lines().filter(|l| l.contains(method)).count()
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while !done() {
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn say(text: &str) -> Value {
    json!({"type": "user", "timestamp": "2026-12-08T10:00:00Z", "message": {"content": text}})
}

fn put(path: &Path, lines: &[Value]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
}

fn texts(s: &Session) -> Vec<String> {
    s.st.lock().unwrap().log.entries.iter().map(|e| e.text.clone()).collect()
}

fn me() -> i64 {
    i64::from(std::process::id())
}

/// Bug: a terminal removed while no events came stayed "working", and was read 8 times a second.
#[test]
fn a_terminal_that_is_gone_ends_its_chat() {
    let dir = Scratch::new("gone");
    let hc = scripted(&dir.0, r#"answer '"error":{"code":-32000,"message":"no terminal \"t1\""}'"#);
    let hub = Hub::new(hc, dir.0.clone());
    let s = hub.session("t1");
    {
        let mut st = s.st.lock().unwrap();
        st.agent = Some(Agent::Codex);
        st.status = json!({"state": "working"});
        st.prompt = json!({"q": "Which?", "via": "message"});
    }
    let mut from = watching(&s);
    hub.kick(&s);
    wait("the reader stops", || !s.st.lock().unwrap().ticking);
    assert_eq!(asked(&dir.0, "terminal.read"), 1);
    let got = received(&s, &mut from);
    let last = got.last().unwrap();
    assert_eq!((&last["ended"], &last["working"], &last["prompt"]), (&json!(true), &json!(false), &Value::Null));
    assert_eq!(hub.asked("t1"), (None, Waiting::default()));
    // The same when a list of terminals comes without it, and no view is on screen.
    let t = hub.session("t2");
    t.st.lock().unwrap().agent = Some(Agent::Pi);
    hub.on_snapshot(&[]);
    wait("t2 ends", || t.st.lock().unwrap().ended);
}

/// Bug: a terminal that was killed has a signal and no exit code. The view says it runs pi, and
/// that counted: the chat stayed.
#[test]
fn a_terminal_that_was_killed_ends_its_chat() {
    let (dir, hub, s, _) = claude("killed");
    s.st.lock().unwrap().hint = Some(Agent::Claude);
    // Run from a shell, or as the terminal's own program.
    for program in ["/bin/sh", "claude"] {
        s.st.lock().unwrap().ended = false;
        let killed = json!({"argv": [program], "exit_code": null, "pid": me(), "reason": "killed", "signal": 1,
                            "state": "finished", "status": null});
        std::fs::write(dir.0.join("answer"), killed.to_string()).unwrap();
        hub.bind(&s);
        assert!(s.st.lock().unwrap().ended, "{program}");
        assert_eq!(texts(&s)[0], "before");
        assert!(hub.verify_input("t1").is_err());
    }
}

/// Bug: one terminal.get that failed was read as "no agent here" and emptied the conversation.
#[test]
fn a_core_that_does_not_answer_leaves_the_conversation() {
    let dir = Scratch::new("deaf");
    let sid = "0f6c1e7a-6666-4666-8666-000000000006";
    put(&dir.0.join(format!(".claude/projects/p/{sid}.jsonl")), &[say("still here")]);
    put(&crate::claude::session_file(me(), &dir.0), &[json!({"sessionId": sid})]);
    let fg = json!({"argv": ["claude"], "name": "claude", "cwd": "/tmp", "pid": me()});
    let up = format!("if [ -e \"$0.down\" ]; then exit 1; fi; answer '\"result\":{}'", json!({"foreground": fg}));
    let hub = Hub::new(scripted(&dir.0, &up), dir.0.clone());
    let s = hub.session("t1");
    hub.bind(&s);
    assert_eq!(texts(&s), ["still here"]);
    let down = dir.0.join("hc.down");
    std::fs::write(&down, "").unwrap();
    *lock(&hub.rpc) = HashMap::new();
    hub.bind(&s);
    assert_eq!(texts(&s), ["still here"]);
    assert!(!s.st.lock().unwrap().ended);
    // It is asked again by itself.
    let before = asked(&dir.0, "terminal.get");
    std::fs::remove_file(&down).unwrap();
    wait("asked again", || asked(&dir.0, "terminal.get") > before);
}

/// Bug: every title change started a thread of its own that asked herdr-core.
#[test]
fn many_changes_at_once_bind_once_more() {
    let dir = Scratch::new("titles");
    let hub = Hub::new(scripted(&dir.0, r#"sleep 0.3; answer '"result":{"cwd":"/tmp"}'"#), dir.0.clone());
    let s = hub.session("t1");
    for _ in 0..200 {
        hub.on_event("t1", "title", &Value::Null);
    }
    wait("done", || !lock(&s.rebinds).running);
    let n = asked(&dir.0, "terminal.get");
    assert!((1..=3).contains(&n), "{n} binds");
    hub.on_event("t1", "foreground", &Value::Null);
    wait("and later ones still bind", || asked(&dir.0, "terminal.get") > n);
}

/// Bug: one connection served every terminal, so a slow machine held up this computer's chats.
#[test]
fn a_slow_machine_holds_up_its_own_terminals_only() {
    let dir = Scratch::new("slow");
    let hc = scripted(&dir.0, r#"case $line in *box/*) sleep 3;; esac; answer '"result":{"text":"x"}'"#);
    let hub = Hub::new(hc, dir.0.clone());
    let there = hub.clone();
    let slow = std::thread::spawn(move || {
        there.rpc("terminal.read", json!({"terminal": "box/t1"})).unwrap();
        Instant::now()
    });
    wait("the slow one is out", || asked(&dir.0, "box/t1") == 1);
    hub.rpc("terminal.read", json!({"terminal": "t1"})).unwrap();
    let here = Instant::now();
    assert!(here < slow.join().unwrap());
}

/// Bug: a view that stopped reading held the session's lock, and with it every other view.
#[test]
fn a_view_that_does_not_read_holds_up_nobody() {
    let hub = Hub::new(PathBuf::from("/nonexistent/hc"), std::env::temp_dir());
    let s = hub.session("t1");
    let (stuck, _unread) = viewer();
    let (client, mut from) = viewer();
    s.st.lock().unwrap().subs.extend([stuck, client]);
    // More than a socket takes in, in pieces that cost next to nothing to write as JSON.
    let some = json!({"ev": "some", "x": "x".repeat(1 << 14)});
    let t = Instant::now();
    for _ in 0..256 {
        broadcast(&mut s.st.lock().unwrap().subs, &some);
    }
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    assert_eq!(received(&s, &mut from).len(), 256);
}

/// Bug: the last view that left and came back found a session with free locks while the agent's
/// picker was still being driven, and nothing of what had been sent.
#[test]
fn a_view_that_watches_again_finds_what_still_goes_in() {
    let hub = Hub::new(PathBuf::from("/nonexistent/hc"), std::env::temp_dir());
    let (client, _from) = viewer();
    hub.watch(&client, "t1", None, &Value::Null);
    let s = hub.existing("t1").unwrap();
    lock(&s.sent).push("hello".into());
    let drive = s.menu.write().unwrap();
    hub.watch(&client, "t1", None, &Value::Null);
    let again = hub.existing("t1").unwrap();
    assert!(!Arc::ptr_eq(&s, &again));
    assert!(again.menu.try_read().is_err());
    assert_eq!(*lock(&again.sent), ["hello"]);
    drop(drive);
    hub.on_event("t1", "removed", &Value::Null);
    assert!(lock(&hub.hands).is_empty());
}

/// Bug: a panic while a session was locked would have ended every chat.
#[test]
fn a_panic_with_a_session_locked_leaves_the_chat_usable() {
    let hub = Hub::new(PathBuf::from("/nonexistent/hc"), std::env::temp_dir());
    let s = hub.session("t1");
    let held = s.clone();
    let _ = std::thread::spawn(move || {
        let _st = held.st.lock().unwrap();
        panic!("on purpose");
    })
    .join();
    let (client, _from) = viewer();
    hub.watch(&client, "t1", None, &Value::Null);
    assert_eq!(hub.asked("t1").0, None);
}

/// A Claude on this test's own process, whose conversation says "before".
fn claude(what: &str) -> (Scratch, Arc<Hub>, Arc<Session>, PathBuf) {
    let dir = Scratch::new(what);
    let sid = "0f6c1e7a-7777-4777-8777-000000000007";
    let transcript = dir.0.join(format!(".claude/projects/p/{sid}.jsonl"));
    put(&transcript, &[say("before")]);
    put(&crate::claude::session_file(me(), &dir.0), &[json!({"sessionId": sid})]);
    let fg = json!({"argv": ["claude"], "name": "claude", "cwd": "/tmp", "pid": me()});
    std::fs::write(dir.0.join("answer"), json!({"pid": 1, "foreground": fg}).to_string()).unwrap();
    let hub = Hub::new(fake_hc(&dir.0), dir.0.clone());
    let s = hub.session("t1");
    hub.bind(&s);
    (dir, hub, s, transcript)
}

/// Bug: Claude Code removes the file that names its conversation just before it ends, and the chat
/// was emptied. The conversation stays, also once the shell is back.
#[test]
fn an_agent_on_its_way_out_keeps_its_conversation() {
    let (dir, hub, s, _) = claude("quit");
    std::fs::remove_file(crate::claude::session_file(me(), &dir.0)).unwrap();
    hub.bind(&s);
    assert_eq!(texts(&s), ["before"]);
    let shell = json!({"pid": 1, "foreground": {"argv": ["-zsh"], "name": "zsh", "cwd": "/tmp", "pid": 1}});
    std::fs::write(dir.0.join("answer"), shell.to_string()).unwrap();
    hub.bind(&s);
    assert_eq!(texts(&s)[0], "before");
    let st = s.st.lock().unwrap();
    assert!(st.ended && !st.reading() && !st.log.turn_open);
}

/// Bug: after /new the old conversation, and its question, stayed until the first message.
#[test]
fn a_new_conversation_leaves_the_old_one_at_once() {
    let (_dir, hub, s, transcript) = claude("new");
    s.st.lock().unwrap().log.model = Some("claude-haiku-5-5".into());
    hub.sent("t1", "fine");
    assert_eq!(texts(&s), ["before"]);
    s.st.lock().unwrap().status = json!({"state": "working"});
    hub.sent("t1", "/new");
    assert_eq!(texts(&s), ["before"], "at work it isn't taken");
    s.st.lock().unwrap().status = json!({"state": "idle"});
    hub.sent("t1", "/new");
    hub.bind(&s);
    assert!(texts(&s).is_empty(), "the file that names the old one says nothing new");
    assert_eq!(
        s.st.lock().unwrap().log.model.as_deref(),
        Some("claude-haiku-5-5"),
        "the same process has the same model"
    );
    // It went on with the old one after all.
    std::thread::sleep(Duration::from_millis(20));
    put(&transcript, &[say("after")]);
    hub.bind(&s);
    assert_eq!(texts(&s), ["before", "after"]);
}

/// Bug: the last reply of a turn sometimes never showed. herdr-core says the turn is over before the
/// agent has written the reply, and macOS says nothing of a file that is held open.
#[test]
fn a_reply_written_after_the_turn_ended_shows() {
    let dir = Scratch::new("late-reply");
    let path = dir.0.join("rollout.jsonl");
    let event = |v: Value| json!({"type": "event_msg", "payload": v});
    put(&path, &[event(json!({"type": "task_started"}))]);
    std::fs::write(dir.0.join("answer"), json!({"text": ""}).to_string()).unwrap();
    let hub = Hub::new(fake_hc(&dir.0), dir.0.clone());
    hub.watches.store(true, Ordering::Relaxed);
    let s = hub.session("t1");
    {
        let mut st = s.st.lock().unwrap();
        st.agent = Some(Agent::Codex);
        st.path = Some(path.clone());
        st.status = json!({"state": "working"});
    }
    let mut from = watching(&s);
    hub.kick(&s);
    wait("the turn is read", || s.st.lock().unwrap().log.turn_open);
    let mut held = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
    hub.on_event("t1", "status", &json!({"state": "done"}));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(s.st.lock().unwrap().pace(false), TICK, "read closely until the turn's end is read");
    let reply = json!({"type": "response_item", "payload": {"type": "message", "role": "assistant",
                       "content": [{"type": "output_text", "text": "the last word"}]}});
    write!(held, "{reply}\n{}\n", event(json!({"type": "task_complete"}))).unwrap();
    let t = Instant::now();
    loop {
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        if line.contains("the last word") {
            break;
        }
    }
    assert!(t.elapsed() < TICK_IDLE, "{:?}", t.elapsed());
    wait("then only now and then", || !s.st.lock().unwrap().behind());
}

/// Bug: on macOS a watcher that is given another folder starts again: what was written in the
/// others just before was never told, and a chat in the background missed it.
#[test]
fn opening_another_chat_loses_nothing_of_this_one() {
    let dir = Scratch::new("watchers");
    let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.0.clone());
    hub.watches.store(true, Ordering::Relaxed);
    let path = dir.0.join("one/t.jsonl");
    put(&path, &[say("first")]);
    std::fs::create_dir_all(dir.0.join("two")).unwrap();
    let s = hub.session("t1");
    {
        let mut st = s.st.lock().unwrap();
        st.agent = Some(Agent::Claude);
        st.path = Some(path.clone());
    }
    hub.retry_watch(&s);
    hub.pump(&s, true);
    let two = std::fs::canonicalize(dir.0.join("two")).unwrap();
    for n in 1..=6 {
        put(&path, &[say(&format!("more {n}"))]);
        if n % 2 == 1 {
            drop(hub.watch_key(&two))
        } else {
            hub.unwatch_dir(&two)
        }
        wait("it is read", || texts(&s).len() == n + 1);
    }
}

fn pair(model: Option<&str>, effort: Option<&str>) -> switch::Pair {
    switch::Pair { model: model.map(str::to_owned), effort: effort.map(str::to_owned) }
}

/// Bug: after a switch the button went back to the old model where the status line had no room
/// for one, or was still drawing the old one.
#[test]
fn a_switch_holds_until_the_agent_names_another() {
    let mut st = State { agent: Some(Agent::Codex), ..State::default() };
    st.screen = json!({"model": "gpt-6-luna", "effort": "low", "remaining": 40, "ctxPct": 60});
    st.log.model = Some("gpt-6-luna".into());
    st.switched(pair(Some("GPT-6.1 Terra"), Some("max")), None);
    assert_eq!(st.now(), pair(Some("GPT-6.1 Terra"), Some("max")));
    assert_eq!(st.screen, json!({"ctxPct": 60}), "what was left was the old one's");
    st.switched(pair(None, Some("high")), None);
    let mut read = |line: Value| {
        let line = st.footer(line);
        st.screen = screen::keep_context(line, &st.screen);
        st.now()
    };
    // No room; still the first one; the one in between.
    for line in [Value::Null, json!({"model": "gpt-6-luna", "effort": "low"}), json!({"effort": "max"})] {
        assert_eq!(read(line.clone()), pair(Some("GPT-6.1 Terra"), Some("high")), "{line}");
    }
    assert_eq!(read(json!({"model": "gpt-6.1-terra", "effort": "high"})), pair(Some("gpt-6.1-terra"), Some("high")));
    assert_eq!(read(json!({"model": "gpt-6-luna", "effort": "low"})), pair(Some("gpt-6-luna"), Some("low")), "by hand");
}

#[test]
fn a_model_without_levels_has_no_effort() {
    let mut st = State { agent: Some(Agent::Pi), ..State::default() };
    st.screen = json!({"model": "a", "effort": "high"});
    st.log.effort = Some("high".into());
    st.switched(pair(Some("b"), None), None);
    assert_eq!(st.now(), pair(Some("b"), None));
}

/// Bug: the list ticked the model chosen last, also once the agent had gone back to the other.
#[test]
fn a_chosen_model_is_forgotten_when_the_agent_names_another() {
    let mut st = State { agent: Some(Agent::Agy), ..State::default() };
    st.screen = json!({"model": "Helium 3"});
    st.switched(pair(Some("Hydrogen 4 (fast)"), None), Some("Hydrogen 4".into()));
    let mut says = |model: &str| {
        st.late = switch::Late::default();
        st.screen = json!({"model": model});
        st.recheck_picked();
        st.picked.as_ref().and_then(|(p, _)| p.model.clone())
    };
    assert_eq!(says("hydrogen-4"), Some("Hydrogen 4 (fast)".into()));
    assert_eq!(says("Helium 3"), None);
    assert_eq!(says("hydrogen-4"), None, "nor does it come back");
}

/// Bug: a model picked in the CLI's own list left the button on the old one.
#[test]
fn a_row_taken_in_the_agents_own_list_is_a_switch() {
    let dir = Scratch::new("chosen");
    let hub = tui(&dir.0, "agent=claude");
    let s = hub.existing("t1").unwrap();
    s.st.lock().unwrap().log.model = Some("claude-haiku-5-5".into());
    hub.rpc("terminal.keys", json!({"terminal": "t1", "keys": ["alt+p"]})).unwrap();
    let text = hub.rpc("terminal.read", json!({"terminal": "t1"})).unwrap();
    let shown = screen::read(Some(Agent::Claude), text["text"].as_str().unwrap(), &Waiting::default(), false);
    let screen::Shown::Asked(d) = shown else { panic!("no list") };
    let i = d.options.iter().position(|o| o.label == "Opus 5.6").unwrap();
    hub.chosen("t1", &d, i);
    let (now, picked) = hub.now("t1");
    assert_eq!(now, pair(Some("Opus 5.6"), Some("medium")));
    assert_eq!(picked.unwrap().0.model.as_deref(), Some("Opus 5.6"));
}

/// Bug: Claude Code's first line names the model it started with, and was read again when the model
/// had changed since.
#[test]
fn the_line_claude_starts_with_counts_until_its_first_reply() {
    let start = "▝▜█████▛▘  Opus 5.6 with high effort · Team\n\n❯ ";
    let mut log = Log::default();
    claude_says(&mut log, start, &Value::Null, false);
    assert_eq!((log.model.as_deref(), log.effort.as_deref()), (Some("Opus 5.6"), Some("high")));
    log.push(Kind::Assistant, "hi", &mut Vec::new());
    log.model = None;
    claude_says(&mut log, start, &Value::Null, false);
    assert_eq!(log.model, None);
    // Nor when another was chosen before that, and nothing said which.
    let mut log = Log::default();
    claude_says(&mut log, start, &Value::Null, true);
    assert_eq!(log.model, None);
}

/// Bug: a dialog that opened flashed as a panel until it was whole.
#[test]
fn a_panel_shows_once_it_has_been_there_a_moment() {
    let mut st = State::default();
    let (t, panel) = (Instant::now(), json!({"lines": ["Usage"], "hint": "esc close"}));
    assert!(st.glimpse(panel.clone(), t).is_null());
    assert!(st.busy() && st.pace(false) <= TICK, "read again soon");
    assert!(st.glimpse(panel.clone(), t + Duration::from_millis(150)).is_null());
    assert!(st.glimpse(Value::Null, t + Duration::from_millis(160)).is_null(), "the dialog is drawn");
    assert!(st.glimpse(panel.clone(), t + Duration::from_millis(300)).is_null(), "another");
    st.panel = st.glimpse(panel.clone(), t + Duration::from_millis(500));
    assert_eq!(st.panel, panel);
    let moved = json!({"lines": ["Usage "], "hint": "esc close"});
    assert_eq!(st.glimpse(moved.clone(), t + Duration::from_millis(510)), moved, "one that shows changes at once");
}

/// Bug: an effort change dropped the model the status line had named, and an older one from the
/// transcript, in its own spelling, was shown for 20 s.
#[test]
fn a_change_of_effort_leaves_the_model_as_it_was_named() {
    let mut st = State { agent: Some(Agent::Codex), names: vec!["GPT-6-Luna".into()], ..State::default() };
    st.log.model = Some("gpt-6-luna".into());
    st.screen = json!({"model": "GPT-6-Luna", "effort": "medium"});
    st.switched(pair(None, Some("low")), None);
    assert_eq!(st.now(), pair(Some("GPT-6-Luna"), Some("low")));
    let line = |st: &mut State, line: Value| {
        st.screen = st.footer(line);
        st.now()
    };
    assert_eq!(
        line(&mut st, json!({"model": "gpt-6-luna", "effort": "medium"})).effort.as_deref(),
        Some("low"),
        "late"
    );
    // A third value is news, whatever the line said before.
    assert_eq!(line(&mut st, json!({"model": "gpt-6-luna", "effort": "high"})), pair(Some("GPT-6-Luna"), Some("high")));
}

/// Bug: a model chosen in the agent's own list, or typed there, never reached the button.
#[test]
fn what_was_chosen_in_the_terminal_shows_once_the_agent_says_it() {
    let model = |hub: &Hub| hub.now("t1").0.model;
    let press = |hub: &Hub, keys: &[&str]| {
        for k in keys {
            hub.rpc("terminal.keys", json!({"terminal": "t1", "keys": [k]})).unwrap();
        }
        hub.look("t1", Duration::from_secs(2));
    };
    let open = ["/", "m", "o", "d", "e", "l", "enter"];
    let listed = |s: &Session| s.st.lock().unwrap().picking.as_ref().is_some_and(|p| p.closed.is_none());
    // No model in its status line: only the line it prints says it.
    let set = "agent=codex\nmodel=0\nfoot=GPT is a name";
    for before in [true, false] {
        let dir = Scratch::new("own-list");
        let hub = tui(&dir.0, set);
        let s = hub.existing("t1").unwrap();
        let _view = watching(&s);
        switch::choices(&hub, "t1").unwrap();
        hub.look("t1", Duration::from_secs(2));
        wait("the conversation is seen", || s.st.lock().unwrap().told.is_some());
        press(&hub, &open);
        wait("the list is seen", || listed(&s));
        if !before {
            // The chat opened when the list was open already.
            s.st.lock().unwrap().told = None;
        }
        press(&hub, &["3", "s"]);
        wait("the line is read", || model(&hub).as_deref() == Some("GPT-6-Luna"));
    }
    // It says nothing at all: then nobody knows, and the list is read again.
    let dir = Scratch::new("own-list-mute");
    let hub = tui(&dir.0, &format!("{set}\nmute=1"));
    let s = hub.existing("t1").unwrap();
    let _view = watching(&s);
    switch::choices(&hub, "t1").unwrap();
    assert_eq!(model(&hub).as_deref(), Some("GPT-6.3-Astra"));
    // An Esc from the chat changes nothing.
    press(&hub, &open);
    wait("the list is seen", || listed(&s));
    hub.kept("t1");
    press(&hub, &["esc"]);
    wait("the list is gone", || s.st.lock().unwrap().picking.is_none());
    assert_eq!(model(&hub).as_deref(), Some("GPT-6.3-Astra"));
    let rev = s.st.lock().unwrap().rev;
    press(&hub, &open);
    wait("the list is seen", || listed(&s));
    press(&hub, &["3", "s"]);
    wait("the old name is gone", || model(&hub).is_none());
    assert!(s.st.lock().unwrap().rev > rev);
    let list = switch::choices(&hub, "t1").unwrap();
    assert_eq!((&list["current"]["model"], &list["fresh"]), (&json!("GPT-6-Luna"), &json!(true)));
}

/// Bug: the question of a dialog whose rows moved got another id, and what was written for it was
/// refused.
#[test]
fn a_dialog_keeps_the_id_it_was_sent_with() {
    let dir = Scratch::new("same-id");
    let shot = |text: &str| std::fs::write(dir.0.join("answer"), json!({"text": text}).to_string()).unwrap();
    let ask = |head: &str| {
        format!(
            "{head}\n\n› 1. Yes, proceed (y)\n  2. No, and tell Codex what to do differently (esc)\n\n  Press enter to confirm or esc to cancel"
        )
    };
    shot(&ask("  Would you like to run the following command?\n\n  $ ls"));
    let hub = Hub::new(fake_hc(&dir.0), dir.0.clone());
    let s = hub.session("t1");
    s.st.lock().unwrap().agent = Some(Agent::Codex);
    let _view = watching(&s);
    hub.look("t1", Duration::from_secs(5));
    wait("it shows", || hub.prompted("t1").is_some());
    let (id, d) = hub.prompted("t1").unwrap();
    assert_eq!((s.st.lock().unwrap().prompt["id"].clone(), d.id()), (json!(id), id.clone()));
    // A row under the pane's edge has the tick its keys gave it.
    let mut low = Dialog { multi: true, ..(*d).clone() };
    low.options.iter_mut().for_each(|o| o.checked = None);
    hub.ticked("t1", &low, 1);
    s.st.lock().unwrap().seen.place(&mut low);
    assert_eq!(low.options.iter().map(|o| o.checked).collect::<Vec<_>>(), [None, Some(true)]);
    // What it was sent with stays with the same one, whatever its own is.
    s.st.lock().unwrap().asked = Some(("first".into(), d));
    s.st.lock().unwrap().prompt = Value::Null;
    hub.look("t1", Duration::from_secs(5));
    wait("it is sent again", || s.st.lock().unwrap().prompt["id"] == "first");
    shot("• Done\n\n› Ask Codex to do anything\n\n  gpt-6 low · Context 90% left");
    wait("it is answered", || hub.prompted("t1").is_none());
}

/// Bug: with something in the agent's box, or no box, a message was refused and nothing showed why.
#[test]
fn a_terminal_that_takes_no_message_shows_as_it_is() {
    let dir = Scratch::new("as-it-is");
    let hub = tui(&dir.0, "agent=claude\ndraft=half a thought");
    let s = hub.existing("t1").unwrap();
    let _view = watching(&s);
    let panel = || s.st.lock().unwrap().panel.clone();
    hub.look("t1", Duration::from_secs(5));
    wait("it is read", || !s.st.lock().unwrap().glance);
    assert!(panel().is_null());
    let t = Instant::now();
    hub.show_screen("t1");
    wait("it shows", || !panel().is_null());
    assert!(t.elapsed() < RAW, "{:?}", t.elapsed());
    let shown = panel();
    assert_eq!(shown["raw"], true);
    assert!(shown["lines"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("half a thought")));
    hub.rpc("terminal.keys", json!({"terminal": "t1", "keys": ["ctrl+u"]})).unwrap();
    hub.look("t1", Duration::from_secs(5));
    wait("the box is free", || panel().is_null());
}

#[test]
fn a_message_counts_as_said_once_the_transcript_has_it() {
    let (_dir, hub, _s, transcript) = claude("said");
    let mark = hub.mark("t1");
    assert!(!hub.said("t1", "before", &mark), "that was there");
    put(&transcript, &[say("two\n\n words ")]);
    assert!(hub.said("t1", "two words", &mark) && !hub.said("t1", "two", &mark));
    assert!(!hub.said("t1", "two words", &hub.mark("t1")));
}

/// Bug: the first "@" in a large folder held up Stop until all of it was read.
#[test]
fn files_are_looked_for_while_others_wait() {
    let dir = Scratch::new("files-later");
    std::fs::write(dir.0.join("notes.txt"), "").unwrap();
    let hub = Hub::new(PathBuf::from("/nonexistent/hc"), dir.0.clone());
    let (client, _from) = viewer();
    assert_eq!(hub.files(&client, "notes"), json!({"loading": true}));
    wait("they are there", || hub.files(&client, "notes").is_array());
    assert!(hub.files(&client, "notes").to_string().contains("notes.txt"));
}

/// Bug: the screen reader held the menu's lock for as long as each read took: on a slow machine
/// nothing typed ever found a gap.
#[test]
fn a_slow_read_of_the_screen_keeps_nobody_from_typing() {
    let dir = Scratch::new("slow-read");
    let hc = scripted(&dir.0, r#"case $line in *terminal.read*) sleep 1;; esac; answer '"result":{"text":"x"}'"#);
    let hub = Hub::new(hc, dir.0.clone());
    let s = hub.session("t1");
    s.st.lock().unwrap().agent = Some(Agent::Codex);
    let _view = watching(&s);
    hub.kick(&s);
    wait("a read is on its way", || asked(&dir.0, "terminal.read") == 1);
    let typing = s.menu.try_write().expect("free");
    drop(typing);
    wait("it is over", || asked(&dir.0, "terminal.read") == 2);
    // What was on the screen before that says nothing now.
    let st = s.st.lock().unwrap();
    assert!(st.panel.is_null() && st.glimpsed.is_none(), "{}", st.panel);
}
