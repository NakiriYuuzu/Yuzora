import { div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { settings } from "herdr";
import { icon } from "./ui.js";

// Keep the exact choices and their indices, including a harness's once/always
// distinction. A plain question with Yes/No answers is still a question.
export function isApproval(p) {
  const request = /\b(allow|permission|approve|approval|authorize|would you like to run|do you want to (?:proceed|run|make|allow|apply|execute)|requires? (?:your )?confirmation|trust the files)\b/i;
  return (request.test(p.q ?? "") || p.options.some((o) => /^(?:allow|approve|deny|reject)\b/i.test(o))) &&
    p.options.some((o) => /^(?:yes|allow|approve|accept|proceed|run)\b/i.test(o));
}

export function toolApproval(chat, p, t) {
  const mono = settings().font_family;
  return v_flex().id("yzc-approval").w_full().gap(10).p(12).rounded(12).bg(t.surface)
    .border_1().border_color(t.border).shadow_xs()
    .child(h_flex().items_center().gap(8)
      .child(svg(icon("shield")).size(16).text_color(t.orange))
      .child(div().min_w(0).truncate().flex_1().text_size(14).font_medium().text_color(t.foreground).child("Approval required"))
      .child(div().text_size(12).text_color(t.dim).child(chat.agentName())))
    .when(Boolean(p.q), (el) => el.child(div().id("yzc-prompt-q").w_full().p(10).rounded(8).bg(t.shell)
      .max_h(126).overflow_y_scrollbar().text_size(12).line_height("18px").text_color(t.foreground)
      .when(Boolean(mono), (d) => d.font_family(mono)).child(p.q)))
    .child(h_flex().w_full().flex_wrap().items_center().justify_end().gap(6)
      .child(div().id("yzc-prompt-cancel").flex_none().h(32).px(10).flex().items_center().rounded(16).cursor_pointer()
        .text_size(13).text_color(t.muted).hover((s) => s.bg(t.hover)).tooltip("Cancel (Esc)")
        .on_click((_e, cx) => { chat.keys(["esc"]); cx.notify(); }).child("Cancel"))
      .children(p.options.map((o, j) => {
        const once = /^(yes|allow|approve|accept|proceed|run)\b/i.test(o) && !/always|session|don't ask|never ask|remember|all /i.test(o);
        return h_flex().id("yzc-opt-" + j).max_w("100%").min_h(32).px(13).py(5).gap(6).rounded(16).items_center()
          .cursor_pointer().bg(once ? t.solid : t.raised).text_color(once ? t.solid_foreground : t.foreground)
          .hover((s) => s.opacity(0.84)).tooltip(o).on_click((_e, cx) => { chat.answer(j, p); cx.notify(); })
          .child(div().flex_none().text_size(11).opacity(0.65).child(String(j + 1)))
          .child(div().min_w(0).text_size(13).font_medium().child(o));
      })));
}
