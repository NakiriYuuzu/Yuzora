//! Yuzora: the ACP view of an agent pane. A terminal pane running an agent
//! CLI can switch, in the same pane slot, to a native view of an Agent Client
//! Protocol session of the same agent in the same folder. The two sessions
//! share nothing: the TUI keeps running, parked, while the view is shown.
//!
//! - [`launch`]: how each agent starts as an ACP server.
//! - [`wire`]: JSON-RPC lines and the part of the ACP schema the view draws.
//! - [`transcript`]: what the view shows, and the reducer that changes it.

pub mod launch;
pub mod transcript;
pub mod wire;
