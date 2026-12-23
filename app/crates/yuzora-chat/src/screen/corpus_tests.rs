//! Every captured screen in tests/screens reads as tests/screens/expected.json says, at every width.
//! A case is a dialog in full ("dialog", another at one width under "@54"), a menu that shows as a panel
//! ("open", its first row under "top", other keys of it under "panel") or nothing to answer ("idle"). "ask" is the call as the transcript has it, "command" one to approve; each question
//! is read without it too, and "bare" names what the screen alone can't tell (false: too much). "box" is what
//! the input box holds, "now" the model and effort the footer names.

use crate::agent::Agent;
use crate::ask::Ask;
use crate::chat::{OpenCall, Waiting};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) fn expected() -> Value {
    serde_json::from_str(include_str!("../../tests/screens/expected.json")).unwrap()
}

/// "claude/single-short-54" and so on, and the screen.
pub(crate) fn screens() -> BTreeMap<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/screens");
    let mut out = BTreeMap::new();
    for agent in ["claude", "codex", "pi", "agy"] {
        for f in std::fs::read_dir(root.join(agent)).unwrap() {
            let f = f.unwrap().path();
            let name = f.file_stem().unwrap().to_str().unwrap();
            out.insert(format!("{agent}/{name}"), std::fs::read_to_string(&f).unwrap());
        }
    }
    out
}

/// Questions and approvals in panes too low for them, by case, as the CLIs draw them themselves.
fn low() -> Value {
    serde_json::from_str(include_str!("../../tests/screens/low.json")).unwrap()
}

pub(crate) fn asked(spec: &Value, case: &Value) -> Waiting {
    if let Some(command) = case["command"].as_str() {
        let call = OpenCall { command: Some(command.into()), ..OpenCall::default() };
        return Waiting { calls: vec![call], ..Waiting::default() };
    }
    let Some(name) = case["ask"].as_str() else { return Waiting::default() };
    let mut ask = Ask::of(Some("call"), &json!({"questions": spec["asks"][name]})).unwrap();
    ask.via_message = name == "codex-async";
    Waiting { asks: vec![ask], ..Waiting::default() }
}

/// The dialog without its id and the numbers its options don't have, and with a reason to be stuck
/// as just that.
fn plain(mut v: Value) -> Value {
    if v.is_null() {
        return v;
    }
    for o in v["options"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        if o["n"].is_null() {
            o.remove("n");
        }
    }
    if let Some(o) = v.as_object_mut() {
        if o["cut"].is_null() {
            o.remove("cut");
        }
        assert!(o.remove("id").is_some_and(|id| id.as_str().is_some_and(|s| !s.is_empty())));
        if let Some(why) = o.get_mut("stuck") {
            *why = json!(why.as_str().is_some_and(|s| s.contains(' ')));
        }
    }
    v
}

