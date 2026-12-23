import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { settings } from "herdr";
import { Chevron } from "yuzora:chat";
import { MONO, icon, kindIcon, kindTint } from "./ui.js";
import { scrollArea } from "./scroll.js";
import { current, elapsed, spent, summary, toolsLabel, took, verb } from "./groups.js";

const glyph = (x) => kindIcon(x.kind, x.name);
export const callIcon = (x) => icon(glyph(x));
// A page fetched looks like a file read; a call that was declined or stopped did nothing: no color.
const tint = (t, x) => kindTint(t, x.s === "off" ? null : glyph(x) === "file" ? "read" : x.kind, x.s === "err");

const STACK = 6;

// A circle a call, in a 20 px box each with its ring around it; those there is no room for are counted.
function stack(calls, t) {
  const circle = (c, i) => div().flex().flex_none().h(22).min_w(22).ml(i ? -8 : -1).rounded(11).border_1().border_color(c.ring).bg(c.bg).items_center().justify_center();
  const shown = calls.length > STACK ? calls.slice(0, STACK - 1) : calls, left = calls.length - shown.length;
  const circles = shown.map((x, i) => {
    const c = tint(t, x);
    return circle(c, i).child(svg(callIcon(x)).size(10).text_color(c.fg));
  });
  if (left) circles.push(circle(kindTint(t), shown.length).pl(9).pr(5).font_family(MONO).text_size(9).text_color(t.muted).child("+" + left));
  // Drawn last to first: an earlier circle lies over the next one.
  return h_flex().flex_none().flex_row_reverse().mr(-1).children(circles.reverse());
}

export function toolCalls(r, t, id) {
  const { calls } = summary(r.seg), ms = r.asks ? null : took(r.seg, r.live ? Date.now() : undefined);
  // Folded, it says what runs; open, its rows do.
  const at = r.live && !r.asks && !r.expanded ? current(r.seg) : null, mono = settings().font_family;
  const mark = r.asks ? svg(icon("chat")).size(14).text_color(t.violet) : svg(icon("loader")).size(14).text_color(t.strong).spin(600);
  return h_flex().id(id).max_w("100%").gap(8).items_center().h(28).text_size(13).cursor_pointer()
    .text_color(r.live ? t.strong : t.muted).hover((s) => s.text_color(t.strong))
    .child(r.live ? h_flex().flex_none().size(20).items_center().justify_center().child(mark) : stack(calls, t))
    .child(div().flex_none().max_w("70%").truncate().font_medium().child(at ? verb(at, true) : toolsLabel(r.seg, r.live, r.asks)))
    .when(Boolean(at?.detail), (el) => el.child(div().min_w(0).truncate().text_size(11.5).text_color(t.faint).when(Boolean(mono), (d) => d.font_family(mono)).child(at.detail)))
    .when(ms !== null, (el) => el.child(div().flex_none().when(r.live, (d) => d.w(at?.detail ? 72 : 56)).font_family(MONO).text_size(11.5).text_color(t.faint).child((at?.detail ? "· " : "") + (r.live ? elapsed(ms) : spent(ms)))))
    .when(!r.asks, (el) => el.child(Chevron.new(id + "-chevron", { size: 14, color: t.faint, open: r.expanded })));
}

// What the tool op gave for an opened call: undefined while it is on its way.
export function toolBody(body, t, id, images) {
  const mono = settings().font_family;
  const code = (part, text, color) => scrollArea(id + part, 260, div()
    .px(12).py(8).rounded(8).bg(t.shell).text_size(12).line_height("18px").text_color(color)
    .when(Boolean(mono), (d) => d.font_family(mono)).child(text));
  const note = (text, color) => div().h(24).flex().items_center().text_size(12).text_color(color).child(text);
  const out = v_flex().w_full().gap(5).pt(2).pb(8);
  if (!body) return out.child(note("Loading…", t.faint));
  if (body.error) return out.child(note(body.error, t.danger));
  return out.when(Boolean(body.d), (el) => el.child(code("-args", body.d, t.foreground)))
    .when(Boolean(body.o), (el) => el.child(code("-result", body.o, t.muted)))
    .when(!body.d && !body.o && !images.length, (el) => el.child(note("No output", t.faint)))
    .children(images);
}

// What came of a call that has ended.
export const outcome = (x) => x.result || (x.s === "err" ? "Failed" : x.s === "off" ? "Stopped" : "");
export const outcomeColor = (t, x) => x.s === "err" ? t.danger : x.s === "off" ? t.muted : t.result;

export function toolCall(r, t, id, images) {
  // Commands stay in the terminal's font: Geist Mono joins " --" to the word before it.
  const x = r.tool, mono = settings().font_family;
  const trailing = r.live && !r.asks && x.t0 != null
    ? div().w(64).flex_none().pl(8).text_right().font_family(MONO).text_size(11.5).text_color(t.faint).child(elapsed(Date.now() - x.t0))
    : div().max_w("40%").min_w(0).pl(8).truncate().text_size(12).text_color(outcomeColor(t, x)).child(r.live ? "" : outcome(x));
  return div().w_full().pl(9.5).child(v_flex().w_full().pl(18).pt(r.first ? 4 : 0).border_l_1().border_color(t.dark ? t.line + "cc" : t.line)
    .child(h_flex().id(id).w_full().h(32).items_center().gap(8).text_size(13).cursor_pointer()
      .text_color(r.live ? t.strong : t.muted).hover((s) => s.text_color(t.strong))
      .child(svg(callIcon(x)).flex_none().size(14).text_color(tint(t, x).ink))
      .child(div().flex_none().max_w("45%").truncate().child(verb(x, r.live, r.asks)))
      .child(div().flex_1().min_w(0).truncate().text_size(11.5).text_color(t.faint).when(Boolean(mono), (d) => d.font_family(mono)).child(x.detail ?? ""))
      .child(trailing))
    .when(r.expanded, (el) => el.child(toolBody(r.body, t, id, images))));
}
