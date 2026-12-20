import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { icon } from "./ui.js";

export function checkpoint(chat, r, t, id) {
  const open = chat.open.has(r.key);
  const line = () => div().flex_1().h(1).bg(t.border);
  return v_flex().w_full().gap(8)
    .child(h_flex().id(id).w_full().h(40).gap(8).items_center().text_color(t.dim)
      .when(Boolean(r.e.t), (el) => el.cursor_pointer().hover((s) => s.text_color(t.sky)))
      .child(line()).child(svg(icon("checkpoint")).size(13).text_color(t.sky))
      .child(div().text_size(11.5).child("Context compacted"))
      .when(Boolean(r.e.t), (el) => el.child(svg(icon(open ? "chevron-down" : "chevron-right")).size(12)))
      .child(line()))
    .when(open && Boolean(r.e.t), (el) => el.child(div().px(14).py(10).rounded(12).bg(t.shell)
      .text_size(13).text_color(t.muted).child(chat.md(id + "-summary", r.e.t))));
}
