import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { icon } from "./ui.js";

const STRIPS = 16;

// Where the harness compacted its context. Not a point to go back to: none of them says how from here.
export function checkpoint(chat, r, t, id) {
  const open = chat.open.has(r.key), more = Boolean(r.e.t);
  // A hairline that fades out toward its end: `from` 0 is the left one.
  const line = (from) => h_flex().flex_1().h(1).children(Array.from({ length: STRIPS }, (_, i) =>
    div().flex_1().h(1).bg(t.border.slice(0, 7) + Math.round(parseInt(t.border.slice(7), 16) * Math.abs(from - (i + 0.5) / STRIPS)).toString(16).padStart(2, "0"))));
  return v_flex().w_full().gap(8)
    .child(h_flex().id(id).w_full().h(40).gap(8).items_center().text_color(t.dim)
      .when(more, (el) => el.cursor_pointer().hover((s) => s.text_color(t.foreground)))
      .child(line(0)).child(h_flex().flex_none().gap(6).items_center().child(svg(icon("history")).size(12).text_color(t.dim))
        .child(div().text_size(11.5).child("Context compacted"))
        .when(more, (el) => el.child(svg(icon(open ? "chevron-down" : "chevron-right")).size(12).text_color(t.dim))))
      .child(line(1)))
    .when(open && more, (el) => el.child(div().px(14).py(10).rounded(12).bg(t.shell)
      .text_size(13).line_height("21px").child(chat.md(id + "-summary", r.e.t, t.muted))));
}
