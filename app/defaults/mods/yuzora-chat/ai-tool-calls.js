import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { settings } from "herdr";
import { icon } from "./ui.js";

function mark(x, t) {
  const name = x.name || x.ti || "";
  if (x.s === "err") return ["alert", t.danger];
  if (/grep|find|glob|search|web/i.test(name)) return ["search", t.sky];
  if (/read|open|view|list/i.test(name)) return ["file", t.violet];
  if (/edit|write|patch/i.test(name)) return ["pencil", t.orange];
  return ["terminal", t.muted];
}

export function toolCall(r, t, id, images) {
  const x = r.tool;
  const [glyph, color] = mark(x, t);
  const mono = settings().font_family;
  const code = (part, text, color) => div().id(id + part).w_full().max_h(260).overflow_y_scroll()
    .px(10).py(7).rounded(8).bg(t.shell).text_size(12).text_color(color)
    .when(Boolean(mono), (d) => d.font_family(mono)).child(text);
  return v_flex().w_full().pl(10)
    .child(v_flex().pl(16).gap(5).pb(r.expanded ? 6 : 0).border_l_1().border_color(t.border)
      .child(h_flex().id(id).w_full().h(30).items_center().gap(8).rounded(6).cursor_pointer()
        .hover((s) => s.bg(t.hover))
        .child(svg(icon(glyph)).size(14).text_color(color))
        .child(div().flex_1().min_w(0).truncate().text_size(13).text_color(t.foreground).child(x.ti || x.name))
        .child(x.s === "run" ? svg(icon("spinner")).size(13).text_color(t.violet).spin(900)
          : div().text_size(12).text_color(x.s === "err" ? t.danger : t.muted).child(x.s === "err" ? "Failed" : "Done"))
        .child(svg(icon(r.expanded ? "chevron-down" : "chevron-right")).size(13).text_color(t.dim)))
      .when(r.expanded && Boolean(x.d), (el) => el.child(code("-args", x.d, t.foreground)))
      .when(r.expanded && Boolean(x.o), (el) => el.child(code("-result", x.o, t.muted)))
      .children(images));
}

export function toolCalls(r, t, id) {
  const items = r.e.tools;
  const running = items.filter((x) => x.s === "run").length;
  const failed = items.filter((x) => x.s === "err").length;
  const count = items.length + (items.length === 1 ? " tool call" : " tool calls");
  const title = running > 1 ? "Running " + running + " tools" : running ? "Running · " + items.find((x) => x.s === "run").ti : count;
  return v_flex().w_full().cursor_pointer()
    .child(h_flex().id(id).gap(8).items_center().h(28).text_size(13).text_color(t.muted)
      .hover((s) => s.text_color(t.foreground))
      .child(h_flex().flex_none().items_center().children(items.slice(0, 4).map((x, i) => {
        const [glyph, color] = mark(x, t);
        return div().flex().size(20).ml(i ? -6 : 0).rounded(10).border_1().border_color(t.border)
          .bg(t.surface).items_center().justify_center().child(svg(icon(glyph)).size(11).text_color(color));
      })))
      .child(div().min_w(0).truncate().font_medium().child(title))
      .when(running > 0, (el) => el.child(svg(icon("spinner")).size(12).text_color(t.violet).spin(900)))
      .when(failed > 0, (el) => el.child(div().text_size(12).text_color(t.danger).child(failed + " failed")))
      .child(svg(icon(r.expanded ? "chevron-down" : "chevron-right")).size(14).text_color(t.dim)));
}
