import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { settings } from "herdr";
import { motion } from "yuzora:core";
import { popover } from "./popover.js";
import { icon } from "./ui.js";

// A direct /context result includes reserved space. Otherwise use the
// configured token ceiling before falling back to a rounded status line.
export function remaining(state) {
  const u = state?.usage, screen = state?.screen;
  if (Number.isFinite(screen?.remaining)) return Math.max(0, Math.min(100, screen.remaining));
  if (state?.agent === "claude" || state?.agent === "agy") {
    const limit = u?.limit || screen?.win;
    if (limit > 0 && Number.isFinite(u?.ctx)) return Math.max(0, Math.min(100, Math.round((1 - u.ctx / limit) * 1000) / 10));
    return Number.isFinite(screen?.statusLeft) ? Math.max(0, Math.min(100, screen.statusLeft)) : null;
  }
  const win = screen?.win > 0 ? screen.win : u?.win;
  const used = screen?.ctxPct ?? (Number.isFinite(u?.ctx) && win > 0 ? u.ctx / win * 100 : null);
  return Number.isFinite(used) ? Math.max(0, Math.min(100, Math.round((100 - used) * 10) / 10)) : null;
}

// Tokens in use and the room for them, when the harness says both.
export function tokens(state) {
  const u = state?.usage, screen = state?.screen;
  const room = u?.limit || (screen?.win > 0 ? screen.win : u?.win);
  return Number.isFinite(u?.ctx) && room > 0 ? { used: u.ctx, room } : null;
}

const short = (n) => n >= 1e6 ? +(n / 1e6).toFixed(1) + "M" : n >= 1000 ? (n / 1000).toFixed(n >= 10000 ? 0 : 1) + "k" : String(n);

// The commands of each harness that act on its context.
const QUERY = new Set(["claude", "agy"]);
const COMPACT = new Set(["claude", "codex", "pi"]);

function panel(chat, t, left, color, room, beside) {
  const { agent } = chat.state, n = tokens(chat.state), width = Math.max(180, Math.min(288, beside)), bar = width - 26;
  const row = (tint, name, count, share) => h_flex().w_full().h(24).px(6).gap(8).items_center().text_size(12)
    .child(div().flex_none().size(8).rounded(3).bg(tint)).child(div().flex_1().min_w(0).text_color(t.muted).child(name))
    .when(count !== null, (el) => el.child(div().flex_none().text_color(t.dim).child(short(count))))
    .child(div().flex_none().w(40).text_right().text_color(t.dim).child(+share.toFixed(1) + "%"));
  const act = (command) => (_e, cx) => { chat.meterOpen = false; chat.configure(command); cx.notify(); };
  // The bottom padding is the gap above the button (Popover has no offset).
  return div().pb(8).child(v_flex().id("yzc-context-panel").w(width).p(12).gap(8).rounded(16).bg(t.popover).border_1().border_color(t.border).shadow_lg()
    .child(h_flex().w_full().items_center().child(div().flex_1().text_size(14).font_medium().text_color(t.strong).child("Context"))
      .when(room > 0, (el) => el.child(div().text_size(12).text_color(t.dim).child(n ? short(n.used) + " of " + short(room) : short(room) + " window"))))
    .when(left !== null, (el) => el
      .child(div().w(bar).h(8).rounded(4).bg(t.raised).overflow_hidden()
        .child(div().id("yzc-context-bar-" + settings().zoom).h(8).rounded(4).bg(color).w(Math.round(bar * (100 - left) / 100))
          .transition("width", motion("base"))))
      .child(v_flex().w_full().child(row(color, "Used", n && n.used, 100 - left)).child(row(t.raised, "Left", n && Math.max(0, n.room - n.used), left))))
    .when(left === null, (el) => el.child(div().text_size(12).line_height("18px").text_color(t.dim).child(chat.agentName() + " hasn't said how much is left yet.")))
    .when(QUERY.has(agent), (el) => el.child(h_flex().id("yzc-context-check").w_full().h(32).px(6).gap(8).items_center().rounded(8).cursor_pointer()
      .text_size(12).text_color(t.foreground).hover((s) => s.bg(t.hover)).on_click(act("/context"))
      .child(div().flex_1().min_w(0).child(left === null ? "Check now" : "Show the breakdown")).child(div().flex_none().text_color(t.dim).child("/context"))))
    .when(COMPACT.has(agent), (el) => el.child(h_flex().w_full().mt(4).pt(12).gap(8).items_center().border_t_1().border_color(t.border)
      .child(div().flex_1().min_w(0).truncate().text_size(12).text_color(t.dim).child("Summarize older turns"))
      .child(h_flex().id("yzc-context-compact").flex_none().h(28).px(12).items_center().rounded(14).cursor_pointer().bg(t.solid).text_color(t.solid_foreground)
        .text_size(12).font_medium().hover((s) => s.opacity(0.88)).tooltip("/compact").on_click(act("/compact")).child("Compact now")))));
}

// beside: from the button's right edge to the start of the message box.
export function contextMeter(chat, t, compact, beside) {
  const state = chat.state, said = remaining(state), { session, usage, screen } = state ?? {};
  // A dialog covers the CLI's footer, and with it the number: the last one stands meanwhile.
  const covered = state?.prompt || state?.panel || state?.blocked;
  if (said !== null) chat.leftSaid = { session, left: said };
  else if (!covered) chat.leftSaid = null;
  const left = said ?? (session && chat.leftSaid?.session === session ? chat.leftSaid.left : null);
  const room = usage?.limit || (screen?.win > 0 ? screen.win : usage?.win) || 0;
  if (left === null && !room && !QUERY.has(state?.agent)) return null;
  const color = left === null ? t.dim : left <= 10 ? t.full : left <= 30 ? t.near : t.strong;
  const open = Boolean(chat.meterOpen);
  const layer = (share, tint) => svg(icon("ring/" + String(share).padStart(3, "0"))).absolute().top(0).left(0).size(16).text_color(tint);
  const ring = div().relative().size(16).flex_none().child(layer(100, t.line));
  if (left > 0) ring.child(layer(Math.max(2, Math.round(left / 2) * 2), color));
  // No share of a window it can't know: the tokens in use are what the transcript says.
  const used = left === null && Number.isFinite(usage?.ctx) ? short(usage.ctx) : null;
  const label = left === null ? used ?? "Context" : Math.round(left) + (compact ? "%" : "% left");
  const tip = left !== null ? Math.round(left) + "% context remaining" : used ? used + " tokens in context" : room ? short(room) + " context window" : "Context";
  const trigger = h_flex().id("yzc-context").flex_none().h(32).px(compact ? 4 : 10).gap(6).items_center().rounded(16)
    .text_size(12).font_medium().text_color(color).cursor_pointer().hover((s) => s.bg(t.hover)).when(open, (el) => el.bg(t.hover))
    .when(!open, (el) => el.tooltip(tip))
    .child(ring).when(left !== null || Boolean(used) || !compact || chat.paneWidth >= 430, (el) => el.child(label));
  return popover("yzc-context-pop", "bottom_right", open, (on, cx) => { chat.meterOpen = on; cx.notify(); }, trigger, () => panel(chat, t, left, color, room, beside));
}
