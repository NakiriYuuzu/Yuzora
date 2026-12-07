//! yuzora-acp's sessions against a real process: the scripted agent in
//! src/bin/fake_agent.rs (no Node, no network, no account).

use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};
use yuzora_acp::{launch, session};

const FAKE: &str = env!("CARGO_BIN_EXE_yuzora-acp-fake-agent");
/// Only a bug waits this long: every wait ends on what the agent does.
const LIMIT: Duration = Duration::from_secs(20);

/// A folder with the files the fake agent reads and edits.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yuzora-acp-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("README.md"), "# Fake project\nSecond line.\n").unwrap();
    std::fs::write(dir.join("hello.txt"), "hello\n").unwrap();
    dir
}

/// The transcript (as the view gets it) once `done` holds.
fn wait(terminal: &str, done: impl Fn(&Value) -> bool + Send + 'static) -> Value {
    let terminal = terminal.to_owned();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let s = session::get(&terminal).expect("a session");
        let mut since = -1.0;
        loop {
            match s.poll(since) {
                Ok(t) => {
                    let v = serde_json::to_value(&t).unwrap();
                    if done(&v) || v["phase"]["type"] == "ended" {
                        let _ = tx.send(v);
                        return;
                    }
                    since = t.rev as f64;
                }
                Err(changed) => {
                    let _ = changed.recv_blocking();
                }
            }
        }
    });
    rx.recv_timeout(LIMIT).expect("the session got there")
}

