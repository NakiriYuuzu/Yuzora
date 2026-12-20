// Each terminal gets its own copy of the frame. Keep the test offline and
// let the frame stand in for the chat mod so that no real agent is started.
#[test]
fn yuzora_chat_faces_are_independent_in_a_split_tab() {
    in_own_process("yuzora_chat_split");
}

#[gpui::test]
fn yuzora_chat_split(cx: &mut gpui::TestAppContext) {
    use serde_json::json;
    if !running_alone("yuzora_chat_split") {
        return;
    }
    let probe = r#"import { View, div } from "gpui-kit";
export default class Surface extends View { render() { return div().size_full(); } }"#;
    let layout = json!({"id":"main","type":"block","content":{"tab":"active","pane":{
        "lone":true,"header":{"height":32,"content":{"mod":"yuzora-chat","props":{"chatPane":true}}}
    }}});
    let (view, cx) = open_window(cx, "yuzora-chat", probe, layout);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.model.add_space("space", "Test", "", crate::model::Tab::new("tab", "Split", "left", "t1"));
            assert!(this.model.split("left", crate::layout::Axis::Row, "right", "t2"));
            this.model.select_tab("tab");
            this.sync(window, cx);
        })
    });
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            let faces = |ts| crate::mods::set_shared("yuzora-chat.faces".into(), ts);
            let pair = |w: &super::AppWindow| (w.pane_chat("left").is_some(), w.pane_chat("right").is_some());
            assert_eq!(pair(this), (false, false));
            faces(json!(["t1"]));
            assert_eq!(pair(this), (true, false));
            assert!(this.model.focus_pane("right"));
            this.sync(window, cx);
            assert_eq!(pair(this), (true, false));
            faces(json!(["t1", "t2"]));
            assert_eq!(pair(this), (true, true));
            assert_ne!(this.pane_chat("left").unwrap().id, this.pane_chat("right").unwrap().id);
            faces(json!(["t2"]));
            assert_eq!(pair(this), (false, true));
            assert_eq!(this.model.address_of("left").as_deref(), Some("t1"));
            assert_eq!(this.model.address_of("right").as_deref(), Some("t2"));
            faces(json!(["other/t2"]));
            assert_eq!(pair(this), (false, false));
            // Split agents need the same login environment as agents in tabs.
            let pi = Some(vec!["pi".to_string(), "--no-tools".to_string()]);
            let original = this.layout_name.clone();
            let here = super::home();
            assert_eq!(this.chat_split_argv(pi.clone(), &here, None), pi);
            this.layout_name = "yuzora-chat".into();
            let shell = Some(vec!["sh".into(), "-c".into(), "echo pi".into()]);
            assert_eq!(this.chat_split_argv(shell.clone(), &here, None), shell);
            assert_eq!(this.chat_split_argv(pi.clone(), &here, Some("remote")), pi);
            assert_eq!(this.chat_split_argv(pi.clone(), &here, None), super::AppWindow::agent_argv(pi, None, None));
            this.layout_name = original;
        })
    });
}

#[test]
fn a_dialog_above_chat_keeps_the_keyboard_until_it_closes() {
    in_own_process("yuzora_chat_dialog_focus");
}

#[gpui::test]
fn yuzora_chat_dialog_focus(cx: &mut gpui::TestAppContext) {
    use serde_json::json;
    if !running_alone("yuzora_chat_dialog_focus") {
        return;
    }
    let probe = r#"import { View, div } from "gpui-kit";
import { nextCommand, setShared, props } from "herdr";
export default class Surface extends View {
  init(_, cx) {
    if (props().overlay) return;
    cx.spawn(async () => {
      for (;;) if (await nextCommand() === "focus") setShared("probe.chatFocus", true);
    });
  }
  render() { return div().size_full(); }
}"#;
    let layout = json!({"id":"main","type":"block","content":{"tab":"active","pane":{
        "lone":true,"header":{"height":32,"content":{"mod":"yuzora-chat","props":{"chatPane":true}}}
    }}});
    let (view, cx) = open_window(cx, "yuzora-chat", probe, layout);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            this.model.add_space("space", "Test", "", crate::model::Tab::new("tab", "Chat", "left", "t1"));
            this.sync(window, cx);
            crate::mods::set_shared("yuzora-chat.faces".into(), json!(["t1"]));
        })
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            assert!(this.pane_chat("left").is_some());
            this.open_overlay("photo".into(), json!({"mod":"yuzora-chat", "kind":"dialog"}), window, cx);
            crate::mods::set_shared("probe.chatFocus".into(), json!(false));
            // Losing focus during overlay loading must not also queue a
            // delayed focus command for the composer behind it.
            this.focus.focus(window, cx);
            this.restore_focus(window, cx);
            assert!(this.overlays.last().unwrap().focus.is_focused(window));
        })
    });
    cx.run_until_parked();
    assert_eq!(crate::mods::shared("probe.chatFocus"), Some(json!(false)));
    cx.update(|window, cx| view.update(cx, |this, cx| this.close_overlay("photo", window, cx)));
    cx.run_until_parked();
    assert_eq!(crate::mods::shared("probe.chatFocus"), Some(json!(true)));
}

#[test]
fn escape_closes_the_shipped_image_preview() {
    in_own_process("yuzora_chat_preview_escape");
}

#[gpui::test]
fn yuzora_chat_preview_escape(cx: &mut gpui::TestAppContext) {
    if !running_alone("yuzora_chat_preview_escape") {
        return;
    }
    let (view, cx) = arrival_window(cx);
    cx.update(|window, cx| {
        view.update(cx, |this, cx| {
            let spec = serde_json::json!({
                "mod":"yuzora-chat-image", "kind":"dialog", "width":880, "height":620,
                "props":{"handle":"expired"}
            });
            this.open_overlay("preview".into(), spec, window, cx);
        });
    });
    arrival_settle(cx);
    cx.update(|window, cx| {
        let this = view.read(cx);
        let dialog = this.overlays.iter().find(|o| o.id == "preview").unwrap();
        assert!(this.copies[&dialog.slot].error.is_none());
        assert!(dialog.focus.contains_focused(window, cx));
    });
    cx.simulate_keystrokes("escape");
    arrival_settle(cx);
    assert!(view.update(cx, |this, _| this.overlays.iter().all(|o| o.id != "preview")));
}
