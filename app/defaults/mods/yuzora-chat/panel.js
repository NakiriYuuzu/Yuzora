// A screen the CLI opened that is no dialog (/config, /usage, /resume): its rows, a field where it takes
// text, and the keys it names.
import { div } from "gpui-kit";
import { h_flex, v_flex, Input, InputState } from "gpui-base";
import { settings } from "herdr";
import { MONO } from "./ui.js";
import { scrollArea } from "./scroll.js";
import { cardRoom } from "./ai-question.js";

const ROW = 20;
const MAX_ROWS = 21;
const PAD = 16;
const CURSOR = /^(\s*)[❯›>→](?=\s)/;
// How wide a column of the list is, a wide character two of them.
const COLUMN = 6.95;
const WIDE = /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe4f\uff00-\uff60\uffe0-\uffe6]|[\u{1f300}-\u{1faff}]/u;
const NARROW = 520;
// After this long without a key the CLI's own row says what it holds.
const QUIET_MS = 800;
const BURST = 64;

// ---- the keys a hint names ----

const NAMES = { "↑": "up", "↓": "down", "←": "left", "→": "right", "⌫": "backspace", return: "enter", escape: "esc", pgup: "pageup", pgdn: "pagedown", pgdown: "pagedown" };
const NAMED = "(?:up|down|left|right|enter|return|escape|esc|tab|space|backspace|delete|pgup|pgdn|pgdown|pageup|pagedown|home|end|f\\d{1,2})(?![a-z])";
const MOD = "(?:(?:ctrl|alt|option|shift)[+-]|[⌃⌥⇧])+", ARROW = "[↑↓←→⌫]";
// A digit is a count ("3/7 enabled"), never a key here.
const KEY = "(?:" + MOD + "(?:" + NAMED + "|\\S)|" + NAMED + "|" + ARROW + "|[a-z!-.:-=?@\\[-\x60{-~/])(?=[\\s/]|$)";
// "⌃x [" is one key after the other.
const KEYS = "(?:" + MOD + "\\S\\s[!-.:-@\\[-\x60{-~](?=\\s+\\S)|" + KEY + "(?:\\s*/\\s*" + KEY + ")*)";
const STARTS = new RegExp("^(?:press\\s+)?(" + KEYS + ")(?:\\s+(?:to\\s+)?(?![/~])(.*(?:[^.]|\\.\\.\\.)))?$", "i");
const ENDS = new RegExp("^(.*\\S)\\s+(" + KEYS + ")$", "i");
// Inside a line of words, only what no word is.
const NEXT = new RegExp("\\s+(?=(?:" + MOD + "|" + ARROW + ")\\S*(?:\\s|$)|(?:enter|esc|tab|space|pg\\w+|f\\d{1,2})\\s+\\S)");
const SIGNS = { "ctrl+": "⌃", "alt+": "⌥", "shift+": "⇧" };
const PLAIN = { up: "↑", down: "↓", left: "←", right: "→", pageup: "PgUp", pagedown: "PgDn", tab: "Tab", space: "Space", enter: "Enter" };
// Leaves the CLI, or opens an editor in the terminal, which the chat can't leave.
const NEVER = /^(?:ctrl\+[cdz])$/;

function nameOf(key) {
  const s = key.replace(/⌃/g, "ctrl+").replace(/⌥/g, "alt+").replace(/⇧/g, "shift+").replace(/^((?:(?:ctrl|alt|option|shift)[+-])+)/i, (m) => m.toLowerCase().replace(/-/g, "+").replace("option", "alt"));
  const at = s.lastIndexOf("+", s.length - 2) + 1, name = s.slice(at);
  return s.slice(0, at) + (NAMES[name.toLowerCase()] ?? (name.length > 1 || at ? name.toLowerCase() : name));
}

const namesOf = (keys) => /^\S+\s\S$/.test(keys) ? [keys.split(/\s/).map(nameOf).join(" ")] : keys === "/" ? [keys] : keys.split(/\s*\/\s*/).map(nameOf);

