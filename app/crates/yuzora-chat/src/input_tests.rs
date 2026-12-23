use super::*;
use crate::screen::corpus_tests::{asked, expected, screens};
use crate::screen::dialog::{Hidden, Opt};
use crate::screen::{Shown, read};
use serde_json::json;
use std::time::Instant;

/// Every dialog in the captured screens: its case, the width, the agent and the dialog.
fn dialogs() -> Vec<(String, String, Agent, Dialog)> {
    let spec = expected();
    let mut out = Vec::new();
    for (name, text) in screens() {
        let (case, width) = name.rsplit_once('-').unwrap();
        let agent = Agent::from_program(case.split_once('/').unwrap().0).unwrap();
        let waiting = asked(&spec, &spec["cases"][case]);
        if let Shown::Asked(d) = read(Some(agent), &text, &waiting, false) {
            out.push((case.to_owned(), width.to_owned(), agent, *d));
        }
    }
    out
}

/// The steps in one line, a wait in brackets, but not the one for the cursor: it follows all arrows.
fn told(steps: &Result<Vec<Step>, String>) -> String {
    let one = |s: &Step| {
        Some(match s {
            Step::Keys(keys) => keys.join(" "),
            Step::On(_) => return None,
            Step::Session(_) => "s".into(),
            Step::Typing => "[line]".into(),
            Step::Close(key) => format!("{key} [closed]"),
            Step::At(i) => format!("[question {i}]"),
            Step::Empty(_) => "[taken back]".into(),
            Step::Paste(text) => format!("paste {text}"),
            Step::Message(text) => format!("message {text}"),
        })
    };
    match steps {
        Ok(steps) => steps.iter().filter_map(one).collect::<Vec<_>>().join(" "),
        Err(_) => "refused".into(),
    }
}

