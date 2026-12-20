import { div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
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

export function contextMeter(chat, t, compact) {
  const state = chat.state;
  const left = remaining(state);
  const query = state?.agent === "agy" || state?.agent === "claude";
  if (left === null && !query) return null;
  const meter = h_flex().id("yzc-context").flex_none().h(28).px(compact ? 2 : 8).gap(5).items_center()
    .rounded(14).text_color(t.muted)
    .tooltip((left == null ? "Check remaining context" : left + "% context remaining") + (query ? " · /context" : ""))
    .when(query, (el) => el.cursor_pointer().hover((d) => d.bg(t.hover))
      .on_click((_e, cx) => { chat.configure("/context"); cx.notify(); }));
  if (left === null) return meter.child(svg(icon("ring/100")).size(16))
    .when(!compact || chat.paneWidth >= 430, (el) => el.child(div().text_size(12).child("Context")));
  const color = left <= 10 ? t.danger : left <= 30 ? t.warning : t.muted;
  const step = Math.max(5, Math.round(left / 5) * 5);
  const ring = div().relative().size(16).flex_none()
    .child(svg(icon("ring/100")).absolute().top(0).left(0).size(16).text_color(t.border))
    .when(left > 0, (el) => el.child(svg(icon("ring/" + String(step).padStart(3, "0"))).absolute().top(0).left(0).size(16).text_color(color)));
  return meter.child(ring)
    .child(div().text_size(12).font_medium().text_color(color).child(left + (compact ? "%" : "% left")));
}
