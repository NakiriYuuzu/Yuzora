import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { settings } from "herdr";
import { ChatImage, Orbit, Pulse, Shimmer } from "yuzora:chat";
import { pieces as draftPieces } from "./draft.js";
import { icon, inset, inlineSize } from "./ui.js";
import { fade } from "./scroll.js";
import { reasoning, reasoningStep } from "./ai-reasoning.js";
import { toolCall, toolCalls } from "./ai-tool-calls.js";
import { checkpoint } from "./ai-checkpoint.js";
import { elapsed, took } from "./groups.js";

export function chip(name, t, bg) {
  return h_flex().min_w(0).h(24).px(8).gap(5).items_center().rounded(7).bg(bg).text_size(11.5).text_color(t.foreground)
    .child(svg(icon(/^image/i.test(name) ? "image" : "chat")).size(12).text_color(t.muted))
    .child(div().min_w(0).truncate().child(name));
}

// copied: for a moment after the copy, the row says so at its end, where it moves nothing.
export function replyActions(t, vote, act, copied) {
  const on = { up: [vote === "up", t.indigo, "up-on"], down: [vote === "down", t.danger, "down-on"], copy: [copied, t.indigo, "check"] };
  const button = (name, label) => {
    const [active, color, mark] = on[name] ?? [];
    return h_flex().id("yzc-reply-" + name).size(28).items_center().justify_center()
      .rounded(14).cursor_pointer().text_color(active ? color : t.faint)
      .hover((el) => el.bg(t.hover).text_color(active ? color : t.strong)).tooltip(label)
      .on_click((_e, cx) => { cx.stop_propagation(); act(name, cx); })
      .child(svg(icon(active ? mark : name)).size(14));
  };
  return h_flex().h(28).ml(-6).items_center().gap(2)
    .child(button("copy", "Copy reply"))
    .child(button("up", "Mark helpful in this pane"))
    .child(button("down", "Mark unhelpful in this pane"))
    .child(button("again", "Put the last prompt back in the composer"))
    .when(Boolean(copied), (el) => el.child(div().pl(4).text_size(12).text_color(t.dark ? t.muted : t.dim).child("Copied")));
}

// Under the last row until the reply, or a group of its own, shows what the agent does.
function thinkingLine(t, id) {
  return h_flex().h(28).gap(8).items_center()
    .child(Orbit.new(id + "-orb", { size: 14, colors: ["#818cf8", "#e879f9", "#38bdf8"], live: true, period: 1600 }))
    .child(Shimmer.new(id + "-text", { text: "Thinking", size: 14, base: t.faint, highlight: t.dark ? "#c7d2fe" : "#6366f1", live: true }));
}

// Back to the end of the thread, 12 px above it. Its dot moves while a reply is written there (`live`).
export function jumpPill(t, unseen, act, live = false) {
  return h_flex().absolute().bottom(12).left(0).right(0).justify_center()
    .child(h_flex().id("yzc-latest").h(32).px(8).gap(6).items_center().rounded(16).bg(t.dark ? t.raised : t.popover).border_1().border_color(t.border).shadow_md()
      .text_size(12.5).font_medium().text_color(t.foreground).cursor_pointer().hover((s) => s.text_color(t.strong))
      .tooltip("Scroll to the end").on_click((_e, cx) => act(cx))
      .when(unseen, (el) => el.child(h_flex().pl(4).gap(6).items_center().child(live ? Pulse.new("yzc-latest-dot", { size: 6, color: t.indigo, low: 0.3 })
        : div().flex_none().size(6).rounded(3).bg(t.indigo)).child("New reply")))
      .child(svg(icon("arrow-down")).size(16)));
}

export const threadEnd = (t) => fade(t.background);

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
  // In pixels, and in the text's id: a text view keeps the lines it was broken into at another width.
  const room = Math.floor(((chat.width || 480) - 2 * inset(chat.width)) * 0.85);
  const ink = t.dark ? t.strong : t.foreground;
  const bubble = v_flex().min_w(0).max_w(room).px(14).py(8).gap(7).rounded(20).rounded_br(6)
    .bg(t.raised).border_1().border_color(t.shell).text_size(14).line_height("19px").text_color(ink)
    .when(pending, (el) => el.opacity(0.62))
    .children(pictures(chat, entry, id, t, true))
    .when(!entry.images?.length && !entry.previews?.length && chips.length > 0, (el) => el.child(h_flex().flex_wrap().gap(6).children(chips.map((p) => chip(p.attachment, t, t.background)))))
    .when(Boolean(rest), (el) => el.child(chat.plain(id + "-" + room, rest, ink)));
  return h_flex().w_full().justify_end().child(bubble);
}

