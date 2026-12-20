//! Exercise GPUI hit testing and the real Chat wheel handler. Only the CLI
//! is simulated. It returns ten rows around its cursor after each move.
use super::*;
use gpui::{ScrollDelta, ScrollEvent, point, px};

#[gpui::test]
fn model_wheel_and_trackpad_click_the_correct_row_without_scrolling_the_thread(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let main = r#"
import { div } from "gpui-kit";
import { setShared, theme } from "herdr";
import Chat from "./mods/yuzora-chat/main.js";
import { liveSelector } from "./mods/yuzora-chat/ai-model-selector.js";
import { palette } from "./mods/yuzora-chat/ui.js";
export default class Picker extends Chat {
  init(_, cx) {
    this.want = this.watching = "t1";
    this.paneHeight = 420;
    this.state = { prompt: this.page(9) };
    this.chatd = { call: async (op, { step, answer, prompt }) => {
      if (op === "navigate") {
        const next = this.page(prompt.position + step);
        this.onEvent({ ev: "live", prompt: next });
        setShared("cursor", next.position);
        cx.notify();
      } else if (op === "answer") setShared("chosen", prompt.options[answer]);
      return { ok: true };
    }};
  }
  canSend() { return true; }
  atBottom() { return false; }
  page(position) {
    const options = Array.from({ length: 10 }, (_, i) => "Model " + (position - 5 + i));
    return { q: "Scope: all | scoped", selector: "model", options, sel: 5, position, total: 53 };
  }
  render() {
    return div().id("outer").size_full().on_scroll_wheel(() => setShared("escaped", true))
      .child(liveSelector(this, this.state.prompt, "Model", palette(theme())));
  }
}
"#;
    let mut rig = Rig::mount(cx, &staged, main, Opts::new((360.0, 420.0)));
    let mut wheel = |delta, expected| {
        rig.visual.simulate_event(ScrollEvent { position: point(px(95.0), px(102.0)), delta, ..Default::default() });
        rig.settle();
        let calls = rig.calls.borrow();
        assert_eq!(calls.shared.get("cursor"), Some(&json!(expected)));
        assert!(!calls.shared.contains_key("escaped"));
        assert!(!calls.shared.contains_key("chosen"));
    };
    wheel(ScrollDelta::Lines(point(0.0, -1.0)), 10);
    wheel(ScrollDelta::Pixels(point(px(0.0), px(64.0))), 8);
    // The three displayed models are 7, 8, 9. The last is index 6 of the CLI page.
    rig.click(95.0, 155.0);
    assert_eq!(rig.calls.borrow().shared.get("chosen"), Some(&json!("Model 9")));
    rig.done();
}
