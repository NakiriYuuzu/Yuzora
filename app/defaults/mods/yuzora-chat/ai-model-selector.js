import { div, svg, image } from "gpui-kit";
import { h_flex, v_flex, Input, InputState, ScrollHandle } from "gpui-base";
import { settings } from "herdr";
import { motion } from "yuzora:core";
import { popover } from "./popover.js";
import { icon } from "./ui.js";
import { scrollArea } from "./scroll.js";
import { sleep } from "./chatd.js";
import { framed } from "./ai-question.js";
import { LEVEL_HINT, brandOf, carryEffort, effortCommand, filterModels, levelIndex, levelName, modelName, modelWindow, optionOf, sameLevel, trackIndex } from "./controls.js";

const SEARCH_OVER = 8;
// Steps along the effort track closer together than this are one switch.
const SETTLE_MS = 180;

function glyph(name, color) {
  return svg(icon(name)).size(14).flex_none().text_color(color);
}

// In the picker, with and without its search box. Later than the message box's own keys, so these
// win for the search box, which sits inside it.
export const pickerKeys = [
  ...["YzcPick", "YzcPick > Input"].flatMap((context) => [
    { keystroke: "up", action: "yzc_pick_up", context },
    { keystroke: "down", action: "yzc_pick_down", context },
    { keystroke: "escape", action: "yzc_pick_close", context },
  ]),
  { keystroke: "enter", action: "yzc_pick_enter", context: "YzcPick" },
  // With something typed, Left and Right move in the text.
  ...["YzcPick", "YzcPickBare > Input"].flatMap((context) => [
    { keystroke: "left", action: "yzc_pick_left", context },
    { keystroke: "right", action: "yzc_pick_right", context },
  ]),
];