// [keys, what they do] for each part of a hint, and whether something in it reads as neither.
function partsOf(hint) {
  const text = String(hint ?? "").trim().replace(/^keyboard:\s*/i, "").replace(/([←↑])(?=[→↓])/g, "$1/"), out = [];
  if (/[\u2500-\u257f]/.test(text)) return { out, rest: true };
  const parts = text.split(/(\s*[·|•]\s*|\s{2,}|(?<=[,.])\s+|\s+or\s+(?=esc\b))/i);
  let rest = false;
  for (let i = 0; i < parts.length; i += 2) {
    const lone = STARTS.exec(parts[i]);
    if (!parts[i]) continue;
    // "n · new": what it does comes after a dot of its own, and may end in the next row's key.
    if (lone && !lone[2] && /·/.test(parts[i + 1]) && parts[i + 2] && (parts[i + 2] === "delete" || !STARTS.test(parts[i + 2]) || ENDS.exec(parts[i + 2])?.[1] === "delete")) {
      const [, label, key] = /·/.test(parts[i + 3]) && ENDS.exec(parts[i + 2]) || [null, parts[i + 2]];
      out.push([lone[1], label]);
      if (key) parts[i + 2] = key;
      else i += 2;
      continue;
    }
    // "cycle ctrl+o"
    const [, does, by] = lone ? [] : /^(\w+) (\S+)$/.exec(parts[i]) ?? [];
    if (by && STARTS.test(by)) { out.push([by, does]); continue; }
    for (const said of parts[i].replace(/,$/, "").split(NEXT)) {
      const [, keys, label = ""] = STARTS.exec(said) ?? [];
      if (keys) out.push([keys, label]);
      else rest = true;
    }
  }
  return { out, rest };
}

// What a hint says of keys: the plain ones it names, and the others with what each does.
export function keysIn(hint) {
  const named = new Set(), others = [], { out, rest } = partsOf(hint);
  for (const [keys, label] of out) {
    const names = namesOf(keys), own = names.filter((k) => !PLAIN[k] && k !== "esc");
    for (const k of names) if (!own.includes(k)) named.add(k);
    // One without a word for it: the hint is cut there.
    if (!own.length || !label || own[0] !== names[0] || NEVER.test(own[0]) || /\beditor\b|\bvim\b/i.test(label)) continue;
    // "[/] Prev/Next Shelf", "option+up/option+down reorder": one key for each way. Else they do the same.
    const [, a, b, of = ""] = own.length === 2 ? /^(\w+)\/(\w+)(\s.*)?$/.exec(label) ?? [] : [];
    if (a) others.push({ key: own[0], label: a + of }, { key: own[1], label: b + of });
    else for (const key of own.every((k) => /\+(?:up|down|left|right)$/.test(k)) ? own : [own[0]]) others.push({ key, label });
  }
  return { named, others, rest };
}

const capOf = (key) => Object.entries(SIGNS).reduce((s, [name, sign]) => s.replaceAll(name, sign), key).replace(/(?<=[⌃⌥⇧])\w{2,}/, (k) => PLAIN[k] ?? k).replace("backspace", "⌫");

// ---- typing into it ----

// From one text to the next at its end: how many characters go, and what is typed after them.
export function edits(from, to) {
  const a = [...from], b = [...to];
  let same = 0;
  while (same < a.length && same < b.length && a[same] === b[same]) same++;
  return { back: a.length - same, add: b.slice(same).join("") };
}

// The text its search or input row holds. Null text: a row the service doesn't read. whole: a screen
// nobody reads may take each letter as a command, so the text goes at once, by the field's Enter.
function typingOf(panel) {
  if (!panel || panel.auth || panel.asks) return null;
  if (panel.raw) return { text: null, whole: true };
  // Null there: it has one, and the keys are somewhere else.
  if ("typing" in panel) return panel.typing;
  return /\btype to (?:search|filter)\b/i.test([...(panel.lines ?? []), panel.hint].join("\n")) ? { text: null } : null;
}

// The CLI's marked row, or -1: what the reader says, else the last mark there is.
export const rowOf = (p) => "sel" in p ? p.sel ?? -1 : p.raw ? -1 : (p.lines ?? []).findLastIndex((l) => CURSOR.test(l));

// Whether Enter in the empty message box is for this panel: only for a row that shows as marked, never for a request.
export const enters = (p) => !p.auth && !p.raw && !p.asks && rowOf(p) >= 0;

export const panelId = (p) => p.id ?? true;
export const gateOf = (p) => "panel:" + (p.id ?? "");

// The field of a panel that takes text: each change goes to the CLI, which searches as one types.
export class PanelField {
  constructor(chat) {
    this.chat = chat;
    this.field = InputState.new({ placeholder: "Type here" });
    this.field.on("change", (_e, cx) => { this.flush(); cx.notify(); });
    this.field.on("submit", (_e, cx) => { if (this.up()) this.press("enter"); cx.notify(); });
    this.field.on("focus", (_e, cx) => { this.focused = true; cx.notify(); });
    this.field.on("blur", (_e, cx) => { this.focused = false; cx.notify(); });
    this.reset();
  }

