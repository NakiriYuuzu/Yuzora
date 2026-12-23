import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { Chevron, Orbit, Shimmer, Spark } from "yuzora:chat";
import { MONO, icon } from "./ui.js";
import { chainLabel, count, elapsed, summary, took, verb } from "./groups.js";
import { callIcon, outcome, outcomeColor, toolBody } from "./ai-tool-calls.js";

// Only a reasoning summary the harness wrote to its visible session.
export function reasoning(r, t, id) {
  const { calls } = summary(r.seg), live = r.live && !r.asks, ms = live ? took(r.seg, Date.now()) : null;
  return h_flex().id(id).h(28).gap(8).items_center().cursor_pointer().text_size(13)
    .text_color(r.live ? t.strong : t.muted).hover((s) => s.text_color(t.strong))
    .child(h_flex().flex_none().size(20).items_center().justify_center()
      .child(Spark.new(id + "-spark", { size: 15, color: r.live ? t.teal500 : t.faint, accent: t.spark, live })))
    // The one text that shimmers: each text lit for the first time stays in the window's atlas.
    .child(live ? Shimmer.new(id + "-title", { text: "Thinking", size: 13, base: t.strong, highlight: t.glow, live: true, weight: 500 })
      : div().flex_none().font_medium().child(chainLabel(r.seg, r.live, r.asks)))
    .when(ms !== null, (el) => el.child(div().flex_none().w(56).font_family(MONO).text_size(11.5).text_color(t.faint).child(elapsed(ms))))
    .when(!r.live && calls.length > 0, (el) => el.child(div().flex_none().text_color(t.faint).child("· " + count(calls.length, "lookup"))))
    .when(!r.live, (el) => el.child(Chevron.new(id + "-chevron", { size: 14, color: t.faint, open: r.expanded })));
}

function node(r, t, id) {
  const tool = r.tool, live = r.live && !r.asks, failed = tool?.s === "err";
  const mark = tool ? svg(failed ? icon("alert") : callIcon(tool)).size(live ? 12 : 14).text_color(live ? t.teal : failed ? t.rose : t.faint)
    : div().size(7).rounded(4).bg(!live ? t.dot : t.dark ? t.teal : t.teal500);
  return h_flex().flex_none().relative().w(20).h(24).items_center().justify_center()
    .when(live, (el) => el.child(h_flex().absolute().inset_0().items_center().justify_center().child(Orbit.new(id + "-orbit", { size: 18, color: t.teal500, live: true }))))
    .child(mark);
}

// The line to the next step fades on its way, in steps too small to see.
const FADE = 6;
const thread = (t) => Array.from({ length: FADE }, (_, i) =>
  t.line.slice(0, 7) + Math.round(255 * (1 - (t.dark ? 0.7 : 0.6) * i / (FADE - 1))).toString(16).padStart(2, "0"));

// One stop of the timeline. The line to the next one is part of the row, so rows leave no gap between them.
export function reasoningStep(chat, r, t, id, images) {
  const tool = r.tool;
  const body = tool ? v_flex().w_full()
    .child(h_flex().w_full().h(24).pt(2).gap(8).items_center().text_size(13).cursor_pointer().hover((s) => s.text_color(t.strong))
      .text_color(r.live ? t.strong : t.muted)
      .child(div().flex_none().child(verb(tool, r.live, r.asks)))
      .child(div().flex_1().min_w(0).truncate().text_color(r.live ? t.strong : t.faint).child(tool.detail ?? ""))
      .when(tool.s === "err" || tool.s === "off", (el) => el.child(div().max_w("40%").min_w(0).pl(8).truncate().text_size(12).text_color(outcomeColor(t, tool)).child(outcome(tool)))))
    .when(r.expanded, (el) => el.child(toolBody(r.body, t, id, images)))
    : div().w_full().pt(2).text_size(13.5).line_height("22px").child(chat.md(id + "-text", r.e.t ?? "", r.live && !r.asks ? t.thinking : t.thought));
  return h_flex().relative().w_full().items_start().gap(12).pt(r.first ? 8 : 0).pb(r.last ? 4 : 12)
    .when(!r.last, (el) => el.child(v_flex().absolute().left(9.5).top(r.first ? 30 : 22).bottom(0).w(1)
      .children(thread(t).map((color) => div().flex_1().w_full().bg(color)))))
    .child(node(r, t, id))
    .child(div().id(id).flex_1().min_w(0).child(body));
}