const squash = (s) => String(s ?? "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

// A row's name with the version in it, as switch.rs has it (Model::called): Claude Code's short rows
// say it in what follows, "Opus" and then "Opus 5.6 · For complex work".
function called(m) {
  const digit = (s) => /\d/.test(s), [head] = (m.desc ?? "").split(" · "), label = modelName(m.label);
  return !digit(label) && digit(head) && head.length <= 40 ? head : label;
}

// The row of the model the agent names so: "claude-opus-5-6" is "Opus 5.6", not "Opus 5". Of rows
// for one model it is `last`, the one chosen, or else the one that says more than "Default".
function rowOf(models, name, last) {
  const said = squash(name), size = (m) => squash(called(m)).length;
  const exact = models.find((m) => m.label === name);
  if (exact || !said) return exact ?? null;
  const fits = models.filter((m) => size(m) && said.includes(squash(called(m))));
  const same = fits.filter((m) => size(m) === Math.max(...fits.map(size))).sort((a, b) => a.label.length - b.label.length);
  return same.find((m) => m.label === last) ?? same.find((m) => !m.label.startsWith("Default")) ?? same[0] ?? null;
}

// The model button and its list: the last one this harness showed, at once, while a new one is read.
// The button says what the CLI confirmed. `switch` is what was chosen and isn't confirmed yet: only
// the list shows it, as in progress, and what the CLI refuses goes back.
export class ModelPicker {
  constructor(chat, cx) {
    this.chat = chat;
    this.lists = new Map();
    this.handle = cx.focus_handle();
    this.scroll = ScrollHandle.new();
    this.query = InputState.new({ placeholder: "Search models" });
    this.query.on("change", (_e, cx) => {
      if (this.query.value()) this.follow(0);
      else this.mark = null;
      cx.notify();
    });
    this.query.on("submit", (_e, cx) => { this.pick(this.at); cx.notify(); });
    this.reset();
  }

  // Another terminal: nothing picked for the last one shows here.
  reset() {
    this.open = this.busy = this.loading = this.shut = false;
    this.switch = this.queued = this.told = this.error = this.drag = this.mark = this.hurry = null;
    this.turn = {};
  }

  // Another agent in the same terminal has a list of its own.
  get key() { return this.chat.state?.agent + " " + this.chat.want; }

  get list() { return this.lists.get(this.key) ?? null; }

  // What the status line or the transcript names.
  read() {
    const s = this.chat.state;
    return { model: s?.screen?.model || s?.model || null, effort: s?.screen?.effort || s?.effort || null };
  }

  rowNamed(model) {
    const { list } = this;
    return list && model ? rowOf(list.models, model, this.told?.model ?? list.current?.model) : null;
  }

  // The service counts the CLI's readings of model and effort (modelRev).
  get rev() { return this.chat.state?.modelRev; }

  // What the CLI confirmed last: its answer to a switch until a later reading comes, else what it
  // names now. What the list named fills in until the CLI moves on.
  confirmed() {
    const { told, list, rev } = this;
    if (told && !(rev >= told.from && rev <= told.rev)) this.told = null;
    const now = this.told ? { model: told.model, effort: told.effort } : this.read();
    if (!this.told && list && list.rev === rev) for (const k of ["model", "effort"]) now[k] ??= list.current?.[k] ?? null;
    return { row: this.rowNamed(now.model), ...now };
  }

  // The button's words. A model without levels can still have the last one's in the status line.
  shown() {
    const { row, model, effort } = this.confirmed();
    return { model: (row && model === row.label ? called(row) : model) ?? "", effort: (row?.efforts?.length !== 0 && effort) || "" };
  }

  // The same with what is chosen and not confirmed yet.
  chosen() {
    const { row, effort } = this.confirmed(), { model } = this.switch ?? {};
    return { row: model ? this.rowNamed(model) : row, effort: this.switch?.effort ?? effort ?? "" };
  }

  models() {
    const { models = [] } = this.list ?? {};
    return models.length > SEARCH_OVER ? filterModels(models, this.query.value()) : models;
  }

  levels() { return this.chosen().row?.efforts ?? this.list?.efforts ?? []; }

  // The highlighted row: the one the person moved to, wherever a list read anew has it, or the model chosen.
  get at() {
    const models = this.models(), at = models.findIndex((m) => m.label === this.mark);
    return Math.max(0, at >= 0 ? at : models.indexOf(this.chosen().row));
  }

  follow(i) {
    const models = this.models(), at = Math.max(0, Math.min(models.length - 1, i));
    this.mark = models[at]?.label ?? null;
    this.scroll.scroll_to_item(at);
  }

  blocked() {
    const { chat } = this, s = chat.state;
    if (!chat.canSend()) return "Connect to an agent first.";
    if (s.prompt || s.panel) return "Close the current menu before changing models.";
    return chat.waiting() ? "Wait for the current turn to finish before changing models." : null;
  }

  // What is in the way is said until it is gone.
  say(text) {
    this.chat.notice = text;
    this.shut = text !== null && text === this.blocked() ? text : false;
  }

  sync() {
    if (!this.shut || this.blocked() === this.shut) return;
    if (this.chat.notice === this.shut) this.chat.notice = null;
    if (this.error === this.shut) this.error = null;
    this.shut = false;
  }

  toggle(open, cx) {
    const { chat } = this;
    if (!open) return this.close();
    if (["model", "effort"].includes(chat.state?.prompt?.kind)) return chat.asks.cancel();
    this.say(this.blocked());
    if (this.shut) return;
    chat.closeMenu();
    chat.meterOpen = false;
    this.open = true;
    this.error = this.mark = null;
    this.query.set_value("");
    this.scroll.scroll_to_item(this.at);
    this.load();
    // The popover takes the keyboard as it opens, for an element outside the panel's key context.
    cx.timer.after(40, () => {
      if (this.open) ((this.list?.models?.length ?? 0) > SEARCH_OVER ? this.query : this.handle).focus();
    });
  }

  close() {
    this.open = false;
    this.drag = null;
  }

  async load() {
    const { chat, turn, key } = this, terminal = chat.want;
    if (this.loading) return;
    this.loading = true;
    // The first answer can be another session's list: it shows while this session's own is read.
    for (const last of [false, true]) {
      const r = await chat.chatd.call("choices", { terminal });
      if (turn !== this.turn) return;
      this.loading = !last && !r.error && r.fresh === false;
      if (r.error) this.error = r.error;
      else if (r.models?.length || r.efforts?.length) {
        const { at } = this;
        this.lists.set(key, { models: r.models ?? [], efforts: r.efforts ?? [], current: r.current, rev: this.rev });
        if (this.at !== at) this.scroll.scroll_to_item(this.at);
      }
      chat.acx?.notify();
      if (!this.loading) return;
    }
  }

  pick(i) {
    const m = this.models()[i];
    if (!m) return;
    this.mark = m.label;
    const { row, effort } = this.chosen();
    if (m.label === row?.label) return;
    const kept = effort && m.efforts ? carryEffort(effort, this.levels(), m.efforts) : null;
    this.choose(kept ? { model: m.label, effort: kept } : { model: m.label });
  }

  setLevel(i) {
    const level = this.levels()[i];
    if (level && !sameLevel(level, this.chosen().effort)) this.choose({ effort: level });
  }

  step(d) {
    const levels = this.levels(), at = levelIndex(levels, this.chosen().effort);
    if (levels.length) this.setLevel(Math.max(0, Math.min(levels.length - 1, at + d)));
  }

  choose(change) {
    this.error = this.busy ? null : this.blocked();
    if (this.error) { this.shut = this.error; return; }
    this.switch = { ...this.switch, ...change };
    this.queued = { ...this.queued, ...change };
    if (!this.busy) this.run = this.flush();
  }

  // Resolves once nothing is being switched, with {error} when the last switch was refused. What
  // still waits for another step along the track goes at once.
  settled() {
    this.hurry?.();
    return this.busy ? this.run : Promise.resolve();
  }

  // One switch at a time, the newest choice last: what was passed over on the way is never sent.
  async flush() {
    const { chat, turn, key } = this, terminal = chat.want;
    let refused;
    this.busy = true;
    while (this.queued) {
      if (!this.queued.model) await new Promise((go) => { this.hurry = go; sleep(chat.acx, SETTLE_MS).then(go); });
      if (turn !== this.turn) return;
      const change = this.queued;
      this.queued = this.hurry = null;
      const r = await chat.chatd.call("switch", { terminal, ...change });
      if (turn !== this.turn) return;
      refused = r.error ?? (r.confirm ? "Answer the agent's question first." : undefined);
      if (r.confirm) this.asked();
      else if (r.error) this.refuse(change, r.error);
      else this.settle(key, change, r);
      this.switch = this.queued;
    }
    this.busy = false;
    if (this.error && !this.open) this.say(this.error);
    chat.acx?.notify();
    return refused && { error: refused };
  }

  // Only the change that failed goes back. Its reason is told unless a newer choice stands in for it.
  refuse(change, why) {
    const next = this.queued;
    if (Object.keys(change).some((k) => !(k in (next ?? {})))) this.error = why;
    // A level chosen for the model that isn't there now.
    if (change.model && next && !next.model && levelIndex(this.confirmed().row?.efforts ?? this.list?.efforts ?? [], next.effort) < 0) this.queued = null;
  }

  // The CLI asks something of its own first: that shows as any other question.
  asked() {
    const { model, effort } = this.queued ?? {};
    this.queued = null;
    this.close();
    if (model || effort) this.say("Answer this first, then choose " + (model ?? levelName(effort)) + " again.");
  }

  // The CLI has `change`: its answer stands until the state has a later reading.
  settle(key, change, r) {
    const list = this.lists.get(key), last = this.confirmed();
    const row = rowOf(list?.models ?? [], r.model, change.model);
    const model = row?.label ?? r.model ?? change.model ?? last.model, effort = "effort" in r ? r.effort : change.effort ?? last.effort;
    if (list) {
      const models = r.efforts ? list.models.map((m) => m === row ? { ...m, efforts: r.efforts } : m) : list.models;
      this.lists.set(key, { ...list, models, current: { model, effort }, rev: r.rev });
    }
    this.told = { model, effort, from: this.rev, rev: r.rev };
    if (r.saved) this.error = this.chat.notice = this.chat.agentName() + " saved this as your default model.";
  }
}

function pickerActions(el, chat) {
  const k = chat.picker;
  const on = (name, act) => { el = el.on_action("yzc_pick_" + name, (_e, cx) => { act(); cx.notify(); }); };
  on("up", () => k.follow(k.at - 1));
  on("down", () => k.follow(k.at + 1));
  on("enter", () => k.pick(k.at));
  on("left", () => k.step(-1));
  on("right", () => k.step(1));
  on("close", () => { k.close(); chat.input.focus(); });
  return el;
}

// ---- drawing ----

function mark(label, agent, t) {
  const brand = brandOf(label, agent);
  if (brand === "gemini") return svg("icons/gemini.svg").flex_none().size(14).text_color(t.blue);
  if (brand) return image(brand === "claude" ? icon("claude") : "icons/" + brand + ".svg").flex_none().size(14);
  return div().flex().flex_none().size(14).rounded(7).items_center().justify_center().bg(t.solid).text_color(t.solid_foreground)
    .text_size(8.5).font_semibold().child((label.match(/[a-z0-9]/i)?.[0] ?? "?").toUpperCase());
}

function bars(count, level, t) {
  return h_flex().flex_none().h(12).gap(2).items_end().children(Array.from({ length: count }, (_, i) =>
    div().w(3).h(Math.round((i + 1) / count * 12)).rounded(1).bg(i <= level ? t.orange : t.dot)));
}

function effortTrack(chat, t, levels, width) {
  const k = chat.picker, n = levels.length, slot = (width - 4) / n;
  const value = k.drag ?? levelIndex(levels, k.chosen().effort);
  const at = (e) => e.bounds?.width ? trackIndex(e.local_position.x / e.bounds.width, n) : value;
  return div().id("yzc-effort-track").relative().w(width).h(32).rounded(16).bg(t.raised).cursor_pointer()
    .on_mouse_down("left", (e, cx) => { k.drag = at(e); cx.stop_propagation(); cx.notify(); })
    .on_window_mouse_move((e, cx) => {
      if (k.drag === null) return;
      const next = at(e);
      if (next !== k.drag) { k.drag = next; cx.notify(); }
    })
    .on_window_mouse_up("left", (_e, cx) => {
      if (k.drag === null) return;
      const to = k.drag;
      k.drag = null;
      k.setLevel(to);
      cx.notify();
    })
    .when(value >= 0, (el) => el.child(div().id("yzc-effort-thumb-" + settings().zoom).absolute().top(2).h(28).left(2 + value * slot).w(slot)
      .rounded(14).bg(t.thumb).border_1().border_color(t.border).shadow_xs().transition("left", motion("base")).transition("width", motion("base"))))
    .child(h_flex().absolute().top(2).left(2).w(width - 4).h(28).children(levels.map((level, i) =>
      h_flex().w(slot).h(28).flex_none().items_center().justify_center().text_size(slot < 44 ? 11 : 12)
        .text_color(i === value ? t.strong : t.dim).when(i === value, (el) => el.font_medium()).child(levelName(level, slot < Math.max(56, 7 * levelName(level).length))))));
}

const spinner = (t, size) => svg(icon("loader")).flex_none().size(size).text_color(t.strong).spin(600);

function modelRow(chat, m, i, t, { at, has, wants }) {
  const k = chat.picker, name = modelName(m.label), going = m.label === wants;
  // The provider pi writes behind a name, "gpt-6 [openai]", tells two of the same name apart.
  const desc = [m.desc, m.label.match(/ \[([^\]]+)\]$/)?.[1]].filter(Boolean).join(" · ");
  return h_flex().id("yzc-model-" + i).w_full().flex_none().px(10).py(8).gap(12).items_start().rounded(12).cursor_pointer()
    .when(i === at, (el) => el.bg(t.raised)).hover((s) => s.bg(t.raised))
    .on_click((_e, cx) => { k.pick(i); cx.notify(); })
    .child(div().flex_none().pt(3).child(mark(m.label, chat.state?.agent, t)))
    .child(v_flex().flex_1().min_w(0)
      .child(div().truncate().text_size(14).line_height("20px").text_color(t.strong).child(name))
      .when(Boolean(desc), (el) => el.child(div().truncate().text_size(12).line_height("16px").text_color(t.dim).child(desc))))
    .child(div().flex_none().pt(2).size(16).child(going ? spinner(t, 16)
      : svg(icon("check")).size(16).text_color(m.label !== has ? "#00000000" : wants ? t.faint : t.strong)));
}