#[test]
fn every_captured_screen_reads_as_it_is() {
    let spec = expected();
    let mut wrong = Vec::new();
    let mut n = 0;
    for (name, text) in screens() {
        let (case, width) = name.rsplit_once('-').unwrap();
        let agent = Agent::from_program(case.split_once('/').unwrap().0);
        let c = &spec["cases"][case];
        assert!(!c.is_null(), "{case} is in no case");
        let waiting = asked(&spec, c);
        let at = &c[format!("@{width}")];
        let want = if at.is_null() { &c["dialog"] } else { at };
        let mut check = |waiting: &Waiting, bare: bool| {
            n += 1;
            let (prompt, panel) = super::live(agent, &text, waiting, false);
            let ok = if c["idle"] == true || (bare && c["bare"] == "idle") {
                prompt.is_null() && panel.is_null()
            } else if c["open"] == true {
                prompt.is_null()
                    && (panel["lines"].as_array().is_some_and(|l| !l.is_empty())
                        || panel["remaining"].is_f64()
                        || panel["auth"] == true)
                    && c["panel"].as_object().into_iter().flatten().all(|(k, v)| panel.get(k) == Some(v))
                    && c["top"]
                        .as_str()
                        .is_none_or(|t| panel["lines"][0].as_str().is_some_and(|l| l.trim_start().starts_with(t)))
            } else {
                let mut got = plain(prompt.clone());
                let mut want = want.clone();
                let part = bare && c["bare"].as_array().is_some_and(|b| b.contains(&json!("q")));
                if part {
                    let _ = got.as_object_mut().map(|o| o.remove("cut"));
                }
                for key in c["bare"].as_array().into_iter().flatten().filter(|_| bare).filter_map(Value::as_str) {
                    let _ = got.as_object_mut().map(|o| o.remove(key));
                    let _ = want.as_object_mut().map(|o| o.remove(key));
                }
                panel.is_null() && got == want
            };
            if !ok {
                let how = if bare { " (screen only)" } else { "" };
                wrong.push(format!("{name}{how}\n   got {prompt}\n  want {want}\n panel {panel}"));
            }
        };
        check(&waiting, false);
        if !waiting.asks.is_empty() && c["bare"] != false {
            check(&Waiting::default(), true);
        }
    }
    assert!(wrong.is_empty(), "{} of {n} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// A pane too low for a dialog: with the call the question is whole; without it, and in an approval,
/// what is out of view is said, and no scroll cue or line of a command is an answer. With the call only
/// the panes in PANELS leave too little of a dialog to know it by.
#[test]
fn a_dialog_in_a_low_pane_is_whole_or_says_what_it_lacks() {
    const PANELS: [&str; 5] =
        ["claude/q-long 40x9", "codex/q-long-notes 40x9", "pi/rp-tabs2 40x9", "pi/rp-tabs2 100x9", "pi/vg-long 40x9"];
    let mut wrong = Vec::new();
    for (name, case) in low().as_object().unwrap() {
        let agent = Agent::from_program(name.split_once('/').unwrap().0);
        let ask = Ask::of(Some("call"), &json!({"questions": case["ask"]}));
        let at = name.find("tabs").map_or(0, |i| name.as_bytes()[i + 4] as usize - b'1' as usize);
        let question = ask.as_ref().map(|a| a.questions[at].clone());
        let waiting = Waiting { asks: ask.iter().cloned().collect(), ..Waiting::default() };
        for shot in case["shots"].as_array().unwrap() {
            for waiting in [&waiting, &Waiting::default()] {
                let (p, panel) = super::live(agent, shot["s"].as_str().unwrap(), waiting, false);
                let answers = p["options"].as_array().into_iter().flatten().filter(|o| o["role"].is_null());
                let answers: Vec<&str> = answers.filter_map(|o| o["label"].as_str()).collect();
                let said = !p["cut"].is_null() || !p["more"].is_null();
                let ok = match &question {
                    _ if p.is_null() => {
                        let pane = format!("{name} {}x{}", shot["w"], shot["h"]);
                        !panel.is_null()
                            && (waiting.asks.is_empty() && ask.is_some() || PANELS.contains(&pane.as_str()))
                    }
                    None => answers.iter().all(|a| a.starts_with("Yes") || a.starts_with("No")) && !answers.is_empty(),
                    Some(q) => {
                        let all: Vec<&str> = q.options.iter().map(|c| c.label.as_str()).collect();
                        let whole = p["q"] == q.q && answers == all;
                        let part = answers.iter().all(|a| {
                            let letters = |s: &str| s.split_whitespace().collect::<String>();
                            all.iter()
                                .any(|w| letters(a).starts_with(&letters(w)) || letters(w).starts_with(&letters(a)))
                        });
                        whole
                            || waiting.asks.is_empty()
                                && (part && said || whole_text(&p["q"], &q.q) && answers.len() == all.len())
                    }
                };
                if !ok {
                    let how = if waiting.asks.is_empty() { "screen only" } else { "with the call" };
                    wrong.push(format!("{name} {}x{} ({how}): {p}", shot["w"], shot["h"]));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

fn whole_text(seen: &Value, full: &str) -> bool {
    let letters = |s: &str| s.split_whitespace().collect::<String>();
    letters(seen.as_str().unwrap_or("")) == letters(full)
}

#[test]
fn every_captured_input_box_reads_whatever_its_footer() {
    let spec = expected();
    let mut wrong = Vec::new();
    for (name, text) in screens() {
        let c = &spec["cases"][name.rsplit_once('-').unwrap().0];
        let agent = Agent::from_program(name.split_once('/').unwrap().0).unwrap();
        if let Some(want) = c.get("box") {
            let got = json!(super::typed(agent, &text));
            if got != *want {
                wrong.push(format!("{name}: {got}"));
            }
        }
        if let Some(want) = c.get("now") {
            let foot = super::footer(Some(agent), &text);
            let opening = super::opening(&text).filter(|_| agent == Agent::Claude);
            let model = foot["model"].as_str().map(str::to_owned).or(opening.map(|o| o.0));
            let now = model.map_or(Value::Null, |m| json!([m, foot["effort"]]));
            if now != *want {
                wrong.push(format!("{name}: {now}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// A screen read halfway through a redraw, or in a pane too short for it, still reads as something.
#[test]
fn a_captured_screen_reads_without_its_top_or_any_one_row() {
    let spec = expected();
    for (name, text) in screens().into_iter().filter(|(name, _)| name.ends_with("-54")) {
        let case = &spec["cases"][name.strip_suffix("-54").unwrap()];
        let agent = Agent::from_program(name.split_once('/').unwrap().0);
        let waiting = asked(&spec, case);
        let rows: Vec<&str> = text.lines().collect();
        for i in 0..rows.len() {
            for part in [rows[i..].join("\n"), [&rows[..i], &rows[i + 1..]].concat().join("\n")] {
                let (prompt, panel) = super::live(agent, &part, &waiting, true);
                let n = prompt["options"].as_array().map_or(0, Vec::len);
                assert!(prompt["sel"].as_u64().is_none_or(|at| (at as usize) < n), "{name} at {i}: {prompt}");
                assert!(prompt.is_null() || panel.is_null(), "{name} at {i}");
            }
        }
    }
}

/// A capture is of someone's own session: no plan, quota, reset time, address, home folder or list of
/// their servers may stay in it. Names of our own that are as long keep the rows as they were.
#[test]
fn no_capture_has_a_part_of_an_account_in_it() {
    let plans = ["Free", "Pro", "Max", "Team", "Ultra", "Business", "Enterprise", "Plus", "Premium"];
    let mut found = Vec::new();
    let low = low();
    let low = low.as_object().unwrap().iter().flat_map(|(name, case)| {
        let shots = case["shots"].as_array().unwrap().iter();
        shots.map(move |s| (name.clone(), s["s"].as_str().unwrap().to_owned()))
    });
    for (name, text) in screens().into_iter().chain(low) {
        for l in text.lines() {
            let after = |key: &str| l.split_once(key).map(|(_, rest)| rest);
            let plan = ["· Claude ", "Google AI ", "ChatGPT "].iter().filter_map(|k| after(k));
            let plan =
                plan.map(|s| s.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("")).any(|w| plans.contains(&w));
            let quota = after("weekly ")
                .is_some_and(|s| s.contains('%') && !s.starts_with("50%") && !s.starts_with("5%"))
                || after("Weekly limit:").is_some_and(|s| !s.contains(" 50% left"));
            let reset = after("(resets ").is_some_and(|s| !s.starts_with("1:00 PM on 10 Jan"));
            let server = l.contains(": connected (") && !l.contains("• ex");
            let mail =
                l.split_whitespace().any(|w| w.contains('@') && w.contains(".com") && !w.contains("@example.com"));
            let home = ["/Users/", "/home/", "C:\\Users\\"].iter().any(|p| l.contains(p));
            if plan || quota || reset || server || mail || home {
                found.push(format!("{name}: {l}"));
            }
        }
    }
    assert!(found.is_empty(), "{} rows:\n{}", found.len(), found.join("\n"));
}