/// What each act does on each captured dialog it is about, at every width.
#[test]
fn every_harness_is_answered_with_its_own_keys() {
    let own = || Act::Text("my own".into());
    let table: &[(&str, Act, &str)] = &[
        // Claude Code answers on digits, except in its own line, where they are text.
        ("claude/single-short", Act::Pick(1), "2"),
        ("claude/single-long", Act::Pick(2), "3"),
        ("claude/other-typing", Act::Pick(1), "up 2"),
        ("claude/single-short", own(), "down down down [line] paste my own"),
        ("claude/other-empty", own(), "[line] paste my own"),
        ("claude/multi-before", Act::Toggle(2), "3"),
        ("claude/multi-other-typing", Act::Toggle(3), "up space"),
        ("claude/multi-submit-focused", Act::Toggle(0), "up up up up up space"),
        ("claude/multi-toggled", Act::Submit, "down down down down enter"),
        ("claude/multi-other-typing", Act::Submit, "down enter"),
        ("claude/multi-submit-focused", Act::Submit, "enter"),
        ("claude/tabs-2-multi", Act::Submit, "down down down down enter"),
        // Its own answer emptied is none.
        ("claude/multi-other-typing", Act::Text(String::new()), "[line] [taken back]"),
        ("claude/multi-before", Act::Text(String::new()), "down down down down [line] [taken back]"),
        ("claude/single-short", Act::Text(String::new()), "refused"),
        // vg takes an emptied line on Enter only.
        ("pi/vg-multi-after", Act::Text(String::new()), "up up up up down down down enter [line] enter [taken back]"),
        ("claude/tabs-2-multi", Act::Page(-1), "left"),
        ("claude/tabs-2-multi", Act::Page(1), "right"),
        // Neither its Next nor its own line turns a page: a choice does.
        ("claude/tabs-2-next-focused", Act::Page(1), "up up right"),
        ("claude/tabs-2-next-focused", Act::Page(-1), "up up left"),
        ("claude/tabs-1", Act::Page(-1), "refused"),
        ("claude/tabs-review-answered", Act::Submit, "1"),
        ("claude/tabs-review-answered", Act::Pick(1), "2"),
        ("claude/tabs-review-answered", Act::Page(1), "refused"),
        ("claude/single-short", Act::Cancel, "esc"),
        ("claude/approval-shell", Act::Pick(0), "1"),
        ("claude/approval-amend-typing", Act::Pick(0), "tab [closed] 1"),
        ("claude/approval-amend-typing", own(), "[line] paste my own"),
        ("claude/trust-folder", Act::Pick(1), "down enter"),
        ("claude/approval-plan", Act::Pick(0), "1"),
        ("claude/approval-plan-change", own(), "[line] paste my own"),
        ("claude/menu-model", Act::Pick(0), "up up up up s"),
        ("claude/menu-model", Act::Pick(5), "down enter"),
        ("claude/menu-effort", Act::Pick(4), "right right s"),
        // Codex answers on digits; what is written goes into the notes of its last row.
        ("codex/q1-short-initial", Act::Pick(2), "3"),
        ("codex/q1-notes-typed", Act::Pick(2), "tab [closed] 3"),
        ("codex/q1-short-initial", own(), "down down down tab [line] paste my own"),
        ("codex/q-other-notes-typed", own(), "tab [closed] tab [line] paste my own"),
        // A note stays with the choice it was opened on.
        ("codex/q1-notes-empty", own(), "[line] paste my own"),
        ("codex/q1-notes-typed", own(), "tab [closed] tab [line] paste my own"),
        ("codex/q1-short-initial", Act::Pick(3), "4"),
        ("codex/q1-notes-typed", Act::Submit, "enter"),
        ("codex/q3-multi-2-after-answer", Act::Page(-1), "left"),
        ("codex/q3-confirm-unanswered", Act::Submit, "enter"),
        ("codex/q3-confirm-unanswered", Act::Pick(1), "down enter"),
        ("codex/q1-notes-typed", Act::Cancel, "esc [closed] esc"),
        ("codex/q-async-text", Act::Pick(1), "message Green"),
        ("codex/q-async-text", own(), "message my own"),
        ("codex/approval-shell", Act::Pick(2), "3"),
        ("codex/mcp-form-field2", Act::Pick(1), "2"),
        ("codex/mcp-form-field3-text", Act::Page(-1), "ctrl+p"),
        ("codex/mcp-form-field3-text", Act::Text(String::new()), "enter"),
        ("codex/menu-model", Act::Pick(6), "up enter"),
        ("codex/menu-effort", Act::Pick(3), "down down s"),
        ("codex/menu-effort", Act::Pick(4), "down down down enter"),
        ("codex/menu-effort-advanced", Act::Pick(1), "down s"),
        // pi takes arrows and Enter only. What was picked is gone from its list.
        ("pi/ps-single", Act::Pick(2), "down down enter"),
        ("pi/ps-single", own(), "down down down enter [line] paste my own"),
        ("pi/ps-multi-after1", Act::Toggle(2), "down enter"),
        ("pi/ps-multi-after1", Act::Toggle(1), "refused"),
        ("pi/ps-multi-after1", Act::Submit, "down down down enter"),
        ("pi/ps-tabs-q2", Act::Page(-1), "refused"),
        ("pi/ps-single", Act::Cancel, "esc"),
        ("pi/qn-other-typed", Act::Pick(0), "esc [closed] up up up enter"),
        ("pi/qn-single", own(), "down down down enter [line] paste my own"),
        ("pi/qn-tabs-review", Act::Submit, "enter"),
        ("pi/qn-other-typed", Act::Cancel, "esc [closed] esc"),
        ("pi/vg-single", Act::Pick(1), "up up up up down enter"),
        ("pi/vg-multi-before", Act::Toggle(1), "up up up up down enter"),
        ("pi/vg-multi-after", Act::Submit, "tab [question 1] enter"),
        ("pi/ps-single", Act::Text("a\r\n  b\nc".into()), "down down down enter [line] paste a b c"),
        ("pi/qn-single", Act::Text("a\nb".into()), "down down down enter [line] paste a\nb"),
        ("pi/vg-tabs-q1", Act::Page(1), "right"),
        ("pi/rp-multi-after", Act::Toggle(2), "down space"),
        ("pi/rp-multi-after", Act::Submit, "down down enter"),
        ("pi/rp-single", own(), "down down down [line] paste my own"),
        ("pi/rp-other-typed", Act::Pick(0), "up up up enter"),
        ("pi/rp-tabs-q1", Act::Page(1), "tab"),
        ("pi/ui-confirm", Act::Pick(1), "down enter"),
        ("pi/ui-input-typed", own(), "[line] paste my own"),
        ("pi/ui-editor", own(), "refused"),
        ("pi/ui-editor", Act::Submit, "refused"),
        ("pi/menu-thinking", Act::Pick(1), "up up enter"),
        // agy acts on the digits 1 to 9 at once; Esc skips one question.
        ("agy/single-short", Act::Pick(1), "2"),
        ("agy/twelve-options", Act::Pick(8), "9"),
        ("agy/twelve-options", Act::Pick(9), "down down down down down down down down down enter"),
        ("agy/multi-before", Act::Toggle(1), "2"),
        ("agy/multi-after-toggle", Act::Submit, "enter"),
        ("agy/multi-writein-typing", Act::Submit, "enter"),
        ("agy/multi-writein-typing", Act::Toggle(0), "esc [closed] 1"),
        ("agy/single-short", own(), "4 [line] paste my own"),
        ("agy/writein-typing", own(), "[line] paste my own"),
        ("agy/pages-q2", Act::Page(1), "right"),
        ("agy/pages-q1", Act::Cancel, "esc [question 1] esc [question 2] esc"),
        ("agy/writein-typing", Act::Cancel, "esc [closed] esc"),
        ("agy/approval-shell", Act::Pick(3), "4"),
        ("agy/trust-folder", Act::Pick(1), "down enter"),
        ("agy/approval-shell-amend", Act::Pick(0), "refused"),
        ("agy/hook-ask-question-never-drawn", Act::Pick(0), "refused"),
        ("agy/hook-ask-question-never-drawn", Act::Cancel, "esc"),
        ("agy/menu-model", Act::Pick(4), "down enter"),
        ("agy/menu-effort", Act::Pick(2), "right right enter"),
        ("agy/menu-model-search", own(), "refused"),
    ];
    let dialogs = dialogs();
    for (case, act, keys) in table {
        let seen: Vec<_> = dialogs.iter().filter(|(c, ..)| c == case).collect();
        assert!(!seen.is_empty(), "{case} was not captured");
        for (_, width, agent, d) in seen {
            assert_eq!(told(&plan(*agent, d, act)), *keys, "{case}-{width} {act:?}");
        }
    }
}