function panel(chat, t, beside) {
  const k = chat.picker, name = chat.agentName(), all = k.list?.models ?? [], models = k.models(), levels = k.levels();
  const width = Math.max(180, Math.min(320, beside)), track = width - 22;
  const { effort } = k.chosen(), rows = { at: k.at, has: k.confirmed().row?.label, wants: k.switch?.model };
  const level = k.drag === null ? effort : levels[k.drag], choice = levels.length > 1;
  const room = Math.max(120, Math.min(330, (chat.paneHeight || 720) - 260));
  const need = models.reduce((n, m) => n + (m.desc || / \[/.test(m.label) ? 52 : 36), 0);
  const line = (text, color) => div().px(10).py(8).text_size(12.5).line_height("18px").text_color(color).child(text);
  const command = effortCommand(chat.state?.agent);
  let box = v_flex().id("yzc-picker").key_context(k.query.value() ? "YzcPick" : "YzcPick YzcPickBare").track_focus(k.handle).w(width).p(4).rounded(16)
    .bg(t.popover).border_1().border_color(t.border).shadow_lg();
  box = pickerActions(box, chat)
    .when(all.length > SEARCH_OVER, (el) => el.child(h_flex().w_full().h(36).px(10).gap(8).items_center()
      .child(glyph("search", t.faint)).child(Input.new(k.query).flex_1().h_full().text_size(13).text_color(t.foreground))
      .when(k.loading, (d) => d.child(svg(icon("loader")).size(12).text_color(t.dim).spin(600)))))
    .when(models.length > 0, (el) => el.child(scrollArea("yzc-picker-list", room, v_flex().track_scroll(k.scroll)
      .children(models.map((m, i) => modelRow(chat, m, i, t, rows))), { need, color: t.popover })))
    .when(all.length > 0 && !models.length, (el) => el.child(line("No model matches.", t.dim)))
    .when(!all.length && k.loading, (el) => el.child(h_flex().px(10).h(44).gap(10).items_center().text_size(12.5).text_color(t.dim)
      .child(svg(icon("loader")).size(14).text_color(t.dim).spin(600)).child("Reading the models from " + name + "…")))
    // The list couldn't be read: the CLI's own picker still works.
    .when(!all.length && !k.loading && command !== null, (el) => el.child(h_flex().id("yzc-picker-cli").px(10).h(40).gap(10).items_center().rounded(12)
      .cursor_pointer().text_size(13).text_color(t.foreground).hover((s) => s.bg(t.raised))
      .on_click((_e, cx) => { k.close(); chat.configure("/model"); cx.notify(); })
      .child(div().flex_1().child("Open " + name + "'s own list")).child(glyph("chevron-right", t.faint))))
    // The panel hangs from its lower edge: a model without levels, or an error, takes the same room,
    // so no row moves under the pointer.
    .when(!all.length && Boolean(k.error), (el) => el.child(line(k.error, t.danger)))
    .when(all.length > 0 || choice, (el) => el
      .child(div().mx(6).my(4).h(1).bg(t.border))
      .child(v_flex().id("yzc-picker-effort").h(110).px(6).pt(6).pb(8).gap(8)
        .child(h_flex().w_full().h(16).gap(8).items_center().text_size(12).font_medium().text_color(t.strong).child(div().flex_1().child("Effort"))
          .when(Boolean(k.switch?.effort), (d) => d.child(spinner(t, 12)))
          .when(choice, (d) => d.child(div().text_size(11).font_normal().text_color(t.dim).child("← → to adjust"))))
        .child(choice ? effortTrack(chat, t, levels, track) : h_flex().h(32).items_center().text_size(12).text_color(t.dim)
          .child(k.loading ? "" : "This model has no effort levels to choose from."))
        .child(div().id("yzc-picker-says").h(32).overflow_hidden().text_size(12).line_height("16px").text_color(k.error && all.length ? t.danger : t.dim)
          .child(k.error && all.length ? k.error : choice ? LEVEL_HINT[String(level ?? "").toLowerCase()] ?? "" : ""))));
  // The bottom padding is the gap above the button (Popover has no offset).
  return div().pb(8).child(box);
}

// room: from the button's left edge to the end of the message box. most: what the keys beside it leave.
export function modelButton(chat, t, tiny, room, most = 330) {
  const k = chat.picker, { model, effort } = k.shown(), name = modelName(model) || chat.agentName();
  const levels = k.confirmed().row?.efforts ?? k.list?.efforts ?? [], at = levelIndex(levels, effort), width = chat.paneWidth || 680;
  const end = k.busy ? spinner(t, 12) : svg(icon(k.open ? "chevron-up" : "chevron-down")).flex_none().size(12).text_color(t.faint);
  const trigger = h_flex().id("yzc-model").min_w(0).max_w(Math.min(330, most)).h(32).px(tiny ? 6 : 10).gap(8).rounded(16).items_center()
    .text_size(12).text_color(t.strong).cursor_pointer().hover((el) => el.bg(t.hover)).when(k.open, (el) => el.bg(t.hover))
    .when(!k.open, (el) => el.tooltip(name + (effort ? " · " + effort : "") + " · Change model or reasoning effort"))
    .child(mark(name, chat.state?.agent, t))
    .when(width >= 270, (el) => el.child(div().min_w(0).truncate().font_medium().child(name)))
    // Narrow: the name is kept longest, then how high the effort is, then the word for it.
    .when(!tiny && Boolean(effort), (el) => el
      .when(at >= 0, (d) => d.child(bars(levels.length, at, t)))
      .when(width >= 550 || at < 0, (d) => d.child(div().flex_none().text_color(t.dim).child(levelName(effort, width < 550)))))
    .when(!tiny || k.busy, (el) => el.child(end));
  return popover("yzc-model-pop", "bottom_left", k.open, (open, cx) => { k.toggle(open, cx); chat.redraw(cx); }, trigger, () => panel(chat, t, room));
}

// A row, once the list it is in takes a click.
const choose = (chat, i, p) => { if (chat.asks.gate.click(p.id)) chat.answer(i, p); };

function track(chat, p, t) {
  const bar = h_flex().mx(6).mb(6).p(2).rounded(16).gap(2).items_center().bg(t.shell);
  // In a pane too narrow for its scale the CLI shows the level alone: "‹ medium ›".
  if (p.options.length === 1) {
    const turn = (key, mark) => h_flex().id("yzc-level-" + key).size(28).flex_none().justify_center().items_center().rounded(14).text_color(t.muted)
      .hover((d) => d.bg(t.hover)).cursor_pointer().text_size(16).on_click(() => chat.keys([key])).child(mark);
    return bar.child(turn("left", "‹"))
      .child(div().flex_1().min_w(0).truncate().text_center().text_size(12).text_color(t.foreground).child(levelName(optionOf(p.options[0]).label)))
      .child(turn("right", "›"));
  }
  return bar
    .children(p.options.map((o, i) => {
      const { label } = optionOf(o), level = label.replace(/^[✓✔]\s*/, "").split(/\s/)[0];
      return h_flex().id("yzc-level-" + i).h(28).flex_1().min_w(0).justify_center().items_center().rounded(14)
        .when(i === p.sel, (d) => d.bg(t.surface).shadow_sm()).text_color(i === p.sel ? t.foreground : t.muted)
        .hover((d) => d.bg(t.hover)).cursor_pointer().tooltip(label)
        .on_click((_e, cx) => { choose(chat, i, p); cx.notify(); })
        .child(div().text_size(11).truncate().child(levelName(level, true)));
    }));
}

// The CLI's own picker, open in its terminal: its cursor, its pages.
export function liveSelector(chat, p, title, t) {
  const model = p.selector === "model";
  const { start, count } = model ? modelWindow(p, chat.paneHeight) : { start: 0, count: p.options.length };
  const slider = (p.track || p.q === "Thinking Level") && (chat.paneWidth || 500) >= 48 * p.options.length + 50;
  const step = (key, label, delta) => div().id("yzc-picker-" + key).px(7).py(3).rounded(8).cursor_pointer()
    .hover((d) => d.bg(t.hover)).on_click(() => model ? chat.moveModel(p, delta) : chat.keys([key])).child(label);
  const choice = (option, j) => {
    const { label, desc, role, checked } = optionOf(option), disclosure = j === p.disclosure || role === "more";
    const name = label.replace(/^[✓✔▸▾]\s*/, "");
    const symbol = disclosure ? glyph(label.startsWith("▾") ? "chevron-down" : "chevron-right", t.muted)
      : model ? mark(name, chat.state?.agent, t) : glyph("effort", t.muted);
    return h_flex().id("yzc-opt-" + j).w_full().gap(10).px(10).py(8).rounded(12).tooltip(label)
      .when(model, (d) => d.h(46).flex_none().py(4))
      .items_center().cursor_pointer().when(p.sel === j, (d) => d.bg(t.shell)).hover((d) => d.bg(t.hover))
      .on_click((_e, cx) => { choose(chat, j, p); cx.notify(); })
      .child(symbol)
      .child(v_flex().min_w(0).flex_1().gap(2)
        .child(div().truncate().text_size(13).font_medium().text_color(t.foreground).child(name))
        .when(Boolean(desc), (d) => d.child(div().truncate().text_size(12).text_color(t.dim).child(desc))))
      // The effort a click takes along: Left and Right change it (agy).
      .when(model && p.sel === j && Boolean(p.effort), (d) => d.child(h_flex().flex_none().gap(6).items_center().text_size(12).text_color(t.dim)
        .when(levelIndex(p.efforts ?? [], p.effort) >= 0, (x) => x.child(bars(p.efforts.length, levelIndex(p.efforts, p.effort), t))).child(levelName(p.effort))))
      .when(!disclosure && Boolean(checked), (d) => d.child(glyph("check", t.foreground)));
  };
  return framed(chat, p.id, v_flex().w_full().max_w(model ? 368 : 320).gap(1).p(4).rounded(16).bg(t.popover).border_1().border_color(t.border).shadow_md()
    .when(model, (d) => d.id("yzc-model-list").on_scroll_wheel((e, cx) => {
      cx.stop_propagation();
      chat.modelWheel(p, e);
    }))
    .child(h_flex().px(9).h(32).gap(5).items_center().text_color(t.muted).text_size(12)
      .child(div().min_w(0).flex_1().truncate().child(title))
      .when(Boolean(p.total), (d) => d.child(div().text_size(11).text_color(t.dim).child(p.position + " / " + p.total)))
      .when(p.scope, (d) => d.child(step("scope", "Scope ⇥", "scope").tooltip("Toggle all or scoped models (Tab)")))
      .when(p.sessionOnly, (d) => d.child(div().text_size(11).text_color(t.dim).child("This session")))
      .when(p.more || count < p.options.length, (d) => d.child(step("up", "↑", -1)).child(step("down", "↓", 1)))
      .child(div().id("yzc-picker-close").p(4).rounded(8).cursor_pointer().hover((d) => d.bg(t.hover))
        .on_click(() => chat.keys(["esc"])).child(glyph("x", t.muted))))
    .when(Boolean(p.note), (d) => d.child(div().px(9).pb(5).text_size(12).text_color(t.warning).child(p.note)))
    .when(slider, (d) => d.child(track(chat, p, t)))
    .when(!slider, (d) => d.children(p.options.slice(start, start + count).map((o, i) => choice(o, start + i)))));
}
