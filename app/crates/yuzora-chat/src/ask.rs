//! The questions an agent's transcript says it is waiting on: the call that asks, whole, where the
//! screen only has what fits. Each harness spells its arguments its own way.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    /// The call's id; None where the harness gives none (agy).
    pub call: Option<String>,
    pub questions: Vec<Question>,
    /// Answered by the next message, not in a dialog (Codex request_user_input_async).
    pub via_message: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    pub q: String,
    pub header: String,
    pub options: Vec<Choice>,
    pub multi: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub label: String,
    pub desc: String,
}

/// The tools that ask, in every harness's name for them.
pub fn asks(tool: &str) -> bool {
    matches!(tool, "AskUserQuestion" | "ask_user_question" | "ask_question" | "question" | "questionnaire")
        || tool.ends_with("request_user_input")
        || tool.ends_with("request_user_input_async")
}

impl Ask {
    /// From a call's arguments, {"questions": […]} (the list also as a JSON string: agy).
    pub fn of(call: Option<&str>, args: &Value) -> Option<Ask> {
        let text;
        let list = match &args["questions"] {
            Value::String(s) => {
                text = serde_json::from_str::<Value>(s).ok()?;
                &text
            }
            v => v,
        };
        let questions: Vec<Question> = list.as_array()?.iter().filter_map(question).collect();
        (!questions.is_empty()).then(|| Ask { call: call.map(str::to_owned), questions, via_message: false })
    }
}

fn question(v: &Value) -> Option<Question> {
    let word = |keys: &[&str]| keys.iter().find_map(|k| v[*k].as_str()).unwrap_or("").trim().to_owned();
    let q = word(&["question", "prompt", "title"]);
    if q.is_empty() {
        return None;
    }
    let options = v["options"].as_array().into_iter().flatten().filter_map(choice).collect();
    let multi = ["multiSelect", "multiple", "is_multi_select"].iter().any(|k| v[*k] == true);
    Some(Question { q, header: word(&["header", "label"]), options, multi })
}

fn choice(v: &Value) -> Option<Choice> {
    if let Some(s) = v.as_str() {
        return Some(split_label(s));
    }
    let label = v["label"].as_str()?.trim().to_owned();
    Some(Choice { label, desc: v["description"].as_str().unwrap_or("").trim().to_owned() })
}