/// Tab clears the notes of a Codex question, and arrows move in them.
#[test]
fn codex_goes_to_another_question_past_the_notes_of_this_one() {
    let mut d = Dialog { form: Form::Question, typing: Some("a note".into()), ..Dialog::default() };
    d.page = Some(Page { at: 1, total: 3, ..Page::default() });
    assert_eq!(told(&plan(Agent::Codex, &d, &Act::Page(-1))), "ctrl+p");
    assert_eq!(told(&plan(Agent::Codex, &d, &Act::Page(1))), "ctrl+n");
    d.typing = None;
    assert_eq!(told(&plan(Agent::Codex, &d, &Act::Page(-1))), "left");
}

/// Esc right before another key reads as Alt with it, and one Esc too many opens agy's /rewind.
#[test]
fn no_plan_sends_a_key_right_behind_esc_or_answers_with_what_is_not_there() {
    for (case, width, agent, d) in dialogs() {
        let n = d.options.len();
        let mut acts = vec![Act::Submit, Act::Cancel, Act::Page(1), Act::Page(-1), Act::Text("x".into())];
        acts.extend((0..n).flat_map(|i| [Act::Pick(i), Act::Toggle(i)]));
        for act in acts {
            let steps = plan(agent, &d, &act);
            for s in steps.iter().flatten() {
                if let Step::Keys(keys) = s {
                    let moves = |k: &String| matches!(k.as_str(), "up" | "down" | "left" | "right");
                    assert!(keys.len() == 1 || keys.iter().all(moves), "{case}-{width} {act:?}: a key without a look");
                    assert!(!keys.is_empty(), "{case}-{width} {act:?}");
                    assert!(keys.len() == 1 || !keys.contains(&"esc".into()), "{case}-{width} {act:?}: {keys:?}");
                }
            }
        }
        for act in [Act::Pick(n), Act::Toggle(n)] {
            assert!(plan(agent, &d, &act).is_err(), "{case}-{width} {act:?}");
        }
    }
}