  // Another terminal, or the panel is gone. Its text goes when the next one opens: this runs in a render too.
  reset() {
    this.on = this.searching = this.whole = false;
    this.busy = this.turn = null;
    this.sent = "";
  }

  // Whether the card has been there long enough for a key.
  up() { return this.chat.asks.gate.open(gateOf(this.chat.state?.panel ?? {})); }

  // What the field stands for in this panel. Where "/" starts a search, letters are keys until then.
  typing(panel) {
    const typing = typingOf(panel);
    if (typing?.whole) return typing;
    if (this.searching && panel && !panel.auth && !panel.asks) return typing ?? { text: null };
    return typing && !typing.text && keysIn(panel.hint).others.some((k) => k.key === "/") ? null : typing;
  }

  put(text) {
    this.sent = text;
    if (this.field.value() !== text) this.field.set_value(text);
  }

  // After every change of state.panel, outside a render: it moves the keyboard and fills the field.
  sync() {
    const { chat } = this, typing = this.typing(chat.state?.panel), whole = Boolean(typing?.whole);
    if (!typing) {
      if (!this.on) return;
      const { focused } = this;
      this.reset();
      if (focused) chat.input.focus();
      return;
    }
    if (this.on && this.whole !== whole) this.reset();
    if (!this.on) {
      this.on = true;
      this.whole = whole;
      this.put(typing.text ?? "");
      // A message being written keeps the keyboard, and so does the message box over a screen nobody reads.
      if (!whole && chat.inputFocused && !chat.input.value()) this.field.focus();
    } else if (typing.text !== null && typing.text !== this.sent) chat.alarm("field", Date.now() + QUIET_MS, () => {
      const text = this.typing(chat.state?.panel)?.text;
      // It may show less than it holds, so only a row emptied there, or typed in there, comes here.
      if (this.busy || typeof text !== "string" || this.field.value() !== this.sent || (this.focused && text)) return;
      this.put(text);
      chat.acx?.notify();
    });
  }

  // Sends what is written and isn't there yet. Answers whether all of it went.
  flush() {
    if (this.busy) return this.busy;
    if (this.whole || !this.on || this.field.value() === this.sent) return null;
    const mine = this.turn = {}, id = panelId(this.chat.state?.panel ?? {});
    return this.busy = (async () => {
      let went = true;
      while (went && this.field.value() !== this.sent) {
        const next = this.field.value();
        went = await this.type(edits(this.sent, next), id);
        if (this.turn !== mine) return false;
        if (went) this.sent = next;
      }
      this.busy = null;
      return went;
    })();
  }

  // Any character is a key to the service. A tab in what is pasted would be the panel's own.
  async type({ back, add }, id) {
    const keys = [...Array(back).fill("backspace"), ...add.replace(/\s/g, " ")];
    for (let i = 0; i < keys.length; i += BURST) if (!await this.chat.keys(keys.slice(i, i + BURST), id)) return false;
    return true;
  }

  // Every key of the card, behind what was typed, and only for the panel it was meant for. "/" starts a
  // search where the hint names it; any other key leaves it.
  press(key) {
    const { chat } = this, id = panelId(chat.state?.panel ?? {}), wrote = this.whole && key === "enter" ? this.field.value() : "";
    if (wrote) {
      this.field.set_value("");
      return this.type({ back: 0, add: wrote }, id).then((went) => {
        if (went) return chat.keys(["enter"], id);
        if (!this.field.value()) this.field.set_value(wrote);
      });
    }
    const go = () => {
      this.searching = key === "/" && !this.whole;
      if (this.searching) {
        this.sync();
        this.field.focus();
      }
      return chat.keys(key.split(" "), id);
    }, first = this.flush();
    return first ? first.then((went) => went && go()) : go();
  }
}

// ---- drawing ----

const columns = (s) => [...s].reduce((n, ch) => n + (WIDE.test(ch) ? 2 : 1), 0);
const indent = (s) => s.length - s.trimStart().length;

// The rows to show of a list whose selected one is `sel`: that one with the lines that belong to it, and
// as many around it as fit.
export function windowOf(lines, sel, count) {
  const mark = CURSOR.exec(lines[sel])?.[0] ?? "", text = mark.length + indent(lines[sel].slice(mark.length));
  // Rows a blank one sets apart are one entry; else only what stands further in than its label.
  const apart = sel > 0 && !lines[sel - 1].trim();
  let end = sel + 1;
  while (end < lines.length && lines[end].trim() && (apart || indent(lines[end]) > text)) end++;
  const mine = Math.min(count, end - sel);
  const from = Math.max(0, Math.min(sel - Math.floor((count - mine) / 2), lines.length - count));
  return { from, to: Math.min(lines.length, from + count), end };
}

