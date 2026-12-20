//! A chat is the pane's header mod drawn at full height. Its terminal stays
//! attached to the same pane, with the same address and last grid dimensions.
use super::*;

fn chat_frame(inst: &Instance) -> bool {
    inst.name == "yuzora-chat" && inst.props["chatPane"] == true
}

impl AppWindow {
    // A split normally starts its argv directly. Match the tab launcher for
    // interactive chat agents so both see the same PATH and provider settings.
    pub(super) fn chat_split_argv(
        &self,
        argv: Option<Vec<String>>,
        cwd: &str,
        on: Option<&str>,
    ) -> Option<Vec<String>> {
        let args = argv.as_deref().unwrap_or_default();
        if self.layout_name == "yuzora-chat"
            && on.is_none()
            && crate::wsl::active().is_none()
            && matches!(args.first().map(String::as_str), Some("agy" | "claude" | "codex" | "pi"))
            && args.get(1).is_none_or(|arg| arg.starts_with('-'))
            && !args.iter().any(|arg| {
                matches!(arg.as_str(), "-p" | "--print" | "--help" | "-h" | "--version" | "-V" | "--list-models")
            })
        {
            Self::agent_argv(self.chat_argv(argv, cwd, on), None, on)
        } else {
            argv
        }
    }

    pub(super) fn chat_argv(&self, mut argv: Option<Vec<String>>, cwd: &str, on: Option<&str>) -> Option<Vec<String>> {
        if self.layout_name == "yuzora-chat"
            && on.is_none()
            && crate::wsl::active().is_none()
            && let Some(args) = &mut argv
        {
            ::yuzora_chat::context_indicator(args, std::path::Path::new(cwd));
        }
        argv
    }

    pub(super) fn pane_chat(&self, pane: &str) -> Option<&Copy> {
        let copy = self.copies.get(&format!("{pane}#frame"))?;
        if !chat_frame(&copy.inst) || copy.root.is_none() || self.swapped.contains_key(pane) {
            return None;
        }
        let address = copy.inst.props["terminal"].as_str()?;
        if self.model.address_of(pane).as_deref() != Some(address) {
            return None;
        }
        let faces = mods::shared("yuzora-chat.faces")?;
        faces.as_array()?.iter().any(|t| t == address).then_some(copy)
    }

    pub(super) fn pane_surface(&self, pane: &str, t: &Term, cx: &mut Context<Self>) -> AnyElement {
        if self.pane_chat(pane).is_some() {
            self.render_slot(&format!("{pane}#frame"), cx)
        } else {
            shown_terminal(&t.view, cx)
        }
    }

    // A hidden copy isn't rendered. Notify it on the edge, while it can
    // still receive commands, so a zoom or tab switch stops screen polling.
    pub(super) fn publish_chat_visibility(&self, shown: HashSet<u64>) {
        for c in self.copies.values() {
            if chat_frame(&c.inst) && !shown.contains(&c.id) {
                mods::send_command_to(c.id, "hide");
            }
        }
        mods::set_shown_copies(shown);
    }
}