#[test]
fn an_act_is_one_of_the_six_and_whole() {
    for (v, act) in [
        (json!({"pick": 2}), Some(Act::Pick(2))),
        (json!({"toggle": 0}), Some(Act::Toggle(0))),
        (json!({"text": "a"}), Some(Act::Text("a".into()))),
        (json!({"submit": true}), Some(Act::Submit)),
        (json!({"page": -1}), Some(Act::Page(-1))),
        (json!({"cancel": true}), Some(Act::Cancel)),
        (json!({"pick": -1}), None),
        (json!({"page": 2}), None),
        (json!({"submit": false}), None),
        (json!({"pick": 1, "text": "a"}), None),
        (json!({"keys": ["enter"]}), None),
        (Value::Null, None),
    ] {
        assert_eq!(Act::of(&v), act, "{v}");
    }
}

/// A row that isn't numbered, among those of an approval that are, is a line of the command.
#[test]
fn a_line_of_the_command_is_never_an_answer() {
    let row = |label: &str, num| Opt { label: label.into(), num, ..Opt::default() };
    let options = vec![row("x = 1", None), row("Yes, proceed", Some(1)), row("No", Some(2))];
    let d = Dialog { kind: "approval", options, sel: Some(1), ..Dialog::default() };
    let picked = |i| told(&plan(Agent::Codex, &d, &Act::Pick(i)));
    assert_eq!((picked(0), picked(1), picked(2)), ("refused".into(), "1".into(), "2".into()));
}

/// Bug: in a low pane, rows out of view weren't counted: Enter ticked one of them instead of Submit.
#[test]
fn rows_out_of_view_count() {
    let row = |label: &str, num, role| Opt { label: label.into(), num, role, ..Opt::default() };
    let options = vec![row("A", Some(1), None), row("B", Some(2), None), row("Submit", None, Some("submit"))];
    let more = Some(Hidden { above: 0, below: 2 });
    let d = Dialog {
        form: Form::Question,
        kind: "question",
        multi: true,
        options,
        more,
        sel: Some(0),
        ..Dialog::default()
    };
    assert_eq!(told(&plan(Agent::Claude, &d, &Act::Submit)), "down down down down enter");
}

/// pi cuts a dialog at the pane's edge, its cursor too, and doesn't scroll: the rows are counted from
/// the top. One it may have taken already can't be.
#[test]
fn a_cursor_below_the_pane_s_edge_is_moved_from_the_top() {
    let row = |label: &str, role, checked| Opt { label: label.into(), role, checked, ..Opt::default() };
    let options = vec![row("A", None, None), row("B", None, None), row("Own", Some("other"), None)];
    let d = Dialog { form: Form::OneByOne, kind: "question", options, ..Dialog::default() };
    assert_eq!(told(&plan(Agent::Pi, &d, &Act::Pick(1))), "up up up down enter");
    let options = vec![row("A", None, Some(false)), row("B", None, None), row("Done", Some("done"), None)];
    let many = Dialog { options, multi: true, sel: Some(0), ..d.clone() };
    assert_eq!(told(&plan(Agent::Pi, &many, &Act::Toggle(0))), "enter");
    let e = plan(Agent::Pi, &many, &Act::Toggle(1)).unwrap_err();
    assert!(e.contains("too low"), "{e}");
    // The last rows are always there.
    assert_eq!(told(&plan(Agent::Pi, &many, &Act::Submit)), "down down down enter");
    // The row it goes to may be under the edge as well, but not another one.
    let from = Dialog { sel: Some(0), ..d };
    let steps = plan(Agent::Pi, &from, &Act::Pick(1)).unwrap();
    let to = |sel| {
        let moved = Dialog { sel, ..from.clone() };
        does(&from, steps.clone(), move |shows, k| *shows = (k == "down").then(|| moved.clone())).1
    };
    assert_eq!((to(None), to(Some(2))), ("down enter".into(), "down".into()));
}

