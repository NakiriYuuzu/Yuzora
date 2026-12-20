import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { icon } from "./ui.js";

// Only a reasoning summary the harness wrote to its visible session.
export function reasoning(chat, r, t, id) {
  const open = chat.open.has(r.key);
  const text = r.e.t ?? "";
  const first = text.replace(/\*\*/g, "").split("\n").map((s) => s.trim()).find(Boolean);
  const live = r.e === chat.entries.at(-1) && chat.state?.working;
  return v_flex().w_full().gap(6)
    .child(h_flex().id(id).h(28).gap(8).items_center().cursor_pointer().text_size(13).text_color(t.muted)
      .hover((s) => s.text_color(t.foreground))
      .child(svg(icon(live ? "spinner" : "orbit")).flex_none().size(16).text_color(t.teal).when(live, (s) => s.spin(1100)))
      .child(div().flex_none().font_medium().child(live ? "Thinking…" : "Reasoning"))
      .when(!open && Boolean(first), (el) => el.child(div().min_w(0).truncate().text_color(t.dim).child(first)))
      .child(svg(icon(open ? "chevron-down" : "chevron-right")).flex_none().size(14)))
    .when(open, (el) => el.child(div().ml(8).pl(18).border_l_1().border_color(t.border)
      .text_size(13.5).line_height("22px").text_color(t.muted).child(chat.md(id + "-summary", text))));
}
