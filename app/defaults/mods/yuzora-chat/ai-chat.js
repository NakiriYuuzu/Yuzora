import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { ChatImage } from "yuzora:chat";
import { pieces as draftPieces } from "./draft.js";
import { icon, inset, inlineSize } from "./ui.js";
import { reasoning } from "./ai-reasoning.js";
import { toolCall, toolCalls } from "./ai-tool-calls.js";
import { checkpoint } from "./ai-checkpoint.js";

export function chip(name, t, bg) {
  return h_flex().min_w(0).h(24).px(8).gap(5).items_center().rounded(7).bg(bg).text_size(11.5).text_color(t.foreground)
    .child(svg(icon(/^image/i.test(name) ? "image" : "chat")).size(12).text_color(t.muted))
    .child(div().min_w(0).truncate().child(name));
}

export function replyActions(t, vote, act) {
  const button = (name, label) => h_flex().id("yzc-reply-" + name).size(28).items_center().justify_center()
    .rounded(14).cursor_pointer().text_color(vote === name ? t.violet : t.dim)
    .when(vote === name, (el) => el.bg(t.violet + "14"))
    .hover((el) => el.bg(t.hover).text_color(t.foreground)).tooltip(label)
    .on_click((_e, cx) => { cx.stop_propagation(); act(name, cx); })
    .child(svg(icon(name)).size(14));
  return h_flex().h(28).items_center().gap(2)
    .child(button("copy", "Copy reply"))
    .child(button("up", "Mark helpful in this pane"))
    .child(button("down", "Mark unhelpful in this pane"))
    .child(button("again", "Put the last prompt back in the composer"));
}

// Only opaque handles, local selections, and the diagram renderer's PNGs.
// The separate measuring pass doesn't need to decode an image.
export function pictureFrame(chat, key, source, t, bubble = false) {
  const width = (chat.width || 480) - 2 * inset(chat.width);
  const { w, h } = inlineSize(width, bubble);
  const frame = div().flex_none().w(w).max_w("100%").h(h).overflow_hidden().rounded(10).bg(t.shell);
  if (key.startsWith("yzcm-")) return frame;
  return frame.child(ChatImage.new(key, { ...source, aspect: w / h }).size_full());
}

function pictures(chat, entry, id, t, bubble = false) {
  const items = entry.images?.length ? entry.images : entry.previews;
  if (!items?.length) return [];
  return items.map((item, i) => {
    const source = typeof item === "string" ? { handle: item } : { path: item.path };
    return pictureFrame(chat, id + "-image-" + i, source, t, bubble);
  });
}

function userBubble(chat, entry, text, t, pending, id) {
  const ps = draftPieces(text);
  const lead = ps.findIndex((p) => !p.attachment && p.text.trim());
  const chips = ps.slice(0, lead < 0 ? ps.length : lead).filter((p) => p.attachment);
  const rest = chips.length ? ps.slice(lead < 0 ? ps.length : lead).map((p) => p.text ?? "[" + p.attachment + "]").join("").trim() : text;
  const bubble = v_flex().min_w(0).max_w("85%").px(14).py(8).gap(7).rounded(20).rounded_br(6)
    .bg(t.raised).border_1().border_color(t.shell).text_size(14).line_height("21px").text_color(t.foreground)
    .when(pending, (el) => el.opacity(0.62))
    .children(pictures(chat, entry, id, t, true))
    .when(!entry.images?.length && !entry.previews?.length && chips.length > 0, (el) => el.child(h_flex().flex_wrap().gap(6).children(chips.map((p) => chip(p.attachment, t, t.background)))))
    .when(Boolean(rest), (el) => el.child(chat.plain(id, rest)));
  return h_flex().w_full().justify_end().child(bubble);
}

function reply(chat, r, t, id) {
  const body = v_flex().w_full().gap(10).text_size(15).line_height("28px").text_color(t.foreground);
  if (r.shown) {
    const part = (s, i) => chat.markdown(id("md") + (r.whole === 1 ? "" : "-" + i), s).stream_fade(350);
    body.child(r.whole === 1 ? part(r.shown[0], 0) : v_flex().w_full().gap(12).children(r.shown.map(part)));
  } else if (!r.ps) {
    if (r.e.t) body.child(chat.md(id("md"), r.e.t));
  } else r.ps.forEach((p, j) => body.child(p.mermaid === undefined ? chat.md(id("md" + j), p.md) : chat.mermaid(p, t, id("mm" + j))));
  return body.children(pictures(chat, r.e, id("assistant"), t));
}

// Rows are built in a virtual list and in a separate measuring pass. Only the
// list owns click handlers. The two passes need identical geometry and unique IDs.
export function chatRow(chat, r, t, tag, actions) {
  const id = (s) => "yzc" + tag + "-" + s + "-" + (chat.state?.session ?? "") + r.key;
  let inner;
  switch (r.kind) {
    case "earlier":
      inner = h_flex().w_full().justify_center().child(div().id(id("earlier")).px(12).h(26).flex().items_center().rounded(13)
        .bg(t.surface).border_1().border_color(t.border).text_size(11.5).text_color(t.muted).cursor_pointer()
        .hover((s) => s.bg(t.hover).text_color(t.foreground))
        .child(chat.loadingEarlier ? "Loading…" : "Show " + chat.first + " earlier"));
      break;
    case "hello":
      inner = v_flex().w_full().items_center().gap(8).pt(48)
        .child(svg(icon("sparkle")).size(20).text_color(t.violet))
        .child(div().text_size(18).font_medium().text_color(t.foreground).child("What should " + chat.agentName() + " do?"))
        .child(div().text_size(13).text_color(t.muted).child(chat.state?.agent === "codex"
          ? "Type $ for skills, @ for files or / for commands." : "Type @ for a file or / for a command."));
      break;
    case "pending": inner = userBubble(chat, r.p, r.p.held ? r.p.held + " " + r.p.text : r.p.text, t, true, id("u")); break;
    case "foot":
      return div().w_full().h(40).px(inset(chat.width)).child(actions || (chat.waiting() ? chat.typing(t) : div()));
    case "user": inner = userBubble(chat, r.e, r.e.t ?? "", t, false, id("u")); break;
    case "assistant": inner = reply(chat, r, t, id); break;
    case "thinking": inner = reasoning(chat, r, t, id("reasoning")); break;
    case "tools": inner = toolCalls(r, t, id("toolCalls")); break;
    case "tool": inner = toolCall(r, t, id("tool"), r.expanded ? pictures(chat, r.tool, id("tools"), t) : []); break;
    case "checkpoint": inner = checkpoint(chat, r, t, id("checkpoint")); break;
    case "error": inner = chat.errorCard(r.e, t, id("err")); break;
    default: return div();
  }
  const compact = r.kind === "thinking" || r.kind === "tools" || r.kind === "tool";
  return div().w_full().px(inset(chat.width)).pt(compact ? 2 : 10).pb(compact ? 2 : 8)
    .when(Boolean(r.full && r.h), (el) => el.h(r.h).overflow_hidden()).child(inner);
}