type Reacts<'a> = Box<dyn FnMut(&mut Option<Dialog>, &str) + 'a>;

/// A terminal that shows a dialog, and changes with what is typed as `reacts` says.
struct Fake<'a> {
    shows: Option<Dialog>,
    reacts: Reacts<'a>,
    typed: Vec<String>,
    stopped: bool,
}

impl Terminal for Fake<'_> {
    fn read(&mut self) -> Result<Option<Dialog>, String> {
        Ok(self.shows.clone())
    }
    fn keys(&mut self, keys: &[String]) -> Result<(), String> {
        for k in keys {
            self.typed.push(k.clone());
            (self.reacts)(&mut self.shows, k);
        }
        Ok(())
    }
    fn paste(&mut self, text: &str) -> Result<(), String> {
        self.typed.push(format!("<{text}>"));
        (self.reacts)(&mut self.shows, &format!("<{text}>"));
        Ok(())
    }
    fn stopped(&self) -> bool {
        self.stopped
    }
    fn patience(&self) -> Duration {
        Duration::from_millis(500)
    }
}

/// What `steps` do to `d` in a terminal: how they end, what was typed, and what had to leave the line.
fn does(
    d: &Dialog,
    steps: Vec<Step>,
    reacts: impl FnMut(&mut Option<Dialog>, &str),
) -> (Result<(), String>, String, Option<String>) {
    let mut t = Fake { shows: Some(d.clone()), reacts: Box::new(reacts), typed: Vec::new(), stopped: false };
    let mut left = None;
    let done = run(d, steps, &mut t, &mut left);
    (done, t.typed.join(" "), left)
}

fn open_line(text: Option<&str>) -> Dialog {
    Dialog { form: Form::Question, kind: "question", typing: text.map(str::to_owned), ..Dialog::default() }
}

fn approval() -> Dialog {
    Dialog { kind: "approval", q: "rm -rf build".into(), typing: Some(String::new()), ..Dialog::default() }
}

/// The line as every harness has it: it takes a paste, ctrl+u empties a row, Enter closes the question.
fn line(shows: &mut Option<Dialog>, typed: &str) {
    let Some(d) = shows else { return };
    match typed {
        "enter" => *shows = None,
        "ctrl+u" => {
            let text = d.typing.take().unwrap_or_default();
            let rest = if text.ends_with('\n') {
                &text[..text.len() - 1]
            } else {
                &text[..text.rfind('\n').map_or(0, |i| i + 1)]
            };
            d.typing = Some(rest.to_owned());
        }
        text => d.typing = d.typing.take().map(|t| t + text.trim_matches(['<', '>'])),
    }
}

fn say(text: &str) -> Vec<Step> {
    vec![Step::Typing, Step::Paste(text.into())]
}

#[test]
fn text_goes_only_into_an_open_and_empty_line() {
    assert_eq!(does(&open_line(Some("")), say("my own"), line), (Ok(()), "<my own> enter".into(), None));
    let (done, typed, left) = does(&open_line(Some("one\ntwo")), say("my own"), line);
    assert_eq!((done, typed.as_str()), (Ok(()), "ctrl+u ctrl+u ctrl+u <my own> enter"));
    assert_eq!(left.as_deref(), Some("one\ntwo"), "what stood there isn't lost");
    let (done, typed, _) = does(&open_line(Some("stays")), say("my own"), |_, _| {});
    assert!(done.is_err());
    assert_eq!(typed, "ctrl+u", "cleared once, nothing pasted behind it");
    let (done, typed, _) = does(&open_line(None), say("my own"), line);
    assert!(done.is_err() && typed.is_empty());
}