/// The process id the fake agent wrote to `file` (`--pid`).
#[cfg(unix)]
fn pid_in(file: &std::path::Path) -> String {
    for _ in 0..200 {
        if let Ok(pid) = std::fs::read_to_string(file)
            && !pid.is_empty()
        {
            return pid;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("no pid in {}", file.display())
}

/// Whether process `pid` is gone (ended and waited for) within a few seconds.
#[cfg(unix)]
fn ends(pid: &str) -> bool {
    for _ in 0..100 {
        if !Command::new("kill").args(["-0", pid]).stderr(Stdio::null()).status().unwrap().success() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn kinds(t: &Value) -> Vec<String> {
    t["entries"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap().to_owned()).collect()
}

fn tool<'a>(t: &'a Value, id: &str) -> &'a Value {
    t["entries"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap_or_else(|| panic!("no tool {id} in {t}"))
}

#[test]
fn a_turn_streams_asks_and_ends() {
    let dir = project("turn");
    let cwd = dir.to_str().unwrap();
    let s = session::open("t-turn", &[FAKE.to_owned()], cwd);
    wait("t-turn", |t| t["phase"]["type"] == "ready");
    assert!(std::ptr::eq(&*s, &*session::open("t-turn", &[FAKE.to_owned()], cwd)), "open reattaches to the live session");
    assert_eq!(s.send("/nope".into()).map(|_| ()), Ok(()));
    assert!(s.send("again".into()).unwrap_err().starts_with("[busy]"));
    let t = wait("t-turn", |t| !t["permission"].is_null());
    let ask = t["permission"]["id"].as_str().unwrap();
    assert_eq!(ask, "perm-1");
    assert_eq!(s.status(), "asking");
    assert_eq!(t["phase"]["type"], "working");
    assert_eq!(kinds(&t), ["user", "thought", "plan", "tool", "tool"]);
    assert_eq!(t["entries"][1]["text"], "Let me look at the project before I answer.");
    // The read went through the client's fs/read_text_file: line 1, limit 1.
    assert_eq!(tool(&t, "read-1")["status"], "completed");
    assert_eq!(tool(&t, "read-1")["parts"], json!([{ "type": "text", "text": "# Fake project" }]));
    assert_eq!(tool(&t, "edit-1")["parts"][0]["old"], "hello\n");
    assert_eq!(t["permission"]["title"], "Edit hello.txt");
    assert!(s.answer(ask, Some("maybe".into())).unwrap_err().starts_with("[bad_option]"));
    s.answer(ask, Some("allow".into())).unwrap();
    let t = wait("t-turn", |t| t["phase"]["type"] == "ready");
    assert_eq!(kinds(&t), ["user", "thought", "plan", "tool", "tool", "agent"]);
    assert_eq!(tool(&t, "edit-1")["status"], "completed");
    assert!(t["entries"][2]["items"].as_array().unwrap().iter().all(|i| i["status"] == "completed"), "{t}");
    let reply = t["entries"][5]["text"].as_str().unwrap();
    assert!(reply.starts_with("## Done\n\n> /nope\n") && reply.contains("edited `hello.txt`") && reply.ends_with("```\n"), "{reply}");
    assert_eq!(s.status(), "ready");
    session::close("t-turn");
    assert!(session::get("t-turn").is_none());
    assert_eq!(s.poll(f64::MAX).unwrap().phase, yuzora_acp::transcript::Phase::Ended { reason: None }, "closing ends it and wakes the view");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cancelling_answers_the_open_question_and_ends_the_turn() {
    let dir = project("cancel");
    let s = session::open("t-cancel", &[FAKE.to_owned()], dir.to_str().unwrap());
    wait("t-cancel", |t| t["phase"]["type"] == "ready");
    s.send("stop me".into()).unwrap();
    wait("t-cancel", |t| !t["permission"].is_null());
    s.cancel();
    let t = wait("t-cancel", |t| t["phase"]["type"] == "ready");
    assert_eq!(tool(&t, "edit-1")["status"], "failed");
    assert!(t["permission"].is_null());
    assert!(!kinds(&t).contains(&"error".to_owned()), "a cancelled turn is not an error: {t}");
    session::close("t-cancel");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_agent_that_exits_ends_the_session_with_its_last_words() {
    let dir = project("exit");
    let s = session::open("t-exit", &[FAKE.to_owned()], dir.to_str().unwrap());
    wait("t-exit", |t| t["phase"]["type"] == "ready");
    s.send("/exit".into()).unwrap();
    let t = wait("t-exit", |_| false);
    let reason = t["phase"]["reason"].as_str().unwrap();
    assert!(reason.starts_with("The agent exited with code 3.") && reason.contains("fake agent: asked to exit"), "{reason}");
    assert_eq!(s.status(), "ended");
    // Open again: a new session in place of the one that ended.
    let again = session::open("t-exit", &[FAKE.to_owned()], dir.to_str().unwrap());
    assert!(!std::ptr::eq(&*s, &*again));
    wait("t-exit", |t| t["phase"]["type"] == "ready");
    session::close("t-exit");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_program_that_cannot_start_is_an_ended_session() {
    let s = session::open("t-missing", &["/no/such/agent".to_owned()], &std::env::temp_dir().to_string_lossy());
    let t = wait("t-missing", |_| false);
    assert!(t["phase"]["reason"].as_str().unwrap().starts_with("Couldn't start /no/such/agent"), "{t}");
    assert!(s.send("hi".into()).unwrap_err().starts_with("[ended]"));
    session::close("t-missing");
}

#[cfg(unix)]
#[test]
fn the_agent_starts_through_a_login_shell() {
    let dir = project("shell");
    let argv = launch::command_line(vec![FAKE.to_owned()], Some("/bin/sh"));
    assert_eq!(argv[0], "/bin/sh");
    session::open("t-shell", &argv, dir.to_str().unwrap());
    let t = wait("t-shell", |t| t["phase"]["type"] == "ready");
    assert_eq!(t["phase"]["type"], "ready", "{t}");
    session::close("t-shell");
    std::fs::remove_dir_all(dir).unwrap();
}


/// The terminal can run another agent, or the same one in another folder, by
/// the time its view opens again: open() starts that one and stops the old one.
#[cfg(unix)]
#[test]
fn open_starts_again_when_the_agent_or_its_folder_changed() {
    let (a, b) = (project("switch-a"), project("switch-b"));
    let fake = |pid: &str| vec![FAKE.to_owned(), "--pid".to_owned(), a.join(pid).to_str().unwrap().to_owned()];
    let (in_a, in_b) = (a.to_str().unwrap(), b.to_str().unwrap());
    let first = session::open("t-switch", &fake("1.pid"), in_a);
    wait("t-switch", |t| t["phase"]["type"] == "ready");
    assert!(std::ptr::eq(&*first, &*session::open("t-switch", &fake("1.pid"), in_a)), "the same agent in the same folder: the same session");
    // Another agent: another command line, same folder.
    let second = session::open("t-switch", &fake("2.pid"), in_a);
    assert!(!std::ptr::eq(&*first, &*second), "another agent: a new session");
    assert_eq!(first.status(), "ended");
    assert!(ends(&pid_in(&a.join("1.pid"))), "the first agent was stopped");
    wait("t-switch", |t| t["phase"]["type"] == "ready");
    // The same agent in another folder.
    let pid = pid_in(&a.join("2.pid"));
    let third = session::open("t-switch", &fake("3.pid"), in_b);
    assert!(!std::ptr::eq(&*second, &*third), "another folder: a new session");
    assert!(ends(&pid), "the second agent was stopped");
    wait("t-switch", |t| t["phase"]["type"] == "ready");
    third.send("where?".into()).unwrap();
    let t = wait("t-switch", |t| !t["permission"].is_null());
    assert_eq!(tool(&t, "read-1")["paths"], json!([format!("{in_b}/README.md")]), "the view talks to the agent in b");
    session::close("t-switch");
    std::fs::remove_dir_all(a).unwrap();
    std::fs::remove_dir_all(b).unwrap();
}

/// An agent that can't start a session ends it, and is stopped: a Restart
/// would otherwise leave one more of it running.
#[cfg(unix)]
#[test]
fn an_agent_that_fails_to_start_a_session_is_stopped() {
    let dir = project("fail");
    for (n, method) in ["initialize", "session/new"].into_iter().enumerate() {
        let (terminal, pid) = (format!("t-fail-{n}"), dir.join(format!("{n}.pid")));
        let argv = [FAKE, "--pid", pid.to_str().unwrap(), "--fail", method].map(str::to_owned);
        session::open(&terminal, &argv, dir.to_str().unwrap());
        let t = wait(&terminal, |_| false);
        assert_eq!(t["phase"]["reason"], format!("fake agent: no {method} today"));
        assert!(ends(&pid_in(&pid)), "{method}: the agent was stopped");
        session::close(&terminal);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Two questions at once: the second waits until the first is answered, and
/// an answer names its question, so a click on a card already answered (or
/// not yet shown) answers nothing.
#[test]
fn questions_wait_their_turn_and_an_answer_names_its_question() {
    let dir = project("two");
    let s = session::open("t-two", &[FAKE.to_owned()], dir.to_str().unwrap());
    wait("t-two", |t| t["phase"]["type"] == "ready");
    s.send("/two".into()).unwrap();
    // The agent says this after it asked both.
    let t = wait("t-two", |t| t["entries"].as_array().unwrap().iter().any(|e| e["text"] == "Asked twice."));
    assert_eq!(t["permission"]["id"], "perm-1-a", "the first question shows: {t}");
    assert!(s.answer("perm-1-b", Some("allow".into())).unwrap_err().starts_with("[stale]"), "b isn't shown yet");
    s.answer("perm-1-a", Some("allow".into())).unwrap();
    let t = wait("t-two", |t| t["permission"]["id"] == "perm-1-b");
    assert_eq!(t["permission"]["title"], "Step b");
    assert!(s.answer("perm-1-a", Some("allow".into())).unwrap_err().starts_with("[stale]"), "a was answered");
    s.answer("perm-1-b", Some("reject".into())).unwrap();
    let t = wait("t-two", |t| t["phase"]["type"] == "ready");
    assert_eq!(t["entries"].as_array().unwrap().last().unwrap()["text"], "a: allow, b: reject.");
    session::close("t-two");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A program the agent started can keep its stderr open after the agent
/// exits: the session still ends, with what the agent said last.
#[cfg(unix)]
#[test]
fn an_agent_whose_child_keeps_its_stderr_still_ends() {
    let dir = project("stderr");
    let pid = dir.join("sleep.pid");
    let script = format!("echo going >&2; sleep 30 >/dev/null & echo $! > '{}'; exit 4", pid.display());
    session::open("t-stderr", &["/bin/sh".to_owned(), "-c".to_owned(), script], dir.to_str().unwrap());
    let t = wait("t-stderr", |_| false);
    let _ = Command::new("kill").arg(pid_in(&pid).trim()).status();
    let reason = t["phase"]["reason"].as_str().unwrap();
    assert!(reason.starts_with("The agent exited with code 4.") && reason.contains("going"), "{reason}");
    session::close("t-stderr");
    std::fs::remove_dir_all(dir).unwrap();
}