/// "Label - what it means" (agy, pi) or "Label — what it means" (Codex) in one string.
pub fn split_label(s: &str) -> Choice {
    let s = s.trim();
    let cut = [" - ", " — ", "\n"].iter().filter_map(|d| s.find(d).map(|i| (i, d.len()))).min();
    match cut {
        Some((i, n)) if i > 0 && s[..i].chars().count() <= 60 => {
            Choice { label: s[..i].trim_end().to_owned(), desc: s[i + n..].trim().to_owned() }
        }
        _ => Choice { label: s.to_owned(), desc: String::new() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Agent;
    use crate::chat::Log;
    use serde_json::json;

    /// A call that asks is open until its result, a stop or the person's next message.
    #[test]
    fn a_question_is_open_from_its_call_to_its_answer() {
        let form = json!({"questions": [{"question": "Which?", "options": [{"label": "A"}, {"label": "B"}]}]});
        let codex = |ty: &str, p: Value| json!({"type": ty, "payload": p});
        let user = json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": "B"}]});
        let run = |ty: &str| codex("event_msg", json!({"type": ty}));
        for (agent, call, not_yet, answer) in [
            (
                Agent::Claude,
                json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "1", "name": "AskUserQuestion", "input": form}]}}),
                json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "0", "content": "x"}]}}),
                json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "1", "content": "A"}]}}),
            ),
            (
                Agent::Codex,
                codex(
                    "response_item",
                    json!({"type": "custom_tool_call", "call_id": "1", "name": "exec",
                    "input": "await tools.x__request_user_input({questions:[{question:'Which?',options:[{label:'A'},{label:'B'}]}]})"}),
                ),
                codex("response_item", json!({"type": "custom_tool_call_output", "call_id": "0", "output": "x"})),
                codex("response_item", json!({"type": "custom_tool_call_output", "call_id": "1", "output": "A"})),
            ),
            (
                Agent::Codex,
                codex(
                    "response_item",
                    json!({"type": "function_call", "call_id": "1", "name": "request_user_input", "arguments": form.to_string()}),
                ),
                run("task_complete"),
                run("turn_aborted"),
            ),
            (
                Agent::Codex,
                codex(
                    "response_item",
                    json!({"type": "function_call", "call_id": "1", "name": "request_user_input_async",
                    "arguments": r#"{"questions":[{"title":"Which?","options":["A","B"]}]}"#}),
                ),
                codex(
                    "response_item",
                    json!({"type": "function_call_output", "call_id": "1", "output": "{\"accepted\":true}"}),
                ),
                codex("response_item", user),
            ),
            (
                Agent::Pi,
                json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "toolCall", "id": "1", "name": "ask_user_question", "arguments": form}]}}),
                json!({"type": "message", "message": {"role": "toolResult", "toolCallId": "0", "content": []}}),
                json!({"type": "message", "message": {"role": "toolResult", "toolCallId": "1", "content": []}}),
            ),
            (
                Agent::Agy,
                json!({"type": "PLANNER_RESPONSE", "tool_calls": [{"name": "ask_question", "args": {"questions": [{"question": "Which?", "options": ["A", "B"]}]}}]}),
                json!({"type": "CONVERSATION_HISTORY"}),
                json!({"type": "GENERIC", "source": "MODEL", "status": "DONE", "content": "A1: A"}),
            ),
        ] {
            let (mut log, mut changed) = (Log::default(), Vec::new());
            for (line, open) in [(&call, true), (&not_yet, true), (&answer, false)] {
                agent.feed(&mut log, &line.to_string(), "/home", &mut changed);
                assert_eq!(!log.waiting.asks.is_empty(), open, "{agent:?} {line}");
                if let [ask] = &log.waiting.asks[..] {
                    assert_eq!((ask.questions[0].q.as_str(), ask.questions[0].options.len()), ("Which?", 2));
                    assert_eq!(ask.via_message, call.to_string().contains("async"));
                }
            }
            let tool = &log.entries[0].json(0)["tools"][0];
            assert_eq!(
                (&tool["done"], &tool["detail"], &tool["has"]["d"]),
                (&json!("Asked"), &json!("Which?"), &json!(true))
            );
        }
    }

    #[test]
    fn every_harness_s_arguments_read_alike() {
        let read = |v: Value| Ask::of(None, &v).unwrap().questions.remove(0);
        let claude = read(json!({"questions": [{"question": "Which?", "header": "H", "multiSelect": true,
            "options": [{"label": "A", "description": "a"}, {"label": "B"}]}]}));
        assert_eq!((claude.q.as_str(), claude.header.as_str(), claude.multi), ("Which?", "H", true));
        assert_eq!(claude.options[0], Choice { label: "A".into(), desc: "a".into() });
        let form = read(json!({"questions": [{"id": "x", "label": "H", "prompt": "Which?",
            "options": [{"value": "a", "label": "A", "description": "a"}]}]}));
        assert_eq!((form.q.as_str(), form.header.as_str(), form.multi), ("Which?", "H", false));
        let agy = read(
            json!({"questions": "[{\"question\":\"Which?\",\"options\":[\"A - a\",\"B\"],\"is_multi_select\":true}]"}),
        );
        assert_eq!((agy.options[0].desc.as_str(), agy.options[1].label.as_str(), agy.multi), ("a", "B", true));
        assert_eq!(Ask::of(None, &json!({"questions": []})), None);
        assert_eq!(Ask::of(None, &json!("x")), None);
    }
}