/// Bug: a text for one question was typed, with its Enter, into the approval that had come up.
#[test]
fn nothing_goes_into_a_dialog_that_came_up_meanwhile() {
    // Before the paste, and between the paste and its Enter.
    let mut t = Fake { shows: Some(approval()), reacts: Box::new(line), typed: Vec::new(), stopped: false };
    assert_eq!(run(&open_line(Some("")), vec![Step::Paste("Apache".into())], &mut t, &mut None), Err(GONE.into()));
    assert!(t.typed.is_empty());
    let (done, typed, _) = does(&open_line(Some("")), say("Apache"), |shows, _| *shows = Some(approval()));
    assert_eq!((done, typed.as_str()), (Err(GONE.into()), "<Apache>"));
    // An approval has a line of its own to type in: it isn't the one the text is for.
    let (done, typed, _) =
        does(&open_line(None), [vec![key("tab")], say("Apache")].concat(), |shows, _| *shows = Some(approval()));
    assert!(done.is_err());
    assert_eq!(typed, "tab");
    // Nor does a key that decides.
    let row = |label: &str| Opt { label: label.into(), ..Opt::default() };
    let d = Dialog { options: vec![row("A"), row("B")], sel: Some(0), ..Dialog::default() };
    let steps = plan(Agent::Pi, &d, &Act::Pick(1)).unwrap();
    let (done, typed, _) = does(&d, steps.clone(), |shows, _| *shows = Some(approval()));
    assert_eq!((done, typed.as_str()), (Err(GONE.into()), "down"));
    // And not while the cursor is on another row.
    let (done, typed, _) = does(&d, steps, |_, _| {});
    assert!(done.is_err());
    assert_eq!(typed, "down");
}

/// Bug: text the program never took was waited for, up to a minute.
#[test]
fn text_that_is_not_taken_is_given_up_in_time() {
    let at = Instant::now();
    let (done, typed, _) = does(&open_line(Some("")), say("Apache"), |_, _| {});
    // It may still take it: the text isn't handed back.
    assert!(done == Err(SILENT.into()) && at.elapsed() < Duration::from_secs(3));
    assert_eq!(typed, "<Apache> x backspace", "and no Enter");
    // One that takes keys has dropped it.
    let (done, typed, _) = does(&open_line(Some("")), say("Apache"), |shows, k| match k {
        "backspace" => *shows = Some(open_line(Some(""))),
        "<Apache>" => {}
        k => line(shows, k),
    });
    assert!(done.unwrap_err().contains("didn't take"));
    assert_eq!(typed, "<Apache> x backspace");
}

/// Bug: an answer whose Enter was slow was said to have failed, and the question was answered with it.
/// One that the line keeps is out of it before it is handed back.
#[test]
fn an_answer_is_said_to_have_failed_only_when_it_did() {
    // The Enter counts once the "x" behind it has gone in: the program was busy.
    let mut entered = false;
    let (done, typed, _) = does(&open_line(Some("")), say("Apache"), |shows, k| match k {
        "enter" => entered = true,
        "x" if entered => *shows = None,
        "backspace" => {}
        k => line(shows, k),
    });
    assert_eq!((done, typed.as_str()), (Ok(()), "<Apache> enter x backspace"));
    let mut held = String::new();
    let (done, typed, _) = does(&open_line(Some("")), say("Apache"), |shows, k| {
        match k {
            "enter" | "ctrl+e" => {}
            "backspace" => drop(held.pop()),
            "ctrl+u" => held.clear(),
            k => held.push_str(k.trim_matches(['<', '>'])),
        }
        *shows = Some(open_line(Some(&held)));
    });
    assert!(done.unwrap_err().contains("left the text"));
    assert_eq!(typed, "<Apache> enter x backspace ctrl+e ctrl+u ctrl+u");
}

