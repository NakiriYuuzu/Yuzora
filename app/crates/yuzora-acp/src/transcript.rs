//! What the ACP view shows of a session, and the one function that changes it.
//!
//! [`apply`] folds an [`Event`] into a [`Transcript`]: the session turns
//! every line from the agent, and every step of its own, into an event, so
//! this file is the whole of what a session's view can look like. Each event
//! that changes the transcript bumps `rev`, which is what the view waits on.

use serde::Serialize;

use crate::wire::{
    ContentBlock, Incoming, OptionKind, PermissionRequest, PlanEntry, PlanStatus, SessionUpdate, StopReason, ToolCallContent,
    ToolCallFields, ToolKind, ToolStatus,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Transcript {
    pub rev: u64,
    pub phase: Phase,
    pub entries: Vec<Entry>,
    pub permission: Option<PermissionAsk>,
}

/// Where the session is. `Ended` is final: a restart is a new session.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Phase {
    /// The agent is starting: `initialize` and `session/new` are on their way.
    #[default]
    Starting,
    /// Waiting for the person's next message.
    Ready,
    /// A turn is running (`session/prompt` has no answer yet).
    Working,
    Ended { reason: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Entry {
    User { text: String },
    /// Markdown.
    Agent { text: String },
    Thought { text: String },
    Tool(ToolCall),
    Plan { items: Vec<PlanItem> },
    /// A turn that failed or stopped short, in words.
    Error { text: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolCall {
    pub id: String,
    pub title: String,
    pub kind: ToolKind,
    pub status: ToolStatus,
    /// The files it works on (`locations`).
    pub paths: Vec<String>,
    pub parts: Vec<ToolPart>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolPart {
    Text { text: String },
    /// `old` is None for a new file.
    Diff { path: String, old: Option<String>, new: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanItem {
    pub text: String,
    pub status: PlanStatus,
}

/// The agent waits for the person to pick one of `options` for tool call `tool`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PermissionAsk {
    /// The request's JSON-RPC id: an answer names it, so a click on a card
    /// that was already answered can't answer the one after it.
    pub id: String,
    pub tool: String,
    pub title: String,
    pub options: Vec<PermissionOption>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PermissionOption {
    pub id: String,
    pub name: String,
    pub kind: OptionKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `session/new` answered.
    Ready,
    /// The person sent a message: a turn starts.
    Sent(String),
    Update(SessionUpdate),
    /// A permission request, by its JSON-RPC id.
    Asked { id: String, ask: PermissionRequest },
    /// The open permission request was answered (or cancelled).
    Answered,
    TurnEnded(StopReason),
    /// `session/prompt` failed; the session goes on.
    TurnFailed(String),
    /// The agent is gone (it exited, failed to start, or was closed).
    Ended(Option<String>),
}

/// The event a line from the agent stands for on its own: a session update
/// or a permission request (None for anything else, or one that doesn't
/// parse). Answers to our requests depend on what was asked: the session maps those.
pub fn event_of(incoming: &Incoming) -> Option<Event> {
    match incoming {
        Incoming::Notification { method, params } if method == "session/update" => {
            serde_json::from_value(params.get("update")?.clone()).ok().map(Event::Update)
        }
        Incoming::Request { id, method, params } if method == "session/request_permission" => {
            let id = match id {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            serde_json::from_value(params.clone()).ok().map(|ask| Event::Asked { id, ask })
        }
        _ => None,
    }
}

/// How the pane header shows the session: one word.
pub fn status(t: &Transcript) -> &'static str {
    match (&t.phase, &t.permission) {
        (Phase::Ended { .. }, _) => "ended",
        (_, Some(_)) => "asking",
        (Phase::Starting, _) => "starting",
        (Phase::Ready, _) => "ready",
        (Phase::Working, _) => "working",
    }
}

/// Folds `event` in; true when the transcript changed (and `rev` moved).
pub fn apply(t: &mut Transcript, event: Event) -> bool {
    if matches!(t.phase, Phase::Ended { .. }) {
        return false;
    }
    let changed = match event {
        Event::Ready => {
            let starting = t.phase == Phase::Starting;
            if starting {
                t.phase = Phase::Ready;
            }
            starting
        }
        Event::Sent(text) => {
            let ready = t.phase == Phase::Ready;
            if ready {
                t.phase = Phase::Working;
                t.entries.push(Entry::User { text });
            }
            ready
        }
        Event::Update(update) => update_entries(&mut t.entries, update),
        Event::Asked { id, ask } => {
            let tool = ask.tool_call.tool_call_id.clone();
            patch_tool(&mut t.entries, &ask.tool_call);
            let title = t
                .entries
                .iter()
                .rev()
                .find_map(|e| match e {
                    Entry::Tool(c) if c.id == tool => Some(c.title.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let options = ask
                .options
                .into_iter()
                .map(|o| PermissionOption { id: o.option_id, name: o.name, kind: o.kind })
                .collect();
            t.permission = Some(PermissionAsk { id, tool, title, options });
            true
        }
        Event::Answered => t.permission.take().is_some(),
        Event::TurnEnded(reason) => {
            let working = t.phase == Phase::Working;
            if working {
                t.phase = Phase::Ready;
                t.permission = None;
                let note = match reason {
                    StopReason::EndTurn | StopReason::Cancelled | StopReason::Other => None,
                    StopReason::MaxTokens => Some("The agent stopped: it reached its token limit."),
                    StopReason::MaxTurnRequests => Some("The agent stopped: it reached its limit of requests in one turn."),
                    StopReason::Refusal => Some("The agent refused to go on."),
                };
                if let Some(text) = note {
                    t.entries.push(Entry::Error { text: text.into() });
                }
            }
            working
        }
        Event::TurnFailed(text) => {
            if t.phase == Phase::Working {
                t.phase = Phase::Ready;
            }
            t.permission = None;
            t.entries.push(Entry::Error { text });
            true
        }
        Event::Ended(reason) => {
            t.phase = Phase::Ended { reason };
            t.permission = None;
            true
        }
    };
    if changed {
        t.rev += 1;
    }
    changed
}

fn update_entries(entries: &mut Vec<Entry>, update: SessionUpdate) -> bool {
    match update {
        SessionUpdate::UserMessageChunk { content } => append(entries, content, |e| match e {
            Entry::User { text } => Some(text),
            _ => None,
        }, |text| Entry::User { text }),
        SessionUpdate::AgentMessageChunk { content } => append(entries, content, |e| match e {
            Entry::Agent { text } => Some(text),
            _ => None,
        }, |text| Entry::Agent { text }),
        SessionUpdate::AgentThoughtChunk { content } => append(entries, content, |e| match e {
            Entry::Thought { text } => Some(text),
            _ => None,
        }, |text| Entry::Thought { text }),
        SessionUpdate::ToolCall(fields) | SessionUpdate::ToolCallUpdate(fields) => {
            patch_tool(entries, &fields);
            true
        }
        SessionUpdate::Plan { entries: items } => {
            let items = plan_items(items);
            match entries.iter_mut().rev().find_map(|e| match e {
                Entry::Plan { items } => Some(items),
                _ => None,
            }) {
                // One plan per session, kept where it first showed up.
                Some(current) => *current = items,
                None => entries.push(Entry::Plan { items }),
            }
            true
        }
        SessionUpdate::Other => false,
    }
}

/// A chunk goes on the end of the last entry when that entry is of its kind,
/// else it starts a new one.
fn append(
    entries: &mut Vec<Entry>,
    content: ContentBlock,
    text_of: impl Fn(&mut Entry) -> Option<&mut String>,
    make: impl Fn(String) -> Entry,
) -> bool {
    let chunk = content.text();
    if chunk.is_empty() {
        return false;
    }
    match entries.last_mut().and_then(text_of) {
        Some(text) => text.push_str(&chunk),
        None => entries.push(make(chunk)),
    }
    true
}

/// A `tool_call` adds a card, an update patches the card with its id (one
/// that comes before its call adds the card too).
fn patch_tool(entries: &mut Vec<Entry>, f: &ToolCallFields) {
    let at = entries.iter().rposition(|e| matches!(e, Entry::Tool(c) if c.id == f.tool_call_id));
    let call = match at {
        Some(i) => match &mut entries[i] {
            Entry::Tool(c) => c,
            _ => unreachable!("rposition found a tool entry"),
        },
        None => {
            entries.push(Entry::Tool(ToolCall {
                id: f.tool_call_id.clone(),
                title: String::new(),
                kind: ToolKind::Other,
                status: ToolStatus::Pending,
                paths: Vec::new(),
                parts: Vec::new(),
            }));
            match entries.last_mut() {
                Some(Entry::Tool(c)) => c,
                _ => unreachable!("just pushed a tool entry"),
            }
        }
    };
    if let Some(title) = &f.title {
        call.title = title.clone();
    }
    if let Some(kind) = f.kind {
        call.kind = kind;
    }
    if let Some(status) = f.status {
        call.status = status;
    }
    if let Some(locations) = &f.locations {
        call.paths = locations.iter().map(|l| l.path.clone()).collect();
    }
    // An update's content replaces the card's: it is the whole content so far.
    if let Some(content) = &f.content {
        call.parts = content.iter().filter_map(part).collect();
    }
}

fn part(c: &ToolCallContent) -> Option<ToolPart> {
    match c {
        ToolCallContent::Content { content } => {
            let text = content.text();
            (!text.is_empty()).then_some(ToolPart::Text { text })
        }
        ToolCallContent::Diff { path, old_text, new_text } => {
            Some(ToolPart::Diff { path: path.clone(), old: old_text.clone(), new: new_text.clone() })
        }
        ToolCallContent::Other => None,
    }
}

fn plan_items(items: Vec<PlanEntry>) -> Vec<PlanItem> {
    items.into_iter().map(|e| PlanItem { text: e.content, status: e.status }).collect()
}

#[cfg(test)]
mod tests;
