//! Yuzora: the ACP view of an agent pane. A terminal pane running an agent
//! CLI can switch, in the same pane slot, to a native view of an Agent Client
//! Protocol session of the same agent in the same folder. The two sessions
//! share nothing: the TUI keeps running, parked, while the view is shown.
//!
//! Scripts reach it as `import { … } from "yuzora:acp"`; the app registers
//! [`host_module`] for every mod (app/src/yuzora/mod.rs).
//!
//! - [`launch`]: how each agent starts as an ACP server.
//! - [`wire`]: JSON-RPC lines and the part of the ACP schema the view draws.
//! - [`transcript`]: what the view shows, and the reducer that changes it.
//! - [`session`]: one agent process per pane, keyed by its terminal.

pub mod launch;
pub mod session;
pub mod transcript;
pub mod wire;

use std::sync::Arc;

use serde_json::json;
use yuzora_core::host::{error, to_host};
use yuzora_core::{HostArguments, HostError, HostModule, HostValue};

/// The import specifier: `yuzora:acp`.
pub const NAME: &str = "yuzora:acp";

/// The TypeScript face of [`host_module`]: one `export function` per function.
pub const DECLARATIONS: &str = r#"
export type Phase = { type: "starting" } | { type: "ready" } | { type: "working" } | { type: "ended"; reason: string | null };
export type ToolKind = "read" | "edit" | "delete" | "move" | "search" | "execute" | "think" | "fetch" | "switch_mode" | "other";
export type ToolStatus = "pending" | "in_progress" | "completed" | "failed";
/** old is null for a new file. */
export type ToolPart = { type: "text"; text: string } | { type: "diff"; path: string; old: string | null; new: string };
export interface ToolCall { id: string; title: string; kind: ToolKind; status: ToolStatus; paths: string[]; parts: ToolPart[] }
export interface PlanItem { text: string; status: "pending" | "in_progress" | "completed" }
/** agent text is Markdown; error is a turn that failed or stopped short. */
export type Entry =
  | { type: "user"; text: string } | { type: "agent"; text: string } | { type: "thought"; text: string }
  | ({ type: "tool" } & ToolCall) | { type: "plan"; items: PlanItem[] } | { type: "error"; text: string };
export interface PermissionOption { id: string; name: string; kind: "allow_once" | "allow_always" | "reject_once" | "reject_always" | "other" }
/** The agent waits for one of options, for tool call tool. id: the request, which answer names. */
export interface PermissionAsk { id: string; tool: string; title: string; options: PermissionOption[] }
/** permission: the open request; one the agent asks meanwhile shows once this one is answered. */
export interface Transcript { rev: number; phase: Phase; entries: Entry[]; permission: PermissionAsk | null }
/** How agent (Herdr's program key: "claude", "codex", "gemini", "opencode") starts as an ACP server, or null. */
export function launcher(agent: string | null): { label: string; argv: string[] } | null;
/** Starts terminal's ACP session of agent in cwd (local folders), or reattaches to the one running there.
 *  One that ended, or runs another agent or in another folder, is closed (its agent stopped) and starts again.
 *  Resolves with the folder it runs in, symlinks resolved: the agent reports paths from there. */
export function open(terminal: string, agent: string, cwd: string): Promise<string>;
/** terminal's transcript once its rev is past since (at once when the session has ended or closed). Throws [no_session]. */
export function transcript(terminal: string, since: number): Promise<Transcript>;
/** Sends the person's message: a turn starts. Throws [busy], [starting], [ended], [no_session]. */
export function send(terminal: string, text: string): Promise<null>;
/** Asks the agent to stop the turn (every permission request waiting is answered as cancelled). */
export function cancel(terminal: string): null;
/** Answers permission request request (PermissionAsk.id) with one of its option ids, or null for cancelled.
 *  Throws [stale] when request is not the open one (answered, withdrawn, or still waiting), [bad_option], [no_session]. */
export function answer(terminal: string, request: string, option: string | null): null;
/** Ends terminal's session and stops its agent. */
export function close(terminal: string): null;
/** terminal's session in one word, for the pane header (it redraws when this changes), or null without one. */
export function status(terminal: string): "starting" | "ready" | "working" | "asking" | "ended" | null;
"#;

/// `cwd` with its links resolved: an agent reports real paths (/private/tmp,
/// not /tmp), so it starts in the real folder. `cwd` itself when that fails.
fn real_folder(cwd: &str) -> String {
    std::fs::canonicalize(cwd).ok().and_then(|p| usual(&p)).unwrap_or_else(|| cwd.to_owned())
}

/// A resolved path as the agent gets it for its folder: on Windows
/// `canonicalize` gives `\\?\C:\…`, which goes in its usual form, `C:\…`.
fn usual(path: &std::path::Path) -> Option<String> {
    path.to_str().map(yuzora_core::paths::plain_str)
}

