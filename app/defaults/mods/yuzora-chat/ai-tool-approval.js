import { div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { settings } from "herdr";
import { MONO, icon } from "./ui.js";
import { mix, scrollArea } from "./scroll.js";
import { asRows, cardRooms, numberOf, optionOf, unseen } from "./controls.js";
import { answerField, cardRoom, closeKey, dialogNotes, fades, framed, loader, lowPane, optionList, optionRows, pill, sized, TINY, told } from "./ai-question.js";

const DIFF_LINES = 200;
// The request gets three lines before anything else on the card.
const REQUEST = 83;

// The CLI's own name for what it asks to do, as a glyph. Only a glyph: the words on the card are the CLI's.
function approvalLook(p) {
  const what = p.header || p.q || "";
  if (/\b(?:bash|shell|command|run|exec|terminal)\b/i.test(what)) return "run";
  if (/\b(?:edits?|write|create|update|patch|delete|files?|read|changes?)\b/i.test(what)) return "file";
  if (/\b(?:fetch|web|url|network|browser|search)\b/i.test(what)) return "web";
  return "other";
}

function request(chat, p, look, t, mono) {
  const lines = p.detail.split("\n");
  const diff = look === "file" && lines.length <= DIFF_LINES && lines.some((l) => /^\s*\d*\s*[+-]/.test(l));
  const color = (l) => /^\s*\d*\s*\+/.test(l) ? t.emerald : /^\s*\d*\s*-/.test(l) ? t.danger : t.muted;
  const shell = look === "run" && lines.length === 1;
  return sized(chat, "detail", div()).px(12).py(10)
    .text_size(13).line_height("21px").text_color(t.strong).when(Boolean(mono), (d) => d.font_family(mono))
    .when(diff, (el) => el.child(v_flex().w_full().children(lines.map((l) => div().w_full().text_color(color(l)).child(l || " ")))))
    .when(shell, (el) => el.child(h_flex().w_full().gap(8).items_start().child(div().flex_none().text_color(t.dim).child("$"))
      .child(div().flex_1().min_w(0).child(p.detail))))
    .when(!diff && !shell, (el) => el.child(p.detail));
}

// Every choice the CLI offers, in its order and its words: "always" and "for this session" differ between them.
// What it asks to do has its place first: with no room for both, the card scrolls as a whole and opens on it.
export function toolApproval(chat, p, t) {
  const a = chat.asks, look = approvalLook(p), low = lowPane(chat), notes = dialogNotes(chat, p, t);
  const [glyph, color] = { run: ["terminal", t.emerald], file: ["file", t.violet], web: ["globe", t.sky], other: ["shield", t.dim] }[look];
  const listed = p.options.map((_o, i) => i);
  const inRows = asRows(p.options, chat.paneWidth) || Boolean(p.stuck) || a.write;
  const loose = a.write && !p.stuck && !p.options.length;
  const { need: rowNeed, rows } = inRows ? optionRows(chat, p, listed, t) : { need: told(a, "pills", 40) + 2, rows: [] };
  const pills = () => sized(chat, "pills", h_flex()).w_full().flex_none().flex_wrap().items_center().justify_end().gap(2)
    .children(listed.map((i) => pill("yzc-opt-" + i, optionOf(p.options[i]).label, t, { solid: a.at === i, ring: a.moved && a.at === i, number: numberOf(p.options, i),
      busy: a.busy?.pick === i, off: unseen(p, { pick: i }) && "Read the whole request in the terminal first" }, () => a.press(i), chat)));

  const room = cardRoom(chat), tiny = room < TINY, [outer, pad, gap] = tiny ? [2, 4, 4] : low ? [3, 6, 4] : [6, 12, 10];
  const box = room - 2 * outer - 2 * pad - 2;
  const inner = (notes ? told(a, "notes", 40) + gap : 0) + (loose ? told(a, "field", 40) + gap : 0);
  const fixed = 24 + inner + (low ? 0 : 24 + gap);
  const wants = [p.detail ? told(a, "detail") : 0, p.q ? told(a, "q") : 0, rowNeed], parts = wants.filter(Boolean).length;
  const least = [REQUEST, p.detail ? 19 : REQUEST, inRows ? Math.min(told(a, a.at, 40), 64) + 2 : 42], weights = [0.6, 0.35, 0.8];
  const rooms = tiny ? null : cardRooms(box, fixed + gap * parts, wants.map((want, i) => ({ want, weight: weights[i], floor: least[i] })));

  const shaded = mix(t.surface, t.shell);
  const asked = () => sized(chat, "q", div()).text_size(p.detail ? 12.5 : 13.5).line_height("19px").text_color(p.detail ? t.muted : t.strong).child(p.q);
  const say = () => request(chat, p, look, t, settings().font_family);
  a.whole = !rooms;
  const title = h_flex().w_full().flex_none().h(24).items_center().gap(8)
    .child(svg(icon(glyph)).flex_none().size(16).text_color(color))
    .child(div().min_w(0).truncate().text_size(14).font_medium().text_color(t.strong).child(p.header || "Approval required"))
    .child(div().flex_none().font_family(MONO).text_size(12).text_color(t.dim).child(chat.agentName()))
    .when(low, (el) => el.child(div().flex_1().min_w(0)).child(closeKey(chat, p, t)));
  const el = v_flex().w_full().p(pad).gap(gap).rounded(12).bg(t.surface).border_1().border_color(t.border).shadow_xs().when(!tiny, (el) => el.child(title));
  if (!rooms) {
    el.child(scrollArea("yzc-approval-body", tiny ? box : Math.max(40, box - 24 - gap - (low ? 0 : 24 + gap)), v_flex().gap(2).track_scroll(a.scroll)
      .child(sized(chat, "head", v_flex()).w_full().flex_none().gap(gap).pb(gap - 2).when(Boolean(notes), (el) => el.child(notes)).when(Boolean(p.detail), (el) => el.child(div().w_full().rounded(8).bg(t.shell).child(say())))
        .when(Boolean(p.q), (el) => el.child(asked())).when(tiny, (el) => el.child(title)))
      .children(inRows ? rows : [pills()]).when(loose, (el) => el.child(answerField(chat, p, t))), { need: wants.reduce((n, w) => n + w, 0) + inner + gap * parts + (tiny ? 24 + gap : 0), color: !tiny && fades(chat, t.surface) }));
  } else {
    el.when(Boolean(p.detail), (el) => el.child(div().w_full().flex_none().rounded(8).overflow_hidden().bg(t.shell)
      .child(scrollArea("yzc-prompt-detail", rooms[0], div().child(say()), { need: wants[0], color: shaded }))))
      .when(Boolean(p.q), (el) => el.child(scrollArea("yzc-prompt-q", rooms[1], div().child(asked()), { need: wants[1], color: t.surface })))
      .when(Boolean(notes), (el) => el.child(notes))
      .child(optionList(chat, "yzc-approval-list", rooms[2], inRows ? rows : [pills()], rowNeed, t.surface))
      .when(loose, (el) => el.child(answerField(chat, p, t)));
  }
  return framed(chat, p.id, v_flex().id("yzc-approval").key_context("YzcAsk" + (a.field.value().includes("\n") ? "" : " YzcAskLine")).w_full().p(outer).rounded(16).bg(t.shell)
    .child(el.when(!low, (el) => el.child(h_flex().w_full().h(24).items_center().text_size(11.5).text_color(t.dim)
      .child(div().flex_1().min_w(0).truncate().child(p.stuck ? "" : a.write ? "↵ send · esc back" : a.moved ? "↑↓ move · ↵ choose" : "Click an answer, or ↑↓ then ↵"))
      .when(Boolean(a.busy?.cancel), (el) => el.child(loader(t, 12)))
      .child(div().id("yzc-prompt-cancel").px(6).rounded(8).cursor_pointer().hover((s) => s.text_color(t.strong))
        .on_click((_e, cx) => { a.cancel(); chat.redraw(cx); }).child("Cancel esc"))))));
}
