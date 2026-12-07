//! The reducer against agent output recorded as JSON-RPC lines
//! (tests/fixtures/*.jsonl), each driven from a Ready session that was just sent a message.

use super::*;
use crate::wire::{self, Incoming};
use serde_json::{Value, json};

/// Plays `lines` into a session that just sent "hi". Our side's answers are
/// not in a recording: a response to us is the turn's end.
fn play(lines: &str) -> Transcript {
    let mut t = Transcript::default();
    assert!(apply(&mut t, Event::Ready));
    assert!(apply(&mut t, Event::Sent("hi".into())));
    for line in lines.lines() {
        let event = match wire::parse(line) {
            Some(Incoming::Response { result: Ok(r), .. }) => {
                Some(Event::TurnEnded(serde_json::from_value(r["stopReason"].clone()).unwrap()))
            }
            Some(incoming) => event_of(&incoming),
            None => None,
        };
        if let Some(e) = event {
            apply(&mut t, e);
        }
    }
    t
}

fn view(t: &Transcript) -> Value {
    serde_json::to_value(t).unwrap()
}

#[test]
fn recorded_turns_fold_into_what_the_view_draws() {
    let table: [(&str, &str, Value); 4] = [
        (
            "text",
            include_str!("../../tests/fixtures/turn-text.jsonl"),
            json!({
                "phase": { "type": "ready" },
                "permission": null,
                "entries": [
                    { "type": "user", "text": "hi" },
                    { "type": "thought", "text": "The user wants a summary. I'll read the README first." },
                    { "type": "agent", "text": "## Summary\n\nYuzora is a **native** workspace for CLI coding agents." },
                ],
            }),
        ),
        (
            "tools",
            include_str!("../../tests/fixtures/turn-tools.jsonl"),
            json!({
                "phase": { "type": "working" },
                "permission": {
                    "id": "0", "tool": "toolu_02", "title": "Edit src/main.rs",
                    "options": [
                        { "id": "allow", "name": "Allow", "kind": "allow_once" },
                        { "id": "allow_always", "name": "Always Allow", "kind": "allow_always" },
                        { "id": "reject", "name": "Reject", "kind": "reject_once" },
                    ],
                },
                "entries": [
                    { "type": "user", "text": "hi" },
                    { "type": "tool", "id": "toolu_01", "title": "Read README.md", "kind": "read", "status": "completed",
                      "paths": ["/w/README.md"], "parts": [{ "type": "text", "text": "# Yuzora\nA native ADE." }] },
                    { "type": "agent", "text": "I'll fix `main`." },
                    { "type": "tool", "id": "toolu_02", "title": "Edit src/main.rs", "kind": "edit", "status": "pending",
                      "paths": ["/w/src/main.rs"],
                      "parts": [{ "type": "diff", "path": "/w/src/main.rs", "old": "fn main() {}\n", "new": "fn main() {\n    println!(\"hi\");\n}\n" }] },
                ],
            }),
        ),
        (
            "plan",
            include_str!("../../tests/fixtures/turn-plan.jsonl"),
            json!({
                "phase": { "type": "ready" },
                "permission": null,
                "entries": [
                    { "type": "user", "text": "hi" },
                    { "type": "plan", "items": [
                        { "text": "Read the README", "status": "completed" },
                        { "text": "Fix main", "status": "completed" },
                        { "text": "Run the tests", "status": "completed" },
                    ] },
                    { "type": "agent", "text": "Working on it." },
                ],
            }),
        ),
        (
            "ignored",
            include_str!("../../tests/fixtures/turn-ignored.jsonl"),
            json!({
                "phase": { "type": "ready" },
                "permission": null,
                "entries": [
                    { "type": "user", "text": "hi" },
                    { "type": "error", "text": "The agent stopped: it reached its token limit." },
                ],
            }),
        ),
    ];
    for (name, lines, want) in table {
        let mut got = view(&play(lines));
        got.as_object_mut().unwrap().remove("rev");
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn rev_moves_only_when_the_view_would_change() {
    let t = play(include_str!("../../tests/fixtures/turn-ignored.jsonl"));
    // Ready, Sent, the turn's end: nothing in between drew anything.
    assert_eq!(t.rev, 3);
    let t = play(include_str!("../../tests/fixtures/turn-text.jsonl"));
    assert_eq!(t.rev, 2 + 5 + 1);
}

#[test]
fn the_phase_is_a_state_machine() {
    let mut t = Transcript::default();
    assert_eq!(status(&t), "starting");
    assert!(!apply(&mut t, Event::Sent("too early".into())), "nothing is sent before the session is ready");
    assert!(!apply(&mut t, Event::TurnEnded(StopReason::EndTurn)));
    assert!(apply(&mut t, Event::Ready));
    assert!(!apply(&mut t, Event::Ready));
    assert_eq!(status(&t), "ready");
    assert!(apply(&mut t, Event::Sent("one".into())));
    assert!(!apply(&mut t, Event::Sent("two".into())), "one turn at a time");
    assert_eq!(status(&t), "working");
    let ask = event_of(&wire::parse(include_str!("../../tests/fixtures/turn-tools.jsonl").lines().last().unwrap()).unwrap()).unwrap();
    assert!(apply(&mut t, ask));
    assert_eq!(status(&t), "asking");
    assert!(apply(&mut t, Event::Answered));
    assert!(!apply(&mut t, Event::Answered));
    assert!(apply(&mut t, Event::TurnFailed("Rate limited".into())));
    assert_eq!(t.phase, Phase::Ready);
    assert_eq!(t.entries.last(), Some(&Entry::Error { text: "Rate limited".into() }));
    assert!(apply(&mut t, Event::Ended(Some("exited with code 1".into()))));
    assert_eq!(status(&t), "ended");
    let rev = t.rev;
    assert!(!apply(&mut t, Event::Ready), "ended is final");
    assert!(!apply(&mut t, Event::Ended(None)));
    assert_eq!((t.rev, t.phase), (rev, Phase::Ended { reason: Some("exited with code 1".into()) }));
}

#[test]
fn an_update_before_its_call_still_gets_a_card_and_chunks_split_around_it() {
    let mut t = Transcript::default();
    let update = |u: Value| Event::Update(serde_json::from_value(u).unwrap());
    apply(&mut t, update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "a" } })));
    apply(&mut t, update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": "x", "status": "failed" })));
    apply(&mut t, update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "b" } })));
    apply(&mut t, update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": "x", "title": "Run tests", "kind": "execute" })));
    assert_eq!(
        view(&t)["entries"],
        json!([
            { "type": "agent", "text": "a" },
            { "type": "tool", "id": "x", "title": "Run tests", "kind": "execute", "status": "failed", "paths": [], "parts": [] },
            { "type": "agent", "text": "b" },
        ])
    );
}