fn session_of(a: &HostArguments) -> Result<Arc<session::Session>, HostError> {
    let terminal = a.string(0)?;
    session::get(terminal).ok_or_else(|| error(format!("[no_session] no ACP session for {terminal}")))
}

/// The `yuzora:acp` module.
pub fn host_module() -> HostModule {
    HostModule::new(NAME)
        .declarations(DECLARATIONS)
        .function("launcher", |a| {
            Ok(match a.get(0).and_then(HostValue::as_str).and_then(launch::find) {
                Some(l) => to_host(&json!({ "label": l.label, "argv": launch::argv(l) })),
                None => HostValue::Null,
            })
        })
        .async_function("open", |a| {
            let (terminal, agent, cwd) = (a.string(0)?.to_owned(), a.string(1)?.to_owned(), a.string(2)?.to_owned());
            let launcher = launch::find(&agent).ok_or_else(|| error(format!("[no_launcher] no ACP launcher for {agent:?}")))?;
            if !std::path::Path::new(&cwd).is_absolute() {
                return Err(error(format!("[bad_cwd] not a folder on this computer: {cwd:?}")));
            }
            let argv = launch::command_line(launch::argv(launcher), std::env::var("SHELL").ok().as_deref());
            let (tx, rx) = async_channel::bounded(1);
            std::thread::Builder::new()
                .name("yuzora-acp-open".into())
                .spawn(move || {
                    let root = real_folder(&cwd);
                    session::open(&terminal, &argv, &root);
                    let _ = tx.send_blocking(root);
                })
                .map_err(error)?;
            Ok(async move {
                let root = rx.recv().await.map_err(|_| error("[lost] the session start was lost"))?;
                Ok(HostValue::Str(root))
            })
        })
        .async_function("transcript", |a| {
            let session = session_of(a)?;
            let since = a.number(1).unwrap_or(-1.0);
            Ok(async move {
                loop {
                    match session.poll(since) {
                        Ok(t) => return Ok(to_host(&serde_json::to_value(t).map_err(error)?)),
                        // A closed session drops its waiters: the next poll answers.
                        Err(changed) => {
                            let _ = changed.recv().await;
                        }
                    }
                }
            })
        })
        .async_function("send", |a| {
            session_of(a)?.send(a.string(1)?.to_owned()).map_err(error)?;
            Ok(async { Ok(HostValue::Null) })
        })
        .function("cancel", |a| {
            if let Some(s) = session::get(a.string(0)?) {
                s.cancel();
            }
            Ok(HostValue::Null)
        })
        .function("answer", |a| {
            let option = a.get(2).and_then(HostValue::as_str).map(str::to_owned);
            session_of(a)?.answer(a.string(1)?, option).map_err(error)?;
            Ok(HostValue::Null)
        })
        .function("close", |a| {
            session::close(a.string(0)?);
            Ok(HostValue::Null)
        })
        .function("status", |a| Ok(session::get(a.string(0)?).map_or(HostValue::Null, |s| HostValue::Str(s.status().into()))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_validates_and_knows_its_launchers() {
        let m = host_module();
        m.validate().unwrap();
        assert_eq!(m.name(), "yuzora:acp");
        for f in ["open", "transcript", "send"] {
            assert!(m.is_async(f), "{f}");
        }
        let call = |f: &str, args: Vec<HostValue>| m.call(f, &HostArguments::new(args));
        let codex = yuzora_core::host::from_host(&call("launcher", vec![HostValue::Str("codex".into())]).unwrap());
        assert_eq!(codex["label"], "Codex");
        assert_eq!(call("launcher", vec![HostValue::Str("nvim".into())]).unwrap(), HostValue::Null);
        assert_eq!(call("launcher", vec![HostValue::Null]).unwrap(), HostValue::Null);
        assert_eq!(call("status", vec![HostValue::Str("no-such-terminal".into())]).unwrap(), HostValue::Null);
        let no_session = vec![HostValue::Str("no-such-terminal".into()), HostValue::Str("0".into()), HostValue::Null];
        assert!(call("answer", no_session).unwrap_err().message().starts_with("[no_session]"));
        assert_eq!(call("close", vec![HostValue::Str("no-such-terminal".into())]).unwrap(), HostValue::Null);
    }

    /// Windows resolves a folder to `\\?\C:\…`; the agent gets it the usual way.
    #[test]
    fn the_folder_an_agent_gets_is_resolved_and_usual() {
        assert_eq!(usual(std::path::Path::new(r"\\?\C:\work\repo")).as_deref(), Some(r"C:\work\repo"));
        assert_eq!(usual(std::path::Path::new("/private/tmp/repo")).as_deref(), Some("/private/tmp/repo"));
        let tmp = std::env::temp_dir();
        let real = std::fs::canonicalize(&tmp).unwrap();
        assert_eq!(Some(real_folder(tmp.to_str().unwrap())), usual(&real));
        assert_eq!(real_folder("/no/such/folder"), "/no/such/folder");
    }
}
