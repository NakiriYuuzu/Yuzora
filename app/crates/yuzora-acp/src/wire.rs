//! The Agent Client Protocol on the wire: newline-delimited JSON-RPC 2.0 over
//! the agent's stdin and stdout, and serde types for the part of the schema
//! the view renders. Everything an agent sends is parsed here; past this
//! module the session and the transcript only see these types.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The protocol version this client speaks.
pub const PROTOCOL_VERSION: u64 = 1;

/// One line from the agent.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// An answer to one of our requests (we only send numeric ids).
    Response { id: u64, result: Result<Value, RpcError> },
    /// The agent asks us something and waits for the answer.
    Request { id: Value, method: String, params: Value },
    Notification { method: String, params: Value },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RpcError {
    #[serde(default)]
    pub code: i64,
    #[serde(default)]
    pub message: String,
}

/// A line as JSON-RPC, or None for anything else (a login shell's chatter,
/// a malformed line, a response to an id we never sent).
pub fn parse(line: &str) -> Option<Incoming> {
    let Value::Object(mut m) = serde_json::from_str::<Value>(line.trim()).ok()? else {
        return None;
    };
    let params = m.remove("params").unwrap_or(Value::Null);
    match (m.remove("method"), m.remove("id")) {
        (Some(Value::String(method)), Some(id)) if !id.is_null() => Some(Incoming::Request { id, method, params }),
        (Some(Value::String(method)), _) => Some(Incoming::Notification { method, params }),
        (None, Some(id)) => {
            let id = id.as_u64()?;
            let result = match (m.remove("result"), m.remove("error")) {
                (_, Some(e)) if !e.is_null() => Err(serde_json::from_value(e).unwrap_or(RpcError { code: 0, message: String::new() })),
                (Some(r), _) => Ok(r),
                (None, _) => return None,
            };
            Some(Incoming::Response { id, result })
        }
        _ => None,
    }
}

pub fn request(id: u64, method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string()
}

pub fn notification(method: &str, params: Value) -> String {
    json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string()
}

pub fn response(id: &Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

pub fn error_response(id: &Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

/// `session/update`'s `update`. Variants the view doesn't draw (commands,
/// modes, usage…) parse as `Other`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "sessionUpdate", rename_all = "snake_case")]
pub enum SessionUpdate {
    UserMessageChunk { content: ContentBlock },
    AgentMessageChunk { content: ContentBlock },
    AgentThoughtChunk { content: ContentBlock },
    ToolCall(ToolCallFields),
    ToolCallUpdate(ToolCallFields),
    Plan { entries: Vec<PlanEntry> },
    #[serde(other)]
    Other,
}

/// A tool call, whole (`tool_call`) or as a patch (`tool_call_update`, and
/// the `toolCall` of a permission request): only what is present changes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallFields {
    pub tool_call_id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub kind: Option<ToolKind>,
    #[serde(default)]
    pub status: Option<ToolStatus>,
    #[serde(default)]
    pub content: Option<Vec<ToolCallContent>>,
    #[serde(default)]
    pub locations: Option<Vec<Location>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Location {
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    SwitchMode,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolCallContent {
    Content { content: ContentBlock },
    Diff {
        path: String,
        #[serde(rename = "oldText", default)]
        old_text: Option<String>,
        #[serde(rename = "newText")]
        new_text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text { text: String },
    Image {},
    Audio {},
    ResourceLink {
        uri: String,
        #[serde(default)]
        name: Option<String>,
    },
    Resource { resource: EmbeddedResource },
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EmbeddedResource {
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub text: Option<String>,
}

impl ContentBlock {
    /// What the view shows for the block, as Markdown.
    pub fn text(&self) -> String {
        match self {
            ContentBlock::Text { text } => text.clone(),
            ContentBlock::Image {} => "[image]".into(),
            ContentBlock::Audio {} => "[audio]".into(),
            ContentBlock::ResourceLink { uri, name } => format!("[{}]({uri})", name.as_deref().unwrap_or(uri)),
            ContentBlock::Resource { resource } => resource.text.clone().unwrap_or_else(|| format!("<{}>", resource.uri)),
            ContentBlock::Other => String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlanEntry {
    pub content: String,
    #[serde(default)]
    pub status: PlanStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
}

/// `session/request_permission`'s params.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRequest {
    pub tool_call: ToolCallFields,
    pub options: Vec<PermissionOptionWire>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionOptionWire {
    pub option_id: String,
    pub name: String,
    #[serde(default)]
    pub kind: OptionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    #[default]
    #[serde(other)]
    Other,
}

/// Why a turn ended (`session/prompt`'s answer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
    #[serde(other)]
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_parse_by_their_json_rpc_shape() {
        assert_eq!(parse(r#"{"jsonrpc":"2.0","id":3,"result":null}"#), Some(Incoming::Response { id: 3, result: Ok(Value::Null) }));
        assert_eq!(
            parse(r#"{"jsonrpc":"2.0","id":4,"error":{"code":-32000,"message":"Authentication required"}}"#),
            Some(Incoming::Response { id: 4, result: Err(RpcError { code: -32000, message: "Authentication required".into() }) })
        );
        assert!(matches!(parse(r#"{"jsonrpc":"2.0","id":"p1","method":"session/request_permission","params":{}}"#), Some(Incoming::Request { method, .. }) if method == "session/request_permission"));
        assert!(matches!(parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{"x":1}}"#), Some(Incoming::Notification { method, .. }) if method == "session/update"));
        // A login shell's greeting, a response to an id we never sent, a bare id.
        for noise in ["Last login: Mon", r#"{"id":"x","result":1}"#, r#"{"id":1}"#, "[1,2]", ""] {
            assert_eq!(parse(noise), None, "{noise}");
        }
    }

    #[test]
    fn updates_the_view_does_not_draw_parse_as_other() {
        let u: SessionUpdate = serde_json::from_value(json!({ "sessionUpdate": "available_commands_update", "availableCommands": [] })).unwrap();
        assert_eq!(u, SessionUpdate::Other);
        let u: SessionUpdate = serde_json::from_value(json!({
            "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read", "kind": "brand_new_kind", "status": "pending",
            "rawInput": { "path": "a" }, "_meta": {}
        }))
        .unwrap();
        assert!(matches!(u, SessionUpdate::ToolCall(f) if f.kind == Some(ToolKind::Other)));
    }
}