const REQUEST = "This may be a request. Read it and answer it in the terminal.";
const HIDDEN = "The marked row is out of view. Make the pane taller.";

export function panelCard(chat, p, t) {
  const mono = settings().font_family, width = (chat.paneWidth || 680) - 24, narrow = (chat.paneWidth || 680) < NARROW;
  const { gate } = chat.asks, id = gateOf(p);
  const key = (name, label, act, { tip, off } = {}) => {
    const el = div().id("yzc-pk-" + name).flex_none().px(8).h(24).flex().items_center().gap(5).rounded(6).bg(t.raised)
      .text_size(11.5).text_color(off ? t.dim : t.foreground)
      .when(!off, (d) => d.cursor_pointer().hover((s) => s.bg(t.hover)).on_click((_e, cx) => { act(); cx.notify(); })).children(label);
    return off || tip ? el.tooltip(off || tip) : el;
  };
  // Only the ways out don't ask how long the card has been there.
  const send = (name, label, more) => key(name, label, () => { if (gate.click(id)) chat.field.press(name); }, more);
  const terminal = () => key("terminal", ["Open the terminal"], () => chat.toTerminal());
  if (p.auth || p.remaining != null) {
    return h_flex().w_full().items_center().gap(8).px(12).py(8).bg(t.surface).rounded(12)
      .border_1().border_color(t.border).text_size(13).text_color(t.muted)
      .child(div().flex_1().min_w(0).child(p.auth ? "Continue signing in from Terminal." : p.remaining + "% context remaining"))
      .when(Boolean(p.auth), (el) => el.child(key("auth", ["Terminal"], () => chat.toTerminal())))
      .when(!p.auth || Boolean(p.closes), (el) => el.child(key("close", ["Close"], () => chat.keys(["esc"]))));
  }
  const lines = p.lines ?? [], typing = chat.field.typing(p), { named, others, rest } = keysIn(p.hint), sel = rowOf(p), arrows = ["up", "down", "left", "right"];
  // A hint that names keys but no arrows, over no list: an arrow closes some of these (Codex's /presets).
  const quiet = named.size + others.length > 0 && !rest && sel < 0 && !arrows.some((k) => named.has(k));
  const shown = p.asks || p.raw ? [...arrows, "enter"] : Object.keys(PLAIN).filter((k) => named.has(k) || !p.hint || (!quiet &&
    (k === "up" || k === "down" || k === "enter" || (!narrow && (sel >= 0 || !named.size)))));
  const off = p.asks ? REQUEST : p.sel === null ? HIDDEN : undefined;
  // "[1] Good [2] Fine": answers that are a key each.
  const picks = p.asks || p.raw ? [] : [...(lines.slice(-3).join(" ") + " " + (p.hint ?? "")).matchAll(/\[(\d)\] (\w+)/g)];
  const said = off ?? (p.cut ? "Part of this is out of view. Make the pane taller, or open the terminal."
    : p.raw ? "The chat can't read this screen. What you press or type here goes to it as it is." : null);
  const buttons = [
    ...shown.map((k) => ({ cap: PLAIN[k], el: () => send(k, [PLAIN[k]], { off: k === "enter" && off }) })),
    ...(p.asks || p.raw ? [{ cap: "Esc", el: () => key("escape", ["Esc"], () => chat.keys(["esc"])) }]
      : others.slice(0, 8).map(({ key: k, label }) => ({ cap: capOf(k) + " " + label, el: () => send(k,
        [div().font_family(MONO).text_color(t.dim).child(capOf(k)), div().max_w(150).truncate().child(label)], { tip: label.length > 20 && label }) }))),
    ...(said ? [{ cap: "Open the terminal", el: terminal }] : []),
    { cap: "Close", el: () => key("esc", ["Close"], () => chat.closePanel(), { tip: "Esc" }) },
  ];
  // The buttons stay where they are while the rows over them change: only others there are something new to click.
  gate.drawn(id, buttons.map((b) => b.cap).join());
  // The keys stay in reach: the rows get what the pane has left without them.
  const bars = Math.ceil(buttons.reduce((n, b) => n + Math.min(200, b.cap.length * 7 + 22), 0) / Math.max(120, width - 20));
  const fixed = 16 + 30 * bars + (picks.length > 1 ? 32 : 0) + (typing ? 44 : 0) + (said ? 16 * Math.ceil(said.length * 6 / Math.max(120, width - 32)) + 8 : 0);
  const room = Math.max(4 * ROW + PAD, Math.min(MAX_ROWS * ROW + PAD, cardRoom(chat) - fixed));
  // A list with a selected row (/config, a picker): its rows, the selected one marked and in view. Else
  // its text as the screen shows it: monospace, and selectable.
  let body;
  if (sel >= 0) {
    const fit = Math.floor((room - PAD) / ROW), all = lines.length <= fit, tall = !all && fit >= 8;
    // Its title and tabs, up to the first empty row, stay; the rest is a window around the selected row.
    const head = lines.findIndex((l) => !l.trim()), top = all ? [] : lines.slice(0, Math.max(1, Math.min(3, fit - 3, head))), rest = lines.slice(top.length), at = sel - top.length;
    const { from, to } = at < 0 ? { from: 0, to: fit - top.length } : windowOf(rest, at, fit - top.length - (tall ? 2 : 0));
    const seen = rest.slice(from, to), wide = Math.ceil(Math.max(...[...top, ...seen].map(columns)) * COLUMN) + 12;
    const row = (l, on) => h_flex().w_full().px(6).h(ROW).flex_none().rounded(5)
      .when(on, (el) => el.bg(t.selected).text_color(t.foreground).font_medium())
      .when(!on, (el) => el.text_color(t.muted))
      .child(div().flex_1().min_w(0).truncate().child(on ? l.replace(CURSOR, "$1▸") : l));
    const more = () => div().px(6).h(ROW - 2).text_color(t.dim).child("⋯");
    // Rows made for a wider terminal than the pane is: sideways, not cut.
    body = div().id("yzc-panel-list").w_full().p(8).text_size(11.5).overflow_x_scroll().when(Boolean(mono), (d) => d.font_family(mono))
      .child(v_flex().w_full().min_w(wide > width - PAD ? wide : 0)
        .children(top.map((l, i) => row(l, i === sel)))
        .when(tall && from > 0, (el) => el.child(more()))
        .children(seen.map((l, k) => row(l, from + k === at)))
        .when(tall && to < rest.length, (el) => el.child(more())));
  } else {
    body = scrollArea("yzc-panel", room, div().px(16).py(12).text_size(11.5).line_height(ROW + "px").text_color(t.foreground)
      .when(Boolean(mono), (d) => d.font_family(mono)).child(chat.plain("yzc-panel-text", lines.map((l) => l.replace(/^ +/, (s) => "\u00a0".repeat(s.length))).join("\n"), t.foreground)));
  }
  let card = v_flex().id("yzc-panel-card").on_mouse_down("left", () => gate.down(id)).key_context("YzcField").w_full().rounded(14).bg(t.surface).border_1().border_color(t.border).overflow_hidden();
  for (const k of ["up", "down", "tab"]) card = card.on_action("yzc_field_" + k, (_e, cx) => { if (chat.field.up()) chat.field.press(k); cx.notify(); });
  return card.child(body)
    .when(Boolean(said), (el) => el.child(div().w_full().px(16).pb(8).text_size(12).line_height("16px").text_color(off || p.cut ? t.warning : t.dim).child(said)))
    .when(Boolean(typing), (el) => el.child(h_flex().h(36).mx(8).mb(8).px(10).rounded(8).items_center().bg(t.raised)
      .border_1().border_color(chat.field.focused ? t.focus : t.border).text_size(13)
      .child(Input.new(chat.field.field).flex_1().h_full().text_size(13).text_color(t.foreground))))
    .when(picks.length > 1, (el) => el.child(h_flex().flex_wrap().px(10).pb(8).gap(6).children(picks.map(([, n, name]) => send(n, [name])))))
    .child(h_flex().flex_none().flex_wrap().px(10).py(8).gap(6).items_center().border_t_1().border_color(t.border)
      .children(buttons.slice(0, -1).map((b) => b.el()))
      .child(div().id("yzc-panel-hint").flex_1().min_w(0).h(24).truncate().px(4).pt(4).text_size(11).text_color(t.dim)
        .when(Boolean(p.hint), (el) => el.tooltip(p.hint)).child(narrow || others.length ? "" : p.hint ?? ""))
      .child(buttons.at(-1).el()));
}
