//! What the chat's model picker does to an agent's own: tests/tui.pl stands in for the agent.
#![cfg(unix)]

use super::*;
use crate::hub::props::{Scratch, highlights, received, tui, watching};
use std::io::BufRead;

fn agent(what: &str, set: &str) -> (Scratch, Arc<Hub>, impl Fn() -> String + use<>) {
    let dir = Scratch::new(what);
    let hub = tui(&dir.0, set);
    let keys = dir.0.join("hc.keys");
    (dir, hub, move || {
        let all = std::fs::read_to_string(&keys).unwrap_or_default();
        let _ = std::fs::remove_file(&keys);
        all.split_whitespace().collect::<Vec<_>>().join(" ")
    })
}

fn has(dir: &Scratch, line: &str) -> bool {
    std::fs::read_to_string(dir.0.join("hc.state")).unwrap_or_default().lines().any(|l| l == line)
}

/// What a switch answered: the model, the level, the levels it has, and whether that is the default now.
fn said(done: &Value) -> Value {
    assert_eq!(done["ok"], true, "{done}");
    json!([done["model"], done["effort"], done["efforts"], done["saved"]])
}

#[test]
fn the_list_is_read_once_from_the_agent_s_picker_which_is_left_as_it_was() {
    let (dir, hub, keys) = agent("choices", "agent=claude");
    let s = hub.existing("t1").unwrap();
    let mut from = watching(&s);
    let list = choices(&hub, "t1").unwrap();
    let labels: Vec<&str> = list["models"].as_array().unwrap().iter().map(|m| m["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["Default (recommended)", "Opus 5.6", "Fable 5.2", "Sonnet 5.6", "Haiku 5.5"]);
    assert_eq!(list["models"][4]["current"], true);
    assert_eq!(list["efforts"], json!(["low", "medium", "high", "xhigh", "max"]));
    assert_eq!((&list["current"], &list["fresh"]), (&json!({"model": "Haiku 5.5", "effort": "medium"}), &json!(true)));
    let pressed = keys();
    assert!(pressed.starts_with("alt+p left") && pressed.ends_with("right esc"), "{pressed}");
    assert!(has(&dir, "at=") && has(&dir, "effort=medium") && has(&dir, "model=4"));
    // The person saw nothing of it.
    std::thread::sleep(Duration::from_millis(50));
    let shown: Vec<Value> = received(&s, &mut from);
    assert!(shown.iter().all(|v| v["prompt"].is_null() && v["panel"].is_null()), "{shown:?}");
    // From then on it is there at once.
    assert_eq!(choices(&hub, "t1").unwrap(), list);
    assert_eq!(keys(), "");
}

/// Bug: with older models behind a row of their own, the levels were read after that was opened,
/// where the list shows none: the picker had no efforts.
#[test]
fn the_levels_are_read_before_the_older_models_are_unfolded() {
    let (dir, hub, _) = agent("choices-fold", "agent=claude\nfold=1");
    let list = choices(&hub, "t1").unwrap();
    assert_eq!(list["models"].as_array().unwrap().len(), 7, "{list}");
    assert_eq!(list["efforts"], json!(["low", "medium", "high", "xhigh", "max"]));
    assert_eq!(list["current"], json!({"model": "Haiku 5.5", "effort": "medium"}));
    assert!(has(&dir, "at=") && has(&dir, "effort=medium") && has(&dir, "model=4"));
}

/// Bug: two answers at once (a double click, two views) were both read against the first question.
#[test]
fn two_answers_at_once_are_one() {
    let (_dir, hub, keys) = agent("answer-twice", "agent=claude\nat=confirm\nslow=1");
    let text =
        hub.rpc("terminal.read", json!({"terminal": "t1", "lines": 0})).unwrap()["text"].as_str().unwrap().to_owned();
    let (shown, _) = screen::live(Some(Agent::Claude), &text, &Waiting::default(), false);
    let req = json!({"prompt": shown, "act": {"pick": 0}});
    let done: Vec<_> = std::thread::scope(|s| {
        let both: Vec<_> = (0..2).map(|_| s.spawn(|| crate::answer(&hub, "t1", &req, &mut None))).collect();
        both.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(done.iter().filter(|r| r.is_ok()).count(), 1, "{done:?}");
    assert_eq!(keys(), "enter");
}

#[test]
fn a_model_and_an_effort_are_taken_for_this_session_only() {
    let (dir, hub, keys) = agent("switch-claude", "agent=claude");
    choices(&hub, "t1").unwrap();
    keys();
    let done = switch(&hub, "t1", &json!({"model": "Sonnet 5.6", "effort": "xhigh"})).unwrap();
    assert_eq!(said(&done), json!(["Sonnet 5.6", "xhigh", null, null]));
    assert_eq!(keys(), "alt+p up right right s");
    assert!(has(&dir, "model=3") && has(&dir, "effort=xhigh"));
    // Only the effort: the model stays.
    assert_eq!(switch(&hub, "t1", &json!({"effort": "low"})).unwrap()["effort"], "low");
    assert_eq!(keys(), "alt+p left left left s");
    assert!(has(&dir, "model=3") && has(&dir, "at="));
}

#[test]
fn what_the_agent_asks_about_a_switch_is_the_person_s_to_answer() {
    let (dir, hub, keys) = agent("switch-asks", "agent=claude\nasks=1");
    let mut from = watching(&hub.existing("t1").unwrap());
    let done = switch(&hub, "t1", &json!({"model": "Opus 5.6"})).unwrap();
    assert_eq!(done["confirm"]["q"], "Switch model?", "{done}");
    assert_eq!(keys(), "alt+p down down s");
    assert!(has(&dir, "at=confirm") && has(&dir, "model=4"));
    // The chat shows it, as any other.
    highlights(&mut from, 0);
    // And until then nothing else is.
    assert!(switch(&hub, "t1", &json!({"effort": "low"})).is_err());
    assert_eq!(keys(), "");
}

#[test]
fn codex_s_levels_are_a_page_and_a_page_behind_it() {
    let (dir, hub, keys) = agent("switch-codex", "agent=codex\nmodel=0");
    let list = choices(&hub, "t1").unwrap();
    assert_eq!(list["efforts"], json!(["low", "medium", "high", "xhigh", "max", "ultra"]));
    assert_eq!(list["models"][0]["efforts"], list["efforts"]);
    assert!(list["models"][1]["efforts"].is_null(), "not looked at: {list}");
    assert_eq!(list["current"]["model"], "GPT-6.3-Astra");
    assert!(has(&dir, "at=") && has(&dir, "effort=medium"));
    keys();
    let done = switch(&hub, "t1", &json!({"model": "GPT-6.1 Terra", "effort": "ultra"})).unwrap();
    assert_eq!(said(&done), json!(["GPT-6.1 Terra", "ultra", null, null]));
    assert!(keys().ends_with("enter 2 up up enter down s"), "never Enter on a level: that saves it");
    assert!(has(&dir, "model=1") && has(&dir, "effort=ultra"));
    // Without a level the one it has goes along; one near is a key away.
    switch(&hub, "t1", &json!({"model": "GPT-6-Luna", "effort": "high"})).unwrap();
    switch(&hub, "t1", &json!({"model": "GPT-6.3-Astra"})).unwrap();
    assert!(has(&dir, "model=0") && has(&dir, "effort=high"));
    keys();
    assert_eq!(switch(&hub, "t1", &json!({"effort": "low"})).unwrap()["effort"], "low");
    assert_eq!(keys(), "alt+, alt+,");
}

#[test]
fn a_draft_in_the_terminal_or_a_turn_at_work_keeps_the_picker_shut() {
    let (dir, hub, keys) = agent("switch-draft", "agent=codex\nmodel=0\ndraft=half a thought");
    assert_eq!(switch(&hub, "t1", &json!({"model": "GPT-6-Luna"})), Err(DRAFT.into()));
    assert_eq!(keys(), "/ backspace");
    assert!(has(&dir, "draft=half a thought"));
    let (_dir, hub, keys) = agent("switch-busy", "agent=claude\nbusy=1");
    assert_eq!(choices(&hub, "t1"), Err(WORKING.into()));
    assert_eq!(keys(), "");
}

/// Bug: Codex completes "/mo" at the key that was to try the box: the draft became "/model".
#[test]
fn a_command_begun_in_the_terminal_gets_no_key() {
    for draft in ["/", "/mo"] {
        let (dir, hub, keys) = agent("switch-draft-slash", &format!("agent=codex\nmodel=0\ndraft={draft}"));
        assert_eq!(switch(&hub, "t1", &json!({"model": "GPT-6-Luna"})), Err(DRAFT.into()));
        assert_eq!(keys(), "");
        assert!(has(&dir, &format!("draft={draft}")) || !dir.0.join("hc.state").exists());
    }
}

/// Bug: a draft with an empty row, or a cursor in its middle, wasn't seen, and went out with "/model".
#[test]
fn a_draft_with_an_empty_row_is_a_draft_too() {
    let (dir, hub, keys) = agent("switch-draft-rows", "agent=claude\ndraft=one\\n\\n  two");
    assert_eq!(command(&hub, "t1", "/effort"), Err(DRAFT.into()));
    assert_eq!(keys(), "/ backspace");
    assert!(has(&dir, "draft=one\\n\\n  two"));
}

/// Bug: a message was pasted behind what the agent's box held and went out with it.
#[test]
fn a_message_never_goes_out_with_what_is_in_the_agent_s_box() {
    let (dir, hub, keys) = agent("send-draft", "agent=claude\ndraft=half a thought");
    let send = |text: &str| {
        let mut back = None;
        crate::send(&hub, "t1", &json!(text), 0, &mut back).map(|()| back)
    };
    assert_eq!(send("hello"), Err(DRAFT.into()));
    assert_eq!(keys(), "x backspace");
    assert!(has(&dir, "draft=half a thought"));
    // What went from here and is back in the box is not a draft: the person gets it back.
    hub.existing("t1").unwrap().sent.lock().unwrap().push("half a thought".into());
    assert_eq!(send("hello"), Ok(Some("half a thought".into())));
    assert_eq!(keys(), "x backspace ctrl+e ctrl+u ctrl+u [hello]");
    // Nor is what the agent writes in an empty box.
    let (_dir, hub, keys) = agent("send-hint", "agent=claude\nhint=Try \"fix lint errors\"");
    crate::send(&hub, "t1", &json!("hello"), 0, &mut None).unwrap();
    assert_eq!(keys(), "x backspace [hello]");
    crate::send(&hub, "t1", &json!("again"), 0, &mut None).unwrap();
}

/// Bug: Codex's input box was only found over a status line with its context window in it. With any
/// other one its models couldn't be read or changed, and a message was pasted behind a draft.
#[test]
fn codex_s_picker_and_its_draft_are_found_over_any_status_line() {
    let lines = [
        ("default", r"GPT-6.3-Astra medium · /private/tmp/work\n  ← for agents · ? for shortcuts"),
        (
            "wrapped",
            r"GPT-6.3-Astra medium · /private/tmp/a/long/\n  path/to/it\n               ⚠ 1 warning · f2 to view",
        ),
        ("none", "                          100% context left"),
    ];
    for (name, foot) in lines {
        let (dir, hub, keys) = agent(&format!("foot-{name}"), &format!("agent=codex\nmodel=0\nfoot={foot}"));
        assert_eq!(choices(&hub, "t1").unwrap()["models"].as_array().unwrap().len(), 3, "{name}");
        assert_eq!(switch(&hub, "t1", &json!({"model": "GPT-6-Luna"})).unwrap()["model"], "GPT-6-Luna", "{name}");
        assert!(has(&dir, "model=2"));
        keys();
        let (_dir, hub, keys) = agent(
            &format!("foot-draft-{name}"),
            &format!("agent=codex\nmodel=0\nfoot={foot}\ndraft=1. half\\n  2. a thought"),
        );
        assert_eq!(crate::send(&hub, "t1", &json!("hello"), 0, &mut None), Err(DRAFT.into()), "{name}");
        assert_eq!(keys(), "x backspace");
    }
}

/// Bug: a box that couldn't be read was taken for an empty one.
#[test]
fn no_message_goes_out_while_the_agent_s_box_can_t_be_read() {
    let (_dir, hub, keys) = agent("send-no-box", "agent=codex\nmodel=0\nfoot=x\\nnothing it draws under its box");
    assert_eq!(crate::send(&hub, "t1", &json!("hello"), 0, &mut None), Err(crate::NO_BOX.into()));
    assert_eq!(keys(), "");
}

/// Bug: a queued message, or a cancelled question's answer, that the agent put back in its box was
/// lost with the next message, or kept every one of them out.
#[test]
fn what_comes_back_to_the_agent_s_box_comes_back_to_the_person() {
    let (dir, hub, keys) = agent("back", "agent=claude\ndraft=queued one\\n\\nqueued two words");
    let sent = |texts: &[&str]| {
        *hub.existing("t1").unwrap().sent.lock().unwrap() = texts.iter().map(|s| (*s).to_owned()).collect();
    };
    sent(&["first", "queued one", "queued two words"]);
    assert_eq!(crate::take_back(&hub, "t1"), Ok(Some("queued one\n\nqueued two words".into())));
    assert!(has(&dir, "draft=") && keys().starts_with("ctrl+e ctrl+u"));
    // One that is only still drawn there isn't back: it would be here and queued.
    let (_dir, hub, keys) = agent("back-late", "agent=claude\ndraft=queued one\nlate=3");
    hub.existing("t1").unwrap().sent.lock().unwrap().push("queued one".into());
    let mut back = None;
    crate::send(&hub, "t1", &json!("next"), 0, &mut back).unwrap();
    assert_eq!((back, keys().as_str()), (None, "x backspace [next]"));
    // What a person typed there stays theirs.
    let (_dir, hub, keys) = agent("back-theirs", "agent=claude\ndraft=queued one and more");
    hub.existing("t1").unwrap().sent.lock().unwrap().push("queued one".into());
    assert_eq!(crate::take_back(&hub, "t1"), Ok(None));
    assert_eq!(keys(), "");
}

#[test]
fn a_text_from_here_is_known_as_each_agent_puts_it_back() {
    let sent = ["queued one", "queued two words", "/plan it"].map(str::to_owned);
    let ours = |agent, held: &str| crate::ours(agent, held, &sent);
    assert_eq!(
        ours(Agent::Agy, "/plan queued one\n/plan queued two words").as_deref(),
        Some("queued one\n\nqueued two words")
    );
    assert_eq!(ours(Agent::Agy, "/plan it").as_deref(), Some("/plan it"));
    assert_eq!(ours(Agent::Pi, "queued two\nwords").as_deref(), Some("queued two words"), "wrapped by the box");
    assert_eq!(ours(Agent::Pi, "/plan queued one"), None);
    assert_eq!(ours(Agent::Pi, "queued"), None);
    let rows = |from: usize| (from..60).map(|i| format!("line {i}\n")).collect::<String>();
    assert_eq!(crate::ours(Agent::Pi, &rows(40), &[rows(0)]), Some(rows(0)), "a box too low for all of it");
}

/// Bug: rows Claude Code gave long names one day and short ones the next weren't found again.
#[test]
fn a_row_is_found_by_the_model_it_stands_for_and_a_list_without_it_is_read_again() {
    let (dir, hub, _) = agent("switch-short", "agent=claude");
    let short = Model { label: "Opus".into(), desc: "Opus 5.6 · For complex work".into(), efforts: None };
    let gone = Model { label: "Opus 4".into(), ..Model::default() };
    hub.choices
        .lock()
        .unwrap()
        .insert(key(Agent::Claude, "t1"), Choices { models: vec![short, gone], whole: true, ..Choices::default() });
    assert_eq!(switch(&hub, "t1", &json!({"model": "Opus"})).unwrap()["ok"], true);
    assert!(has(&dir, "model=1"));
    assert_eq!(choices(&hub, "t1").unwrap()["models"].as_array().unwrap().len(), 2);
    switch(&hub, "t1", &json!({"model": "Opus 4"})).unwrap_err();
    assert_eq!(choices(&hub, "t1").unwrap()["models"].as_array().unwrap().len(), 5);
}

/// Bug: Codex numbers nine rows. The walk through a longer list ended at the tenth: no list, and
/// no switch to a model there.
#[test]
fn a_list_longer_than_its_numbers_is_read_whole_and_switched_in() {
    for at in [0, 11, 24] {
        let (dir, hub, _) = agent(&format!("long-{at}"), &format!("agent=codex\nlong=25\nmodel={at}"));
        let list = choices(&hub, "t1").unwrap();
        let labels: Vec<&str> = list["models"].as_array().unwrap().iter().filter_map(|m| m["label"].as_str()).collect();
        assert_eq!(labels, (1..=25).map(|i| format!("GPT-{i}")).collect::<Vec<_>>(), "from {at}");
        assert_eq!(switch(&hub, "t1", &json!({"model": "GPT-21"})).unwrap()["ok"], true);
        assert!(has(&dir, "model=20"), "from {at}");
    }
}

/// Bug: Codex takes the keys down its list one by one. A look between two of them counted as the
/// next rows: "GPT-5.6-Sol isn't in the agent's list any more."
#[test]
fn a_list_is_not_turned_while_only_its_cursor_moves() {
    let (dir, hub, keys) = agent("long-slow", "agent=codex\nlong=12\nmodel=0\nslow=1\nlag=300");
    let list = choices(&hub, "t1").unwrap();
    assert_eq!((list["models"].as_array().unwrap().len(), &list["fresh"]), (12, &json!(true)));
    let done = switch(&hub, "t1", &json!({"model": "GPT-9"}));
    assert!(done.is_ok() && has(&dir, "model=8"), "{done:?} {}", keys());
}

/// Bug: the first look at the list of an agent that had just started now and then failed.
#[test]
fn a_list_that_doesn_t_open_at_first_is_asked_for_again() {
    let (_dir, hub, _) = agent("choices-deaf", "agent=claude\ndeaf=2");
    assert_eq!(choices(&hub, "t1").unwrap()["models"].as_array().unwrap().len(), 5);
}

#[test]
fn a_model_that_is_gone_closes_the_picker_again() {
    let (dir, hub, _) = agent("switch-gone", "agent=claude");
    let e = switch(&hub, "t1", &json!({"model": "Opus 4"})).unwrap_err();
    assert!(e.contains("Opus 4"), "{e}");
    assert!(has(&dir, "at=") && has(&dir, "model=4"));
}

#[test]
fn keys_from_the_chat_wait_out_a_switch() {
    let (_dir, hub, keys) = agent("switch-keys", "agent=claude");
    let s = hub.existing("t1").unwrap();
    let alone = s.menu.write().unwrap();
    assert_eq!(crate::press(&hub, "t1", &json!({"op": "keys", "keys": ["x"]})), Err(BUSY.into()));
    drop(alone);
    crate::press(&hub, "t1", &json!({"op": "keys", "keys": ["x"]})).unwrap();
    assert_eq!(keys(), "x");
}

#[test]
fn a_name_from_the_transcript_is_the_row_that_says_the_most_of_it() {
    let row = |label: &str, desc: &str| Model { label: label.into(), desc: desc.into(), efforts: None };
    let list = Choices {
        models: vec![
            row("Default (recommended)", "Opus 5.6 · For complex work"),
            row("Opus", "Opus 5.6 · For complex work"),
            row("Opus 5", ""),
            row("mock-astra [yzmock]", "default"),
            row("mock-astra-fast [yzmock]", ""),
        ],
        ..Choices::default()
    };
    let named = |n: &str| list.named(n).map(|m| m.label.as_str());
    assert_eq!(named("claude-opus-5-6"), Some("Opus"));
    assert_eq!(named("claude-opus-5"), Some("Opus 5"));
    assert_eq!(named("mock-astra-fast"), Some("mock-astra-fast [yzmock]"));
    assert_eq!(named("gpt-6"), None);
    // The row chosen here counts while the agent names its model.
    let now = |m: &str| Pair { model: Some(m.into()), effort: None };
    let row = |name: &str, picked: &str| list.current(&now(name), Some(picked)).model;
    assert_eq!(row("Opus 5.6", "Default (recommended)").as_deref(), Some("Default (recommended)"));
    assert_eq!(row("mock-astra", "Default (recommended)").as_deref(), Some("mock-astra [yzmock]"));
}

/// Bug: a list that took over 400 ms to open got a "/" typed into it, and the switch failed.
#[test]
fn a_slow_agent_s_list_is_waited_for() {
    for stall in [300, 600, 1000, 1800] {
        let (dir, hub, _) = agent(&format!("slow-{stall}"), &format!("agent=claude\nstall={stall}"));
        let done = switch(&hub, "t1", &json!({"model": "Sonnet 5.6"}));
        assert_eq!(done.map(|d| d["model"].clone()), Ok(json!("Sonnet 5.6")), "{stall} ms");
        assert!(has(&dir, "model=3") && has(&dir, "at=") && has(&dir, "draft="), "{stall} ms");
    }
}

/// Bug: a redraw slower than 60 ms was taken for the end of the scale: the levels came out in
/// another order, and stayed so.
#[test]
fn a_slow_redraw_changes_neither_the_levels_nor_the_one_taken() {
    let (dir, hub, _) = agent("levels-lag", "agent=claude\nlag=80");
    assert_eq!(choices(&hub, "t1").unwrap()["efforts"], json!(["low", "medium", "high", "xhigh", "max"]));
    assert!(has(&dir, "effort=medium"));
    for want in ["max", "low", "high"] {
        assert_eq!(switch(&hub, "t1", &json!({"effort": want})).unwrap()["effort"], want);
        assert!(has(&dir, &format!("effort={want}")));
    }
    // The end of the scale is the nearest to one that isn't on it.
    assert_eq!(switch(&hub, "t1", &json!({"effort": "ultra"})).unwrap()["effort"], "max");
}

/// Bug: after Max the status line still shows the old level for seconds. That level chosen then
/// was taken for the one it had: the button said Low, Codex stayed on Max.
#[test]
fn the_last_choice_wins_while_the_status_line_is_behind() {
    let (dir, hub, _) = agent("switch-played", "agent=codex\nmodel=0\neffort=low\nplay=2500");
    let _view = watching(&hub.existing("t1").unwrap());
    hub.look("t1", Duration::from_secs(2));
    until(|| hub.now("t1").0.effort.is_some());
    choices(&hub, "t1").unwrap();
    assert_eq!(switch(&hub, "t1", &json!({"effort": "max"})).unwrap()["effort"], "max");
    assert_eq!(choices(&hub, "t1").unwrap()["current"]["effort"], "max");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(choices(&hub, "t1").unwrap()["current"]["effort"], "max", "read from the screen meanwhile");
    assert_eq!(switch(&hub, "t1", &json!({"effort": "low"})).unwrap()["effort"], "low");
    assert!(has(&dir, "effort=low"));
}

/// Bug: with a status line that doesn't name the model the button went back to the old one.
#[test]
fn what_was_confirmed_stays_where_the_status_line_can_t_say_it() {
    let (_dir, hub, _) = agent("switch-unnamed", "agent=codex\nmodel=0\nfoot=100% context left");
    choices(&hub, "t1").unwrap();
    let _view = watching(&hub.existing("t1").unwrap());
    for change in [json!({"model": "GPT-6-Luna"}), json!({"effort": "high"})] {
        switch(&hub, "t1", &change).unwrap();
        std::thread::sleep(Duration::from_millis(300));
    }
    assert_eq!(choices(&hub, "t1").unwrap()["current"], json!({"model": "GPT-6-Luna", "effort": "high"}));
}

/// Bug: back on the model from before the pick, the picker still ticked the picked one.
#[test]
fn a_pick_that_was_undone_in_the_terminal_is_not_ticked() {
    let (_dir, hub, _) = agent("switch-undone", "agent=codex\nmodel=0");
    choices(&hub, "t1").unwrap();
    let mut view = watching(&hub.existing("t1").unwrap());
    let current = || choices(&hub, "t1").unwrap()["current"]["model"].clone();
    switch(&hub, "t1", &json!({"model": "GPT-6-Luna"})).unwrap();
    assert_eq!(current(), "GPT-6-Luna");
    // The status line has it.
    let mut said = String::new();
    while serde_json::from_str::<Value>(&said).is_ok_and(|v| v["screen"]["model"] != "GPT-6-Luna") || said.is_empty() {
        said.clear();
        view.read_line(&mut said).unwrap();
    }
    for k in ["/", "m", "o", "d", "e", "l", "enter", "1", "s"] {
        hub.rpc("terminal.keys", json!({"terminal": "t1", "keys": [k]})).unwrap();
    }
    hub.look("t1", Duration::from_secs(2));
    until(|| current() == "GPT-6.3-Astra");
}

fn until(ok: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !ok() {
        assert!(Instant::now() < end, "it never came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Bug: a model outside pi's scope was listed, once the person had seen it, and couldn't be chosen.
#[test]
fn a_model_outside_pi_s_scope_is_found_on_its_other_page() {
    let (dir, hub, _) = agent("pi-scope", "agent=pi\nmodel=0\nscoped=2");
    let labels = |list: &Value| list["models"].as_array().unwrap().len();
    let list = choices(&hub, "t1").unwrap();
    assert_eq!((labels(&list), &list["current"]["model"]), (2, &json!("gpt-6 [mock]")));
    assert_eq!(switch(&hub, "t1", &json!({"model": "mock-a [mock]"})).unwrap()["model"], "mock-a [mock]");
    assert!(has(&dir, "model=2") && has(&dir, "at="));
    let e = switch(&hub, "t1", &json!({"model": "gone [mock]"})).unwrap_err();
    assert!(e.ends_with(UNLISTED), "{e}");
    assert!(has(&dir, "at="));
    // The one it has is among those listed.
    let list = choices(&hub, "t1").unwrap();
    assert_eq!((labels(&list), &list["current"]["model"]), (4, &json!("mock-a [mock]")));
}

/// Bug: a model without levels was offered those of the others, and choosing one failed.
#[test]
fn a_model_without_levels_has_none_in_the_list() {
    let (dir, hub, _) = agent("bare-pi", "agent=pi\nmodel=0\nbare=3");
    choices(&hub, "t1").unwrap();
    let done = switch(&hub, "t1", &json!({"model": "mock-n [mock]"})).unwrap();
    assert_eq!(said(&done), json!(["mock-n [mock]", null, [], null]));
    let list = choices(&hub, "t1").unwrap();
    assert_eq!((&list["models"][3]["efforts"], &list["efforts"]), (&json!([]), &json!([])));
    assert!(list["models"][1]["efforts"].is_null(), "not looked at");
    assert_eq!(switch(&hub, "t1", &json!({"effort": "low"})), Err(NO_LEVELS.into()));
    assert!(has(&dir, "at="));
    let (_dir, hub, _) = agent("bare-claude", "agent=claude\nbare=3");
    choices(&hub, "t1").unwrap();
    assert_eq!(switch(&hub, "t1", &json!({"model": "Sonnet 5.6"})).unwrap()["effort"], Value::Null);
    assert_eq!(choices(&hub, "t1").unwrap()["models"][3]["efforts"], json!([]));
}

/// The levels a session began without are read with the first model that has some.
#[test]
fn levels_are_learnt_with_the_first_model_that_has_them() {
    for (set, model) in [("agent=claude\nmodel=4\nbare=4", "Opus 5.6"), ("agent=pi\nmodel=3\nbare=3", "mock-a [mock]")]
    {
        let (_dir, hub, _) = agent(&format!("learn-{}", &set[6..8]), set);
        assert_eq!(choices(&hub, "t1").unwrap()["efforts"], json!([]), "{set}");
        let done = switch(&hub, "t1", &json!({"model": model})).unwrap();
        assert_eq!(done["effort"], "medium", "{set}");
        assert!(choices(&hub, "t1").unwrap()["efforts"].as_array().unwrap().len() > 3, "{set}");
    }
}

/// Bug: two views that asked at once opened the agent's picker twice.
#[test]
fn two_looks_at_once_are_one() {
    let (_dir, hub, keys) = agent("choices-twice", "agent=claude\nslow=1");
    let lists: Vec<_> = std::thread::scope(|s| {
        let both: Vec<_> = (0..2).map(|_| s.spawn(|| choices(&hub, "t1").unwrap())).collect();
        both.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(lists[0], lists[1]);
    assert_eq!(keys().matches("alt+p").count(), 1);
}

/// Bug: the list was read once an agent and machine, and never again.
#[test]
fn a_list_is_read_again_when_it_may_be_another() {
    let (_dir, hub, keys) = agent("choices-again", "agent=claude");
    choices(&hub, "t1").unwrap();
    let looks = || {
        keys();
        let list = choices(&hub, "t1").unwrap();
        (list["fresh"] == true, keys().contains("alt+p"))
    };
    assert_eq!(looks(), (true, false));
    // Another process there: what is known shows at once, and then its own is read.
    hub.forget_choices("t1", Agent::Claude);
    assert_eq!((looks(), looks(), looks()), ((false, false), (true, true), (true, false)));
    // pi's /scoped-models and /login change it.
    let panel = |line: &str| Shown::Panel(json!({"lines": [line, "x"], "hint": ""}));
    hub.saw("t1", Agent::Claude, &panel("Settings"));
    assert_eq!(looks(), (true, false));
    hub.saw("t1", Agent::Claude, &panel("Model Configuration"));
    assert_eq!((looks(), looks()), ((true, true), (true, false)));
    // The agent has a model that isn't in it. One that never is, is looked for once.
    let named = |model: &str| Some((Pair { model: Some(model.into()), effort: None }, None));
    hub.switched("t1", named("Mystery 9"));
    assert_eq!(looks(), (true, true));
    hub.switched("t1", named("Mystery 9"));
    looks();
    assert_eq!(looks(), (true, false));
}

/// A question the agent asks when its list has closed ends the picker, Esc after Esc doesn't
/// reach its empty box, however slowly it draws.
#[test]
fn a_slow_agent_gets_no_key_more_than_its_pages() {
    let (dir, hub, keys) = agent("close-lag", "agent=codex\nmodel=0\nlag=120");
    choices(&hub, "t1").unwrap();
    assert_eq!(keys().matches("esc").count(), 3);
    assert!(has(&dir, "at="));
}

/// Bug: a page of Codex's read while it was drawn had no keys under it yet, or still the rows of the
/// list before: Enter then saved the model as the person's default, and model names became levels.
#[test]
fn a_page_drawn_in_parts_saves_no_default_and_teaches_no_levels() {
    let (dir, hub, _) = agent("torn", "agent=codex\nmodel=0\ntorn=12");
    let levels = json!(["low", "medium", "high", "xhigh", "max", "ultra"]);
    assert_eq!(choices(&hub, "t1").unwrap()["efforts"], levels);
    let models = ["GPT-6.1 Terra", "GPT-6-Luna", "GPT-6.3-Astra"];
    for i in 0..200 {
        let (model, effort) = (models[i % 3], ["low", "high", "medium", "xhigh"][i % 4]);
        let done = switch(&hub, "t1", &json!({"model": model, "effort": effort})).unwrap();
        assert_eq!((&done["model"], &done["effort"], &done["saved"]), (&json!(model), &json!(effort), &Value::Null));
        assert!(has(&dir, &format!("effort={effort}")) && has(&dir, "default=0") && has(&dir, "draft="), "round {i}");
    }
    for m in choices(&hub, "t1").unwrap()["models"].as_array().unwrap() {
        assert!(m["efforts"].is_null() || m["efforts"] == levels, "{m}");
    }
    let (dir, hub, _) = agent("torn-claude", "agent=claude\ntorn=12");
    for i in 0..40 {
        let model = ["Opus 5.6", "Haiku 5.5"][i % 2];
        switch(&hub, "t1", &json!({"model": model})).unwrap();
        assert!(has(&dir, "default=0") && has(&dir, "at="), "round {i}");
    }
}

/// Bug: without the keys under its list nothing says which one takes a row for this session only,
/// and Enter was pressed.
#[test]
fn a_terminal_too_low_for_the_keys_changes_nothing() {
    for (set, model) in [("agent=codex\nmodel=0", "GPT-6-Luna"), ("agent=claude\nmodel=0", "Haiku 5.5")] {
        let (dir, hub, _) = agent("low", &format!("{set}\nkeyless=1"));
        assert_eq!(switch(&hub, "t1", &json!({"model": model})), Err(LOW.into()));
        assert!(has(&dir, "model=0") && has(&dir, "default=0") && has(&dir, "at=") && has(&dir, "draft="), "{set}");
        assert_eq!(choices(&hub, "t1"), Err(LOW_LIST.into()));
    }
    // Too low for the list itself: it never shows.
    let (_dir, hub, _) = agent("lowest", "agent=agy\ndeaf=99\nrows=8");
    assert_eq!(choices(&hub, "t1"), Err(LOW_LIST.into()));
}

/// Bug: after the first message Codex's levels have no "s": Enter takes one for the session, and the
/// page was taken for one with its keys out of view.
#[test]
fn a_page_whose_enter_is_for_the_session_is_taken_with_enter() {
    let (dir, hub, keys) = agent("nodefault", "agent=codex\nmodel=0\nnodefault=1");
    choices(&hub, "t1").unwrap();
    keys();
    switch(&hub, "t1", &json!({"model": "GPT-6-Luna", "effort": "max"})).unwrap();
    assert!(keys().ends_with(" enter") && has(&dir, "effort=max") && has(&dir, "default=0") && has(&dir, "at="));
}

/// Bug: with the name and Enter typed in one go Codex ran "/mo", and "del" stayed in its box.
#[test]
fn letters_that_come_late_stay_in_no_box() {
    let (dir, hub, keys) = agent("tail", "agent=codex\nmodel=0\ntail=20");
    for i in 0..100 {
        let model = ["GPT-6-Luna", "GPT-6.3-Astra"][i % 2];
        switch(&hub, "t1", &json!({"model": model})).unwrap();
        assert!(has(&dir, "draft=") && has(&dir, "kept="), "round {i}: {}", keys());
    }
}

/// Bug: in a terminal with room for one row the levels of one model of seven were read, and that
/// was taken for all there is.
#[test]
fn a_list_with_one_row_in_view_is_read_to_its_end() {
    let (dir, hub, _) = agent("one-row", "agent=agy\nmodel=3\neffort=low\npage=1");
    let list = choices(&hub, "t1").unwrap();
    let levels = json!(["low", "medium", "high", "xhigh"]);
    assert_eq!((&list["efforts"], &list["fresh"]), (&levels, &json!(true)), "{list}");
    let of = |i: usize| (&list["models"][i]["label"], &list["models"][i]["efforts"]);
    assert_eq!(of(0), (&json!("Gemini Neon"), &levels));
    assert_eq!(of(4), (&json!("Orchestrator"), &json!([])));
    assert_eq!(of(6), (&json!("Claude Sonnet 5.5"), &levels));
    assert!(has(&dir, "model=3") && has(&dir, "at="));
    let done = switch(&hub, "t1", &json!({"model": "Gemini Neon", "effort": "high"})).unwrap();
    assert_eq!(said(&done), json!(["Gemini Neon", "high", levels, null]));
}

/// Bug: Stop had to wait until a list was read or a model changed.
#[test]
fn a_stop_closes_what_was_opened() {
    let (dir, hub, _) = agent("stop", "agent=claude\nstall=700");
    let there = hub.clone();
    let reads = std::thread::spawn(move || choices(&there, "t1"));
    until(|| has(&dir, "queue=alt+p "));
    let t = Instant::now();
    hub.stop_picker("t1");
    assert_eq!(reads.join().unwrap(), Err(STOPPED.into()));
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    assert!(hub.existing("t1").unwrap().menu.try_write().is_ok());
    // One that is asked for after that isn't stopped.
    until(|| {
        let _ = hub.rpc("terminal.read", json!({"terminal": "t1"}));
        has(&dir, "queue=")
    });
    hub.rpc("terminal.keys", json!({"terminal": "t1", "keys": ["esc"]})).unwrap();
    assert!(choices(&hub, "t1").is_ok());
}

#[test]
fn what_an_agent_says_it_was_set_to_is_read_from_its_line() {
    let says = |agent: Agent, line: &str| {
        let (all, last) = told(agent, &format!("{line}\n\n────────\n❯ \n────────\n"));
        assert!(last, "{line}");
        let [t] = <[Told; 1]>::try_from(all).unwrap();
        (t.model.unwrap_or_default(), t.effort.unwrap_or_default(), t.saved)
    };
    let is = |m: &str, e: &str, saved| (m.to_owned(), e.to_owned(), saved);
    let codex = |l: &str| says(Agent::Codex, l);
    assert_eq!(codex("• Model changed to gpt-6-luna low for Default mode."), is("gpt-6-luna", "low", false));
    assert_eq!(
        codex("• Model changed to gpt-6.2-astra xhigh for this\n  session only"),
        is("gpt-6.2-astra", "xhigh", false)
    );
    assert_eq!(codex("• Model changed to gpt-6.2-sol low"), is("gpt-6.2-sol", "low", true));
    let claude = |l: &str| says(Agent::Claude, &format!("❯ /model\n  ⎿  {l}"));
    assert_eq!(
        claude("Set model to Sonnet 5.6 for this session only with high effort"),
        is("Sonnet 5.6", "high", false)
    );
    assert_eq!(claude("Kept model as Sonnet 5.6"), is("Sonnet 5.6", "", false));
    assert_eq!(claude("Set effort level to low (this session only): Quick, straightforward"), is("", "low", false));
    assert_eq!(says(Agent::Agy, "  ⎿  Model set to Gemini Helium (High)").1, "high");
    // Older ones, and one with more under it.
    assert!(!told(Agent::Codex, "• Model changed to gpt-6-luna low\n\n• Done\n\n› ").1);
    assert!(told(Agent::Codex, "• Model changed my mind about it").0.is_empty());
}

#[test]
fn a_model_is_called_as_the_list_has_it() {
    let names = ["Opus 5.6", "Opus 5.6", "Opus 5", "Haiku 5.5", "GPT-6-Luna"].map(str::to_owned);
    let is = |says: &str| spelled(&names, says);
    assert_eq!(is("gpt-6-luna"), "GPT-6-Luna");
    assert_eq!(is("claude-opus-5-6"), "Opus 5.6");
    assert_eq!(is("claude-haiku-5-5-20261001"), "Haiku 5.5");
    assert_eq!(is("haiku"), "Haiku 5.5");
    assert_eq!(is("opus"), "opus", "either of two");
    assert_eq!(is("Mystery 9"), "Mystery 9");
}
