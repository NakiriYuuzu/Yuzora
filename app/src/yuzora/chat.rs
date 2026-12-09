//! `yuzora:chat`: the yuzora-chat layout's sidecar run inside the app, for Windows.
//! Elsewhere yuzora-chat/chatd.js starts it as a child (`<app> --yuzora-chatd`) under
//! herdr-core; on Windows that child would open a console window, and herdr-core may
//! run in WSL, where a Windows program can't be started from.

use herdr_shell::{HostError, HostModule, HostObject};
use std::process::Command;

const NAME: &str = "yuzora:chat";

const DECLARATIONS: &str = r#"
/** Starts the chat sidecar inside the app, once (later calls find it running), and says where
 *  it listens. It writes `<app home>/yuzora-chat/chatd.json` with the same, as the child does.
 *  For Windows. */
export function serveHere(): { port: number; token: string; pid: number; version: string };
"#;

pub fn host_module() -> HostModule {
    HostModule::new(NAME)
        .declarations(DECLARATIONS)
        .function("serveHere", |_| {
            let inside = yuzora_chat::Inside {
                hc: crate::core_bin::command,
                child,
                core_elsewhere: crate::wsl::active().is_some(),
            };
            yuzora_chat::serve_here(yuzora_core::paths::app_home().join("yuzora-chat"), inside)
                .map(|s| {
                    HostObject::new()
                        .field("port", f64::from(s.port))
                        .field("token", s.token)
                        .field("pid", f64::from(s.pid))
                        .field("version", s.version.to_string())
                        .into()
                })
                .map_err(|e| HostError::new(format!("couldn't start the chat service: {e}")))
        })
}

/// This executable as the sidecar, to draw diagrams in (no console window).
fn child() -> Command {
    let mut c = crate::spawn::command(std::env::current_exe().unwrap_or_default());
    c.arg(yuzora_chat::CHILD_ARG);
    c
}