/// pi writes an answer under the pane's edge: nothing of it shows, and the question closing tells.
#[test]
fn an_answer_goes_into_a_line_below_the_edge() {
    let d = Dialog { form: Form::OneByOne, kind: "question", blind: true, ..Dialog::default() };
    let (done, typed, _) = does(&d, say("Apache"), |shows, k| {
        if k == "enter" {
            *shows = None;
        }
    });
    assert_eq!((done, typed.as_str()), (Ok(()), "<Apache> enter"));
    assert_eq!(does(&d, say("Apache"), |_, _| {}).0, Err(SILENT.into()));
}

/// Bug: a list half drawn, without its hint, was taken with Enter, which saves the model as the default.
#[test]
fn a_model_is_never_taken_as_the_default() {
    let list = |session, sel| Dialog {
        kind: "effort",
        q: "Select Reasoning Level".into(),
        options: ["Low", "High"].map(|l| Opt { label: l.into(), ..Opt::default() }).into(),
        sel: Some(sel),
        picker: crate::screen::dialog::Picker { selector: Some("effort"), session, ..Default::default() },
        ..Dialog::default()
    };
    for agent in [Agent::Claude, Agent::Codex] {
        let steps = plan(agent, &list(None, 0), &Act::Pick(1)).unwrap();
        let (done, typed, _) = does(&list(None, 0), steps.clone(), |shows, _| *shows = Some(list(None, 1)));
        assert_eq!((done, typed.as_str()), (Err(NOT_FOR_SESSION.into()), "down"));
        // Drawn whole, it names the key.
        for key in ["s", "enter"] {
            let (done, typed, _) = does(&list(None, 0), steps.clone(), |shows, _| *shows = Some(list(Some(key), 1)));
            assert_eq!((done, typed), (Ok(()), format!("down {key}")));
        }
    }
    assert_eq!(told(&plan(Agent::Pi, &list(None, 0), &Act::Pick(1))), "down enter");
}

/// Bug: a request whose marked row was out of view was taken by an Enter.
#[test]
fn a_request_whose_mark_does_not_show_is_only_refused() {
    let options = ["Yes", "No"].map(|l| Opt { label: l.into(), ..Opt::default() }).into();
    for form in [Form::List, Form::OneByOne, Form::Tabbed] {
        let d = Dialog { kind: "approval", form, options: Vec::clone(&options), ..Dialog::default() };
        assert_eq!(plan(Agent::Pi, &d, &Act::Pick(1)), Err(LOW.into()));
        assert_eq!(told(&plan(Agent::Pi, &d, &Act::Cancel)), "esc");
        // It went out of view on the way there.
        let seen = Dialog { sel: Some(0), ..d.clone() };
        let steps = plan(Agent::Pi, &seen, &Act::Pick(1)).unwrap();
        let (done, typed, _) = does(&seen, steps, |shows, _| *shows = Some(d.clone()));
        assert!(done.is_err());
        assert_eq!(typed, "down");
    }
}

#[test]
fn own_words_for_a_question_without_a_line_for_them_say_what_to_do() {
    let d = Dialog { kind: "question", form: Form::Rpiv, multi: true, sel: Some(0), ..Dialog::default() };
    let e = plan(Agent::Pi, &d, &Act::Text("my own".into())).unwrap_err();
    assert_eq!(e, "Choose an answer before sending a message.");
}

#[test]
fn an_answer_the_person_gave_up_goes_no_further() {
    let mut t = Fake { shows: Some(open_line(Some(""))), reacts: Box::new(line), typed: Vec::new(), stopped: true };
    assert!(run(&open_line(Some("")), say("Apache"), &mut t, &mut None).is_err());
    assert!(t.typed.is_empty());
}

