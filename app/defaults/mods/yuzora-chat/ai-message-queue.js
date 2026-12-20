import { div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { icon } from "./ui.js";

// The outstanding question stays above the draft. Each row is an actual
// response, numbered in the very same order as the live terminal.
export function messageQueue(chat, p, t) {
  return v_flex().id("yzc-questions").w_full().p(6).gap(3).rounded(16).bg(t.shell)
    .child(h_flex().h(24).px(6).items_center().gap(7).text_size(11).text_color(t.muted)
      .child(svg(icon("list")).size(14))
      .child(div().min_w(0).flex_1().truncate().child(chat.agentName() + " is waiting for your answer"))
      .child(div().id("yzc-prompt-cancel").rounded(12).px(6).cursor_pointer().hover((s) => s.bg(t.hover))
        .on_click((_e, cx) => { chat.keys(["esc"]); cx.notify(); }).child("Cancel")))
    .when(Boolean(p.q), (el) => el.child(div().id("yzc-prompt-q").max_h(96).overflow_y_scrollbar()
      .px(7).py(5).text_color(t.foreground).text_size(13).line_height("19px").child(p.q)))
    .children(p.options.map((o, j) =>
      h_flex().id("yzc-opt-" + j).w_full().min_h(32).px(8).py(6).gap(8).items_center().rounded(12).cursor_pointer()
        .bg(t.surface).border_1().border_color(j === p.sel ? t.violet + "90" : t.border).text_color(t.foreground)
        .hover((s) => s.bg(t.raised)).on_click((_e, cx) => { chat.answer(j, p); cx.notify(); })
        .child(div().flex_none().w(14).text_center().text_size(11).text_color(t.dim).child(String(j + 1)))
        .child(div().flex_1().min_w(0).text_size(12.5).child(o))
        .child(svg(icon("return")).size(13).text_color(j === p.sel ? t.violet : t.dim))));
}
