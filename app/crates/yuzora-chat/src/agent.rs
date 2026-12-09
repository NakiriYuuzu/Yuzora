//! The agents a terminal can run: how each is recognized, where its transcript is,
//! and which module reads it.

use crate::chat::Log;
use crate::host::Look;
use crate::{agy, claude, codex, pi};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Agy,
    Claude,
    Codex,
    Pi,
}

/// key, which is also the name its foreground process goes by (argv[0]'s base name or
/// the process name). Claude's process name is its version ("2.1.339") and its argv[0]
/// "claude"; codex's argv[0] is a path ending in /codex; pi is node with argv[0] "pi".
const TABLE: [(Agent, &str); 4] =
    [(Agent::Agy, "agy"), (Agent::Claude, "claude"), (Agent::Codex, "codex"), (Agent::Pi, "pi")];

impl Agent {
    pub fn key(self) -> &'static str {
        TABLE.iter().find(|(a, _)| *a == self).map_or("", |(_, k)| k)
    }

    /// The agent a foreground program is, by its argv and process name.
    pub fn of(argv: &[&str], name: &str) -> Option<Agent> {
        // A Windows program's name ends in .exe (or .cmd for a wrapper), as a script's in .js.
        let base = |s: &str| {
            let b = Path::new(s).file_name().and_then(|b| b.to_str()).unwrap_or("");
            let lower = b.to_ascii_lowercase();
            [".js", ".exe", ".cmd"]
                .iter()
                .find(|x| lower.ends_with(*x))
                .map_or(b, |x| &b[..b.len() - x.len()])
                .to_string()
        };
        let mut bases = vec![base(argv.first().copied().unwrap_or(""))];
        if matches!(bases[0].as_str(), "node" | "bun")
            && let Some(script) = argv.get(1)
        {
            bases.push(base(script));
        }
        if bases[0].contains("antigravity") {
            return Some(Agent::Agy);
        }
        let name = base(name);
        TABLE.iter().find(|(_, k)| *k == name || bases.iter().any(|b| b == k)).map(|(a, _)| *a)
    }

    /// The agent a program key names (Herdr's programs.json: "antigravity", "claude", …).
    pub fn from_program(key: &str) -> Option<Agent> {
        if key == "antigravity" {
            return Some(Agent::Agy);
        }
        TABLE.iter().find(|(_, k)| *k == key).map(|(a, _)| *a)
    }

    /// The transcript the process with this pid is writing, on the machine look sees, whose
    /// home is home. born: when its terminal was made, for where the process's age can't be asked.
    pub fn locate(
        self,
        pid: i64,
        cwd: &str,
        born: Option<SystemTime>,
        look: &dyn Look,
        home: &Path,
    ) -> Option<PathBuf> {
        match self {
            Agent::Agy => agy::locate(pid, look, home),
            Agent::Claude => claude::locate(pid, cwd, born, look, home),
            Agent::Codex => codex::locate(pid, cwd, born, look, home),
            Agent::Pi => pi::locate(pid, cwd, born, look, home),
        }
    }

    /// Feeds one transcript line; pushes the indexes of entries it added or changed.
    pub fn feed(self, log: &mut Log, line: &str, home: &str, changed: &mut Vec<usize>) {
        match self {
            Agent::Agy => agy::feed(log, line, home, changed),
            Agent::Claude => claude::feed(log, line, home, changed),
            Agent::Codex => codex::feed(log, line, home, changed),
            Agent::Pi => pi::feed(log, line, home, changed),
        }
    }

    /// The conversation's id, from its transcript's path.
    pub fn session_id(self, path: &Path) -> Option<String> {
        let stem = path.file_stem()?.to_str()?;
        Some(match self {
            Agent::Agy => {
                let s = path.to_str()?.replace('\\', "/");
                let i = s.find("/brain/")? + "/brain/".len();
                s[i..].split('/').next()?.to_string()
            }
            Agent::Claude => stem.to_string(),
            Agent::Codex => stem.get(stem.len().checked_sub(36)?..)?.to_string(),
            Agent::Pi => stem.split_once('_').map_or(stem, |(_, id)| id).to_string(),
        })
    }

    /// Files that name the conversation: bind again when one changes (/clear, /resume).
    pub fn side_files(self, pid: i64, home: &Path) -> Vec<PathBuf> {
        match self {
            Agent::Claude => vec![claude::session_file(pid, home)],
            _ => Vec::new(),
        }
    }
}