/// Bug: back on a question of Codex' with a note, the first Tab only went into the note, and the text
/// was refused or the note lost.
#[test]
fn codex_s_notes_are_closed_with_as_many_tabs_as_they_take() {
    for entered in [true, false] {
        let mut tabs = 0;
        let (done, typed, left) = does(&open_line(Some("old")), vec![Step::Close("tab"), key("3")], |shows, k| {
            tabs += usize::from(k == "tab");
            if tabs == if entered { 1 } else { 2 } {
                *shows = Some(open_line(None));
            }
        });
        assert_eq!((done, left.as_deref()), (Ok(()), Some("old")));
        assert_eq!(typed, if entered { "tab 3" } else { "tab tab 3" });
    }
}

/// Bug: back on a question of Codex' with a note, its old note went along with another choice, and
/// Cancel only cleared it.
#[test]
fn an_old_note_of_codex_s_is_cleared_first() {
    let row = |label: &str, num, role, desc: &str| Opt {
        label: label.into(),
        num,
        role,
        desc: desc.into(),
        ..Opt::default()
    };
    let options = vec![row("A", Some(1), None, "a"), row("None of the above", Some(2), Some("other"), "old")];
    let d = Dialog { form: Form::Question, kind: "question", options, sel: Some(1), ..Dialog::default() };
    assert_eq!(told(&plan(Agent::Codex, &d, &Act::Pick(0))), "esc [taken back] 1");
    assert_eq!(told(&plan(Agent::Codex, &d, &Act::Cancel)), "esc [taken back] esc");
    let (done, typed, _) =
        does(&d, plan(Agent::Codex, &d, &Act::Pick(0)).unwrap(), |shows, k| match (k, shows.as_mut()) {
            ("esc", Some(d)) => d.options[1].desc.clear(),
            _ => *shows = None,
        });
    assert_eq!((done, typed.as_str()), (Ok(()), "esc 1"));
    // The note of the choice itself goes with it: closing the notes would clear it.
    let mut noted = d.clone();
    noted.options[1].desc.clear();
    noted.options[0].note = Some("old".into());
    assert_eq!(told(&plan(Agent::Codex, &noted, &Act::Pick(0))), "up enter");
    assert_eq!(told(&plan(Agent::Codex, &noted, &Act::Pick(1))), "esc [taken back] 2");
    (noted.sel, noted.typing) = (Some(0), Some("old".into()));
    assert_eq!(told(&plan(Agent::Codex, &noted, &Act::Pick(0))), "enter");
    assert_eq!(told(&plan(Agent::Codex, &noted, &Act::Pick(1))), "tab [closed] 2");
    // Words for another row than the one whose line is open.
    let on = Act::of(&json!({"text": "new", "on": 1})).unwrap();
    assert_eq!(told(&plan(Agent::Codex, &noted, &on)), "tab [closed] down tab [line] paste new");
    let on = Act::of(&json!({"text": "new", "on": 0})).unwrap();
    assert_eq!(told(&plan(Agent::Codex, &noted, &on)), "tab [closed] tab [line] paste new");
    // Claude Code's own row says what is written there as well: that is no note.
    assert_eq!(told(&plan(Agent::Claude, &d, &Act::Pick(0))), "1");
}

/// A list longer than the pane shows other rows once its cursor moves; it is the same list.
#[test]
fn a_list_that_scrolls_is_still_the_same() {
    let row = |label: &str| Opt { label: label.into(), ..Opt::default() };
    let shows = |from: usize, sel| Dialog {
        kind: "menu",
        q: "Resume".into(),
        options: (from..from + 3).map(|i| row(&format!("r{i}"))).collect(),
        sel: Some(sel),
        ..Dialog::default()
    };
    let steps = plan(Agent::Codex, &shows(0, 0), &Act::Pick(2)).unwrap();
    let (done, typed, _) = does(&shows(0, 0), steps, |now, k| *now = (k == "down").then(|| shows(1, 1)));
    assert_eq!((done, typed.as_str()), (Ok(()), "down down enter"));
}
