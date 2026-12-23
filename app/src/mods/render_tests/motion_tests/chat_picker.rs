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
import { Asks, framed } from "./mods/yuzora-chat/ai-question.js";
import { palette } from "./mods/yuzora-chat/ui.js";
export default class Picker extends Chat {
  init(_, cx) {
    this.want = this.watching = "t1";
    this.paneHeight = 420;
    this.away = new Map();
    this.alarms = {};
    this.entries = [];
    this.pending = [];
    this.sigs = {};
    this.input = { focus() {}, value: () => "" };
    this.asks = new Asks(this);
    cx.spawn(async (cx) => { this.acx = cx; this.asks.gate.clear(); cx.notify(); });
    this.list = { stale: false };
    this.state = {};
    let cli = this.page(9);
    this.onEvent({ ev: "live", prompt: cli });
    this.chatd = { call: async (op, { step, act, prompt }) => {
      if (prompt.id !== cli.id) return { error: "The choices have changed." };
      if (op === "navigate") {
        cli = this.page(cli.position + step);
        this.onEvent({ ev: "live", prompt: cli });
        setShared("cursor", cli.position);
        cx.notify();
      } else if (op === "answer") setShared("chosen", cli.options[act.pick].label);
      return { ok: true };
    }};
  }
  canSend() { return true; }
  atBottom() { return false; }
  page(position) {
    const options = Array.from({ length: 10 }, (_, i) => ({ label: "Model " + (position - 5 + i) }));
    return { id: "page-" + position, kind: "model", q: "Scope: all | scoped", selector: "model", options, sel: 5, position, total: 53 };
  }
  render() {
    return div().id("outer").size_full().on_scroll_wheel(() => setShared("escaped", true))
      .child(framed(this, this.state.prompt.id, liveSelector(this, this.state.prompt, "Model", palette(theme()))));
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
    assert_eq!(rig.calls.borrow().shared.get("chosen"), None, "a page that just came takes no click");
    rig.advance(600);
    rig.click(95.0, 155.0);
    assert_eq!(rig.calls.borrow().shared.get("chosen"), Some(&json!("Model 9")));
    rig.done();
}

#[gpui::test]
fn a_question_with_many_options_scrolls_to_the_last_one(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let main = r#"
import { div } from "gpui-kit";
import { setShared, theme } from "herdr";
import Chat from "./mods/yuzora-chat/main.js";
import { Asks, questionCard } from "./mods/yuzora-chat/ai-question.js";
import { palette } from "./mods/yuzora-chat/ui.js";
export default class Question extends Chat {
  init(_, cx) {
    this.paneHeight = 538;
    this.input = { focus() {}, value: () => "" };
    const options = Array.from({ length: 14 }, (_, i) => ({ label: "Option " + i }));
    this.state = { agent: "claude", prompt: { id: "q1", kind: "question", header: "Pick", options, sel: 0 } };
    this.chatd = { call: async (_op, { act }) => { setShared("chosen", act.pick); this.asks.busy = null; return { ok: true }; } };
    this.asks = new Asks(this);
    cx.spawn(async (cx) => { this.acx = cx; this.asks.gate.clear(); cx.notify(); });
    this.asks.sync();
  }
  canSend() { return true; }
  redraw(cx) { cx.notify(); }
  render() {
    return div().size_full().child(questionCard(this, this.state.prompt, palette(theme())))
      .child(div().id("up").absolute().bottom(0).left(0).size(20).on_click((_e, cx) => { this.asks.follow(0); cx.notify(); }))
      .child(div().id("down").absolute().bottom(0).left(40).size(20).on_click((_e, cx) => { this.asks.follow(13); cx.notify(); }));
  }
}
"#;
    let mut rig = Rig::mount(cx, &staged, main, Opts::new((400.0, 420.0)));
    let chosen = |rig: &mut Rig, y| {
        rig.click(120.0, y);
        rig.settle();
        rig.calls.borrow().shared["chosen"].as_i64().unwrap()
    };
    rig.settle();
    rig.click(120.0, 60.0);
    assert_eq!(rig.calls.borrow().shared.get("chosen"), None, "a card that just came up takes no click");
    rig.advance(600);
    // The list starts under the header and is 219 px high.
    assert_eq!(chosen(&mut rig, 60.0), 0);
    assert!(chosen(&mut rig, 240.0) < 7, "not every option fits");
    rig.visual.simulate_event(ScrollEvent { position: point(px(120.0), px(150.0)), delta: ScrollDelta::Pixels(point(px(0.0), px(-2000.0))), ..Default::default() });
    rig.settle();
    assert_eq!(chosen(&mut rig, 240.0), 13, "the wheel reaches the last option");
    rig.click(10.0, 410.0);
    rig.advance(50); // a scroll asked for by the script waits for the next frame
    rig.advance(50);
    assert_eq!(chosen(&mut rig, 60.0), 0, "the arrows bring the first one back");
    rig.click(50.0, 410.0);
    rig.advance(50);
    rig.advance(50);
    assert_eq!(chosen(&mut rig, 240.0), 13, "and the last one");
    rig.done();
}

/// The context meter opens and closes by its own button and by a press beside it, and a spinner in its
/// view turns without building the view again, open or closed.
#[gpui::test]
fn a_spinner_beside_the_meter_builds_nothing(cx: &mut TestAppContext) {
    shell_init(cx);
    let main = r#"
import { View, div, svg } from "gpui-kit";
import { setShared, theme } from "herdr";
import { contextMeter } from "./mods/yuzora-chat/ai-context-meter.js";
import { palette } from "./mods/yuzora-chat/ui.js";
export default class Meter extends View {
  init() {
    this.paneWidth = 400;
    this.state = { agent: "claude", usage: { ctx: 50000, limit: 200000 } };
  }
  get meterOpen() { return this.isOpen; }
  set meterOpen(on) { this.isOpen = on; setShared("open", on); }
  agentName() { return "Claude"; }
  configure() {}
  render() {
    return div().relative().size_full().child(SPINNER)
      .child(div().absolute().bottom(0).right(0).child(contextMeter(this, palette(theme()), false)));
  }
}
"#;
    let turning = |rig: &mut Rig| {
        let before = rig.runtime.read_metrics().materializations();
        for _ in 0..5 {
            rig.advance(100);
        }
        rig.runtime.read_metrics().materializations() - before
    };
    let press = |rig: &mut Rig, x, y| {
        rig.click(x, y);
        rig.settle();
        rig.calls.borrow().shared.get("open").cloned()
    };
    // An open popover is built with every frame the rig draws, whatever is beside it.
    let open = ["div()", r#"svg("icons/spin.svg").size(12).spin(900)"#].map(|spinner| {
        let staged = Staged::new();
        let mut rig = Rig::mount(cx, &staged, &main.replace("SPINNER", spinner), Opts::new((400.0, 420.0)));
        assert_eq!(turning(&mut rig), 0, "closed");
        assert_eq!(press(&mut rig, 380.0, 404.0), Some(json!(true)));
        rig.advance(1000);
        (turning(&mut rig), rig, staged)
    });
    let [(without, plain, _), (with, mut rig, _staged)] = open;
    plain.done();
    assert_eq!(with, without, "open");
    assert_eq!(press(&mut rig, 380.0, 404.0), Some(json!(false)), "its button closes it");
    assert_eq!(press(&mut rig, 380.0, 404.0), Some(json!(true)));
    assert_eq!(press(&mut rig, 20.0, 200.0), Some(json!(false)), "and so does a press beside it");
    rig.advance(1000);
    assert_eq!(turning(&mut rig), 0, "closed again");
    rig.done();
}