/// When the process started, give or take 2 s: from its age, else from when its terminal
/// was made (born), where its age can't be asked.
pub fn since(pid: i64, born: Option<SystemTime>, look: &dyn Look) -> Option<SystemTime> {
    let started = look.process_age(pid).and_then(|age| SystemTime::now().checked_sub(age)).or(born)?;
    started.checked_sub(Duration::from_secs(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_programs_are_known_without_their_extension() {
        assert_eq!(Agent::of(&["claude.exe"], "claude.exe"), Some(Agent::Claude));
        assert_eq!(Agent::of(&["C:/Users/me/AppData/Roaming/npm/codex.cmd"], ""), Some(Agent::Codex));
        assert_eq!(Agent::of(&["pwsh.exe"], "pwsh.exe"), None);
    }

    #[test]
    fn a_program_key_names_its_agent() {
        assert_eq!(Agent::from_program("antigravity"), Some(Agent::Agy));
        assert_eq!(Agent::from_program("claude"), Some(Agent::Claude));
        assert_eq!(Agent::from_program("pi"), Some(Agent::Pi));
        assert_eq!(Agent::from_program("shell"), None);
    }

    #[test]
    fn agents_are_known_by_their_programs() {
        assert_eq!(Agent::of(&["/Users/me/.local/bin/agy"], "agy"), Some(Agent::Agy));
        assert_eq!(Agent::of(&["agy"], ""), Some(Agent::Agy));
        assert_eq!(Agent::of(&["claude", "--dangerously-skip-permissions"], "2.1.339"), Some(Agent::Claude));
        assert_eq!(
            Agent::of(
                &[
                    "/Users/me/.bun/install/global/node_modules/@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex",
                    "--no-daemon"
                ],
                "codex"
            ),
            Some(Agent::Codex)
        );
        assert_eq!(Agent::of(&["node", "/Users/me/.bun/bin/codex.js"], "node"), Some(Agent::Codex));
        assert_eq!(Agent::of(&["pi"], "node"), Some(Agent::Pi));
        assert_eq!(Agent::of(&["/bin/zsh", "-l"], "zsh"), None);
        assert_eq!(Agent::of(&[], ""), None);
        assert_eq!(Agent::Codex.key(), "codex");
    }

    #[test]
    fn session_ids_come_from_the_paths() {
        let p = |s: &str| PathBuf::from(s);
        assert_eq!(
            Agent::Agy.session_id(&p("/h/.gemini/antigravity-cli/brain/bfe8535e-6a85-4faf-a71f-0202af505480/.system_generated/logs/transcript_full.jsonl")),
            Some("bfe8535e-6a85-4faf-a71f-0202af505480".into())
        );
        assert_eq!(
            Agent::Codex.session_id(&p(
                "/h/.codex/sessions/2026/12/08/rollout-2026-12-08T23-07-54-01a25632-6a7c-7d10-83f0-4f49f86c5b21.jsonl"
            )),
            Some("01a25632-6a7c-7d10-83f0-4f49f86c5b21".into())
        );
        assert_eq!(
            Agent::Pi.session_id(&p("/h/s/2026-12-08T15-07-19-275Z_01a25631-e16a-7449-9643-278c13d398e2.jsonl")),
            Some("01a25631-e16a-7449-9643-278c13d398e2".into())
        );
        assert_eq!(Agent::Claude.session_id(&p("/h/.claude/projects/x/abc.jsonl")), Some("abc".into()));
    }

    mod props {
        use super::*;
        use proptest::prelude::*;
        use serde_json::{Value, json};

        /// One line of each shape the agents write, with every field the readers look at.
        fn shapes() -> Vec<(Agent, Value)> {
            vec![
                (Agent::Agy, json!({"type": "USER_INPUT", "content": "<USER_REQUEST>x</USER_REQUEST>"})),
                (
                    Agent::Agy,
                    json!({"type": "PLANNER_RESPONSE", "model": "m", "input_tokens": 1, "cache_read_tokens": 1,
                    "thinking": "t", "content": "c", "tool_calls": [{"name": "n", "args": "{\"CommandLine\":\"ls\"}"}]}),
                ),
                (
                    Agent::Agy,
                    json!({"type": "RUN_COMMAND", "source": "MODEL", "status": "ERROR", "error": "e", "content": "c"}),
                ),
                (Agent::Agy, json!({"type": "ERROR_MESSAGE", "error": "e\nRetries remaining: 1"})),
                (Agent::Agy, json!({"type": "CHECKPOINT", "content": "{{ x }}\ny"})),
                (
                    Agent::Claude,
                    json!({"type": "assistant", "message": {"model": "m", "stop_reason": "end_turn", "content": [
                    {"type": "thinking", "thinking": "t"}, {"type": "text", "text": "x"},
                    {"type": "tool_use", "id": "a", "name": "Bash", "input": {"command": "ls", "description": "d"}},
                    {"type": "web_search_tool_result", "tool_use_id": "a", "content": "c"}],
                    "usage": {"input_tokens": 1, "cache_creation_input_tokens": 1, "cache_read_input_tokens": 1}}}),
                ),
                (
                    Agent::Claude,
                    json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "a", "content": "c", "is_error": true}]}}),
                ),
                (
                    Agent::Claude,
                    json!({"type": "user", "message": {"content": "<command-name>/m</command-name><command-args>a</command-args>"}}),
                ),
                (Agent::Claude, json!({"type": "api-request", "params": {"model": "x[1m]", "betas": ["context-1m"]}})),
                (
                    Agent::Codex,
                    json!({"type": "event_msg", "payload": {"type": "token_count", "info": {"last_token_usage": {"input_tokens": 1}, "model_context_window": 1}}}),
                ),
                (
                    Agent::Codex,
                    json!({"type": "event_msg", "payload": {"type": "task_started", "model_context_window": 1}}),
                ),
                (
                    Agent::Codex,
                    json!({"type": "response_item", "payload": {"type": "custom_tool_call", "call_id": "c", "name": "exec", "input": "x({cmd:\"l\\s\"})"}}),
                ),
                (
                    Agent::Codex,
                    json!({"type": "response_item", "payload": {"type": "function_call_output", "call_id": "c",
                    "output": "{\"output\":\"o\",\"metadata\":{\"exit_code\":1}}"}}),
                ),
                (
                    Agent::Codex,
                    json!({"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "x"}],
                    "internal_chat_message_metadata_passthrough": {"content_item_kinds": ["user.text"]}}}),
                ),
                (
                    Agent::Pi,
                    json!({"type": "message", "message": {"role": "assistant", "stopReason": "error", "errorMessage": "e", "content": [
                    {"type": "thinking", "thinking": "t"}, {"type": "toolCall", "id": "a", "name": "bash", "arguments": {"command": "ls"}}],
                    "usage": {"input": 1, "cacheRead": 1, "cacheWrite": 1}}}),
                ),
                (
                    Agent::Pi,
                    json!({"type": "message", "message": {"role": "toolResult", "toolCallId": "a", "content": [{"type": "text", "text": "x"}], "isError": true}}),
                ),
                (Agent::Pi, json!({"type": "compaction", "summary": "s"})),
            ]
        }

        fn leaf() -> impl Strategy<Value = Value> {
            prop_oneof![
                Just(Value::Null),
                any::<bool>().prop_map(Value::from),
                prop::sample::select(&[0u64, 1, u64::MAX / 2, u64::MAX][..]).prop_map(Value::from),
                Just(json!(-1)),
                Just(json!(1.5)),
                Just(json!([])),
                Just(json!({})),
                prop::sample::select(
                    &["", "全形🙂", "e\u{301}", "<USER_REQUEST>", "Retries remaining: x", "cmd:'", "\nOutput:\n"][..]
                )
                .prop_map(Value::from),
            ]
        }

        /// Replaces the leaves of v, in order, by the picks that are Some.
        fn mutate(v: &mut Value, picks: &mut impl Iterator<Item = Option<Value>>) {
            match v {
                Value::Array(a) => a.iter_mut().for_each(|x| mutate(x, picks)),
                Value::Object(o) => o.values_mut().for_each(|x| mutate(x, picks)),
                _ => {
                    if let Some(Some(n)) = picks.next() {
                        *v = n;
                    }
                }
            }
        }

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(4000))]

            /// No transcript line, however odd its values, makes an agent's reader panic, and
            /// what it reports changed is an entry that is there.
            #[test]
            fn any_line_reads_without_a_panic(
                lines in prop::collection::vec((any::<prop::sample::Index>(), prop::collection::vec(prop::option::of(leaf()), 0..24)), 1..6),
            ) {
                let shapes = shapes();
                for agent in [Agent::Agy, Agent::Claude, Agent::Codex, Agent::Pi] {
                    let mut log = crate::chat::Log::default();
                    for (shape, picks) in &lines {
                        let (_, mut v) = shapes[shape.index(shapes.len())].clone();
                        mutate(&mut v, &mut picks.iter().cloned());
                        let mut ch = Vec::new();
                        agent.feed(&mut log, &v.to_string(), "/h", &mut ch);
                        prop_assert!(ch.iter().all(|&i| i < log.entries.len()));
                    }
                }
            }
        }
    }
}