function reply(chat, r, t, id) {
  const body = v_flex().w_full().gap(10).text_size(15).line_height("28px").text_color(t.foreground);
  if (r.shown) {
    const part = (s, i) => chat.text(id("md") + (r.whole === 1 ? "" : "-" + i), s, t.foreground).stream_fade(350);
    body.child(v_flex().w_full().gap(4).child(r.whole === 1 ? part(r.shown[0], 0) : v_flex().w_full().gap(12).children(r.shown.map(part)))
      .child(Pulse.new(id("more"), { size: 8, color: "#818cf8", to: "#d946ef", low: 0.45 })));
  } else if (!r.ps) {
    if (r.e.t) body.child(chat.md(id("md"), r.e.t, t.foreground));
  } else r.ps.forEach((p, j) => body.child(p.mermaid === undefined ? chat.md(id("md" + j), p.md, t.foreground) : chat.mermaid(p, t, id("mm" + j))));
  return body.children(pictures(chat, r.e, id("assistant"), t));
}

// What one of the agent's own commands printed, as it stood in its terminal: quieter than a reply.
function note(chat, r, t, id) {
  const mono = settings().font_family;
  return div().w_full().pl(12).border_l_1().border_color(t.line).text_size(12).line_height("18px").when(Boolean(mono), (el) => el.font_family(mono))
    .child(chat.plain(id, r.e.t ?? "", t.dim));
}

// Above and below a row. A group's rows touch, so its line has no gaps; its last one closes it.
function pad(r) {
  switch (r.kind) {
    case "user": case "pending": return [16, 8];
    case "chain": case "tools": return [8, r.expanded ? 0 : 8];
    case "step": case "tool": return [0, r.last ? 8 : 0];
    default: return [8, 8];
  }
}

// What a row shows that can change while the row stays the same object: chatRow() is called again
// for one that says something else here.
let made = 0;
export function rowLook(chat, r, actions) {
  if (r.kind === "foot") return "foot" + (actions ? "+" : chat.waiting() && !chat.groupLive && !chat.rev ? "…" : "");
  r.made ??= ++made;
  const time = !r.live ? "" : r.seg ? elapsed(took(r.seg, Date.now()) ?? 0) : r.tool?.t0 != null ? elapsed(Date.now() - r.tool.t0) : "";
  return r.made + ":" + (r.h ?? "") + ":" + time;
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
      return div().w_full().h(48).px(inset(chat.width)).child(actions || (chat.waiting() && !chat.groupLive && !chat.rev ? thinkingLine(t, "yzc" + tag + "-foot") : div()));
    case "user": inner = userBubble(chat, r.e, r.e.t ?? "", t, false, id("u")); break;
    case "assistant": inner = reply(chat, r, t, id); break;
    case "chain": inner = reasoning(r, t, id("reasoning")); break;
    case "step": inner = reasoningStep(chat, r, t, id("step"), r.expanded ? pictures(chat, r.tool, id("tools"), t) : []); break;
    case "tools": inner = toolCalls(r, t, id("toolCalls")); break;
    case "tool": inner = toolCall(r, t, id("tool"), r.expanded ? pictures(chat, r.tool, id("tools"), t) : []); break;
    case "checkpoint": inner = checkpoint(chat, r, t, id("checkpoint")); break;
    case "error": inner = chat.errorCard(r.e, t, id("err")); break;
    case "note": inner = note(chat, r, t, id("note")); break;
    default: return div();
  }
  const [above, below] = pad(r);
  return div().w_full().px(inset(chat.width)).pt(above).pb(below)
    .when(Boolean(r.full && r.h), (el) => el.h(r.h).overflow_hidden()).child(inner);
}
