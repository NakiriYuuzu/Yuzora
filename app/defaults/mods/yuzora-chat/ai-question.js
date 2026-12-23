import { div, svg } from "gpui-kit";
import { h_flex, v_flex, ScrollHandle, Textarea, TextareaState } from "gpui-base";
import { settings } from "herdr";
import { MONO, icon } from "./ui.js";
import { mix, scrollArea } from "./scroll.js";
import { actOf, answersOf, askLine, asRows, cardRooms, clip, cutNote, hiddenOptions, mergeTicks, numberOf, openQuestions, optionOf, pageOf, plainMarks, sameQuestion, takesText, unseen, writesTo } from "./controls.js";
import { sleep } from "./chatd.js";

const FOOT = ["submit", "next", "done", "cancel"];
const sends = (o) => o.role && o.role !== "cancel" && FOOT.includes(o.role);
const listedOf = (p) => p.options.map((_o, i) => i).filter((i) => !FOOT.includes(p.options[i].role));
// Whether the card draws a Submit where the CLI has none.
const ownSubmit = (p) => Boolean(p.wire) || (Boolean(p.multi) && !p.options.some(sends));
// The dialogs whose unsent text waits for the person to turn back to them: the pages of one call.
const callOf = (p) => p.page && !p.page.fixed ? JSON.stringify([p.wire, p.page.total, p.page.tabs?.map((x) => x.label)]) : p.id;
// What stands in the CLI's own open line, or as a note on an option. Undefined: neither.
const theirs = (p) => p.typing ? p.typing.text ?? "" : p.options.find((o) => o.note)?.note;
// How long a card has to be up, uncovered and in its place, before it takes an answer.
const UP_MS = 500;
// An answer the CLI took normally replaces the dialog at once. One that didn't can be tried again.
const HOLD_MS = 4000;
// A tick the CLI took shows on its screen before this; one it didn't goes back.
const TICK_MS = 1200;
// A question of the conversation is over when it is away this long with nothing shown over it.
const AWAY_MS = 1000;
const CHANGED = "The question changed before your answer got there.";
const LEFT = "The question closed before you sent this.";
const PICK = "Click an answer, or move to one with ↑ ↓ and press Enter.";
const EARLY = "You wrote this before the question came. Press Enter again to answer with it.";
const NOTED = "The terminal has text in this answer too. Sending yours replaces it.";

// In the message box while a question shows ("Yzc…"), and in the question's own text field.
export const askKeys = [
  ...["YzcPrompt", "YzcAskLine"].flatMap((c) => [
    { keystroke: "up", action: "yzc_ask_up", context: c + " > Input" },
    { keystroke: "down", action: "yzc_ask_down", context: c + " > Input" },
  ]),
  { keystroke: "space", action: "yzc_ask_toggle", context: "YzcMulti > Input" },
  { keystroke: "left", action: "yzc_ask_prev", context: "YzcPaged > Input" },
  { keystroke: "right", action: "yzc_ask_next", context: "YzcPaged > Input" },
  // The kit's own Enter writes a line break over the selection before it says anything.
  ...["enter", "cmd-enter", "ctrl-enter"].map((keystroke) => ({ keystroke, action: "yzc_ask_send", context: "YzcAsk > Input" })),
  { keystroke: "escape", action: "yzc_ask_leave", context: "YzcAsk > Input" },
];

// When a card takes input. The next card takes the place of the last one at once, and must not take what
// was meant for that: a key needs the card up for a while since it first showed uncovered, wherever it stands. A click needs it to have
// been uncovered and unmoved for as long, and to begin on it.
class Gate {
  constructor(chat) {
    this.chat = chat;
    this.clear();
  }

  clear() { this.id = this.look = this.began = this.age = this.still = null; }

  // From each drawing of card `id`; `size`: its height. A window that isn't drawn starts no clock.
  drawn(id, size) {
    const { chat } = this, covered = Boolean(chat.picker?.open || chat.meterOpen);
    const look = [id, size, covered, chat.boxHeight, chat.notice, chat.noticeHeight, chat.paneWidth, chat.paneHeight].join();
    if (look === this.look) return;
    if (id !== this.id) this.age = null;
    if (!covered && !this.age) this.wait("age");
    this.wait("still", covered);
    Object.assign(this, { id, look });
  }

  wait(what, covered) {
    const { acx } = this.chat, mark = this[what] = covered ? null : {};
    if (mark && acx) sleep(acx, UP_MS).then(() => {
      if (this[what] !== mark) return;
      this[what] = true;
      this.chat.acx?.notify();
    });
  }

  open(id) { return id === this.id && this.age === true; }

  // The same, as panel.js calls it.
  up(id) { return this.open(id); }

  down(id) { this.began = id === this.id && this.still === true ? id : null; }

  click(id) { return this.began === id && id === this.id && this.still === true; }
}

// The person's side of the dialog on show: the highlighted option, ticks not confirmed yet, the
// typed answer and what is on its way to the CLI. Moving about costs no round trip: only an answer does.
export class Asks {
  constructor(chat) {
    this.chat = chat;
    this.ticks = new Map();
    this.last = new Map();
    this.sizes = new Map();
    // What is written in the field and not sent, {text, call, wire}, by terminal and dialog.
    this.texts = new Map();
    // The answers to a message with several questions, {at, answers, state}, by terminal and dialog:
    // they go as one. state: none while it is open, then "going" and "sent".
    this.sets = new Map();
    this.gen = 0;
    this.gate = new Gate(chat);
    this.scroll = ScrollHandle.new();
    this.words = ScrollHandle.new();
    this.field = TextareaState.new({ placeholder: "Type your answer" });
    this.field.set_auto_grow(1, 4);
    this.field.on("change", (_e, cx) => { this.keep(); this.fit(); cx.notify(); });
    this.field.on("focus", (_e, cx) => { this.focused = true; this.fit(); cx.notify(); });
    this.field.on("blur", (_e, cx) => { this.focused = false; cx.notify(); });
    this.reset();
  }

  // Another terminal. What is written waits for the way back.
  reset() {
    this.keep();
    this.clear();
    this.none = null;
  }

  // draft: what is in the message box was written for something else than the question on show.
  // at: null while the CLI's cursor is out of view. moved: the arrows were used on this card.
  // mine: the person was the last to choose a row here. stepped: an arrow went to the CLI's own cursor.
  clear() {
    this.id = this.was = this.busy = this.took = this.error = this.goal = this.draft = this.given = this.at = null;
    this.under = -1;
    this.write = this.moved = this.mine = this.stepped = this.anew = false;
    this.ticks.clear();
    this.last.clear();
    this.sizes.clear();
    this.line = Promise.resolve();
    this.card = {};
  }

  place(id) { return this.chat.want + "\n" + id; }

  // The dialog on show: the CLI's, or one question of a message that asks several.
  shown() {
    const p = this.chat.state?.prompt;
    if (!p?.questions?.length) return p ?? null;
    const set = this.sets.get(this.place(p.id));
    return pageOf(p, set?.at ?? 0, set?.answers ?? []);
  }

  get prompt() {
    const p = this.shown();
    return p && p.id === this.id ? p : null;
  }

  fill(text) {
    this.filled = text;
    this.field.set_value(text);
  }

  // The field grows as far as a low pane has room for it, under the title of its card.
  fit() {
    const { chat } = this, room = cardRoom(chat), free = room < TINY ? 0 : room - 46 - 40 - (this.sizes.has("notes") ? this.sizes.get("notes") + 4 : 0);
    const lines = lowPane(chat) ? Math.max(1, Math.min(4, 1 + Math.floor(free / 20))) : 4;
    if (lines !== this.lines) this.field.set_auto_grow(1, this.lines = lines);
  }

  // What the field holds, once the person has changed it.
  keep() {
    if (!this.id) return;
    const text = this.field.value();
    if (text === this.filled) return;
    this.filled = text;
    this.hold(text);
  }

  hold(text) { this.texts.set(this.where, { text, call: this.call, wire: this.was?.wire }); }

  // Something of the CLI's that isn't a question of the conversation. Those hold nothing up: what
  // shows over one only covers it.
  covered() {
    const { prompt, panel } = this.chat.state ?? {};
    return Boolean(panel || (prompt && prompt.via !== "message"));
  }

  // Takes out what was written here for questions other than p's, and not sent. `all`: also for a
  // question of the conversation that may come back.
  unsent(p, all) {
    const here = this.place(""), call = p && callOf(p), left = [], waits = !all && p?.via !== "message";
    for (const [at, d] of [...this.texts]) {
      if (!at.startsWith(here) || d.call === call || (d.wire && waits)) continue;
      this.texts.delete(at);
      if (d.text.trim() && !this.sets.get(this.place(d.wire))?.state) left.push(d.text.trim());
    }
    for (const [at, set] of [...this.sets]) {
      if (!at.startsWith(here) || waits || set.state === "going" || at === (p?.wire && this.place(p.wire))) continue;
      this.sets.delete(at);
      if (!set.state) left.push(...set.answers.map((a) => a?.text).filter(Boolean));
    }
    return left.join("\n");
  }

  // Into the message box of terminal t, or its draft while another one shows.
  giveBack(t, text, why) {
    const { chat } = this;
    if (t === chat.want && (chat.inputFor ?? t) === t) chat.bringBack(text, why);
    else chat.handBack(t, text);
  }

  // After every change of state.prompt or state.panel, outside a render: it moves the keyboard and fills the field.
  sync() {
    const p = this.shown(), chat = this.chat, { was } = this;
    if (p && this.id !== null && (p.id === this.id || sameQuestion(was, p))) return this.goOn(p);
    if (!p && !chat.state) return;
    // A message being written keeps the keyboard.
    const here = this.focused || (chat.inputFocused && !chat.input.value());
    const goal = this.goal, had = this.id !== null;
    // Other rows of the same request, which an arrow brought in.
    const along = this.stepped && Boolean(p) && ["kind", "q", "header", "detail"].every((k) => p[k] === was?.[k]);
    this.keep();
    const left = this.unsent(p);
    this.clear();
    if (left) this.giveBack(chat.want, left, LEFT);
    const none = this.none = p ? null : {};
    if (!p) {
      if (had && here) chat.input.focus();
      if (this.sets.size || this.texts.size) this.later(AWAY_MS, () => this.none === none && !chat.state?.prompt && !this.covered() && this.giveUp());
      return;
    }
    if (p.via !== "message" || p.wire) this.draft = Boolean(chat.input.value().trim());
    this.name(p);
    const kept = this.texts.get(this.where)?.text, noted = p.typing ? -1 : p.options.findIndex((o) => o.note);
    this.under = noted < 0 ? writesTo(p) : noted;
    this.write = takesText(p) && (Boolean(p.typing) || noted >= 0 || kept !== undefined || !p.options.length);
    this.fill(this.write ? kept ?? this.held(p) : "");
    this.at = this.within(p, p.via === "message" ? p.sel ?? 0 : p.sel);
    this.moved = along && this.at !== null;
    this.words.scroll_to_item(0);
    this.reveal(this.at > 0 ? this.at : -1);
    if (here) (this.write ? this.field : chat.input).focus();
    if (goal && p.page && p.page.at !== goal.at && Math.abs(goal.at - p.page.at) < goal.left) this.go(goal.at);
  }

  name(p) {
    this.id = p.id;
    this.was = p;
    this.where = this.place(p.id);
    this.call = callOf(p);
  }

  // The same dialog, read again.
  goOn(p) {
    const { was } = this;
    this.keep();
    const kept = p.id === this.id ? undefined : this.texts.get(this.where)?.text;
    if (kept !== undefined) this.texts.delete(this.where);
    this.name(p);
    if (kept !== undefined) this.hold(kept);
    mergeTicks(p.options, this.ticks);
    if (p.wire) return;
    const sel = p.sel ?? null;
    if (p.kind === "menu" ? sel !== this.at : sel !== (was.sel ?? null) && (this.stepped || !this.mine)) {
      this.follow(sel);
      if (this.stepped && sel !== null) {
        this.moved = true;
        this.stepped = false;
      }
    }
    this.takeOver(p, theirs(was), theirs(p));
  }

  // What was opened or written in the CLI's own line meanwhile, unless it is on its way there from here.
  takeOver(p, had, has) {
    if (has === had || this.busy?.text !== undefined || has === this.given) return;
    const mine = this.texts.has(this.where);
    if (mine) {
      if (has && has !== this.field.value().trim()) this.chat.notice = NOTED;
      return;
    }
    if (has === undefined) {
      if (this.focused) return;
      this.write = !p.options.length;
      this.under = writesTo(p);
      return;
    }
    this.under = p.typing ? writesTo(p) : p.options.findIndex((o) => o.note);
    this.fill(has);
    this.write = takesText(p);
  }

  // What was written for a question that is over, back into the message box.
  giveUp() {
    this.keep();
    const left = this.unsent(null, true);
    if (left) this.giveBack(this.chat.want, left, LEFT);
    return true;
  }

  // A question that looks like the one before it, after none showed: that one was answered, and
  // this is the next.
  again() {
    this.gate.clear();
    if (this.busy && this.took !== this.busy) { this.anew = true; return; }
    this.keep();
    this.clear();
    this.sync();
  }

  // The last stop of the arrows: one past the options where the card draws the Submit.
  end(p) { return p.options.length - (ownSubmit(p) ? 0 : 1); }

  within(p, i) { return i == null ? null : Math.max(0, Math.min(this.end(p), i)); }

  // The children of the list: what stands over the options, the CLI's rows above, the options, and
  // those of the last row, which share one.
  childOf(p, i) {
    const listed = p.kind === "approval" ? p.options.map((_o, k) => k) : listedOf(p);
    if (p.kind === "approval" && !asRows(p.options, this.chat.paneWidth) && !this.write && !p.stuck) return 1;
    const row = listed.indexOf(i), { above, below } = hiddenOptions(p) ?? {};
    return 1 + (above ? 1 : 0) + (row < 0 ? listed.length + (below ? 1 : 0) : row);
  }

  reveal(i) {
    const p = this.shown();
    if (p) this.scroll.scroll_to_item(i === null || i < 0 ? 0 : this.childOf(p, i));
  }

  // Whether row i is in the part of the card that is on screen. No Enter picks one that isn't.
  inView(p, i) {
    const zoom = Number(settings().zoom) || 1, [view, all] = [this.scroll.viewport_size(), this.scroll.content_size()].map((s) => s.height / zoom);
    const foot = i === p.options.length || (p.kind !== "approval" && FOOT.includes(p.options[i].role));
    if (all <= view + 1 || (foot && !this.whole)) return true;
    const from = this.scroll.offset().y / zoom;
    if (foot) return from + view >= all - 8;
    const high = (k) => told(this, k, 40) + 2, own = this.write ? this.under : -1;
    const before = p.kind === "approval" ? p.options.map((_o, k) => k) : listedOf(p);
    const top = (this.whole ? told(this, "head", 0) : 0) + 2 + (hiddenOptions(p)?.above ? high("more-1") : 0)
      + before.slice(0, before.indexOf(i)).reduce((n, k) => n + high(k) + (k === own && p.options[k].role !== "other" ? high("field") : 0), 0);
    return top >= from - 8 && top + Math.min(told(this, i, 40), view) <= from + view + 8;
  }

  follow(i) {
    this.at = this.within(this.shown(), i);
    this.reveal(this.at);
  }

  move(d) {
    const p = this.prompt;
    if (!p || !this.gate.open(p.id)) return;
    if (this.focused) this.chat.input.focus();
    // Past the rows the CLI shows: its own cursor brings the others in.
    const last = d < 0 ? 0 : p.options.length - 1, more = hiddenOptions(p)?.[d < 0 ? "above" : "below"];
    if (p.options.length && (this.at === null || (more && this.at === last))) return this.step(d);
    this.moved = this.mine = true;
    this.follow((this.at ?? 0) + d);
  }

  // The CLI's cursor goes to the first row it has out of view; the card follows what shows then.
  step(d) {
    const p = this.prompt;
    if (!p || p.stuck) return;
    this.stepped = true;
    this.chat.keys(Array(p.sel == null ? 1 : d < 0 ? p.sel + 1 : p.options.length - p.sel).fill(d < 0 ? "up" : "down"));
  }

  // Null: the CLI doesn't show whether it is ticked.
  checked(i) {
    const seen = this.prompt?.options[i]?.checked;
    return this.ticks.get(i) ?? (seen === null ? null : Boolean(seen));
  }

  // Why an act can't be done from here.
  refusal(p, act) {
    if (unseen(p, act)) return cutNote(p);
    return act.submit ? openQuestions(p) : null;
  }

  actOf(p, i) { return i === p.options.length && this.end(p) === i ? { submit: true } : actOf(p, i); }

  press(i) {
    const p = this.prompt;
    if (i === null || !p || p.stuck || !this.gate.open(p.id)) return;
    this.at = i;
    this.mine = true;
    const act = this.actOf(p, i);
    if (!act) return;
    const why = this.refusal(p, act);
    if (why) { this.chat.notice = why; return; }
    if (act.submit && p.wire) return this.onward(p);
    // agy's Enter in its own line submits.
    if (act.submit && this.sendWritten() && this.chat.state.agent === "agy") return;
    // What stands in the field under an option goes with it.
    if (act.pick !== undefined && this.write && this.under === i && this.field.value().trim()) return this.sendField();
    if (!act.write) return this.send(act);
    if (!this.write || this.under !== i) {
      const text = this.write && !this.texts.has(this.where) ? "" : this.field.value();
      this.under = i;
      if (!text) this.fill(this.held(p));
      else if (text.trim() !== this.held(p).trim()) this.hold(text);
    }
    this.write = true;
    this.follow(i);
    this.field.focus();
  }

  // Enter in the message box.
  enter(typed) {
    const p = this.prompt, text = typed.trim(), { chat } = this;
    if (!p) return;
    if (p.stuck) chat.notice = p.stuck;
    else if (!text) this.confirm(p);
    else if (!takesText(p)) chat.notice = "Choose an answer before sending a message.";
    else if (this.draft) {
      this.draft = null;
      chat.notice = EARLY;
    } else if (this.gate.open(p.id) && this.send({ text })) chat.input.set_value("");
  }

  // Enter with nothing typed takes the highlighted row, when the person can see it. It grants nothing
  // they didn't move to.
  confirm(p) {
    const { at } = this;
    if (p.kind === "approval" && !this.moved) this.chat.notice = (at !== null && this.refusal(p, this.actOf(p, at) ?? {})) || PICK;
    else if (at !== null && at <= this.end(p) && !this.inView(p, at)) this.reveal(at);
    else this.press(at);
  }

  // What the CLI holds for this question: in its open line, in the notes of an option, or as the
  // description of the own-answer row.
  held(p) {
    const o = p.options[this.under], open = p.typing && (this.under < 0 || this.under === p.sel) && p.typing.text;
    return this.given ?? (open || (o?.role === "other" ? o.desc : o?.note) || "");
  }

  // What the field stands for when it is sent, or null. Emptied, it takes back the text the CLI has.
  // `on`: the option it belongs to, where the CLI would write it to another one by itself.
  written(p) {
    const text = this.field.value().trim(), own = this.under;
    if (text) return text === this.given ? null : own === writesTo(p) ? { text } : { text, on: own };
    if (p.multi) return this.texts.has(this.where) && (this.held(p) || (this.given === null && p.options[own]?.checked)) ? { text: "" } : null;
    // Codex takes "None of the above" without a note.
    return this.chat.state.agent === "codex" && !p.wire && own >= 0 ? { pick: own } : null;
  }

  sendField() {
    const p = this.prompt, act = p && this.gate.open(p.id) && this.written(p);
    if (act) this.send(act);
  }

  // What is in the field goes ahead of a Submit, unless the CLI has it already. Says whether it goes.
  sendWritten() {
    const p = this.prompt, act = this.write && this.written(p);
    if (!act || act.text === undefined) return false;
    return (!act.text || act.text !== this.held(p).trim() || p.options[this.under]?.checked === false) && this.send(act);
  }

  // Esc in the field: given up.
  leave() {
    if (this.prompt?.options.length) {
      this.texts.delete(this.where);
      this.write = false;
      this.fill("");
    }
    this.chat.input.focus();
  }

  // One asked in the conversation holds nothing up, and has nothing to cancel: its card goes away,
  // and a message still answers it.
  cancel() {
    if (this.prompt?.via !== "message") return this.send({ cancel: true });
    this.giveUp();
    this.chat.putAway(this.chat.state.prompt);
  }

  // The arrows and tabs of a card with several pages.
  turn(at) {
    if (this.id !== null && this.gate.open(this.id)) this.go(at);
  }

  // The CLI turns one page at a time: sync() goes on from each page that shows.
  go(at) {
    const p = this.prompt;
    if (!p?.page || p.page.fixed || at === p.page.at || at < 0 || at >= p.page.total) return;
    if (p.wire) return this.open(at);
    this.send({ page: Math.sign(at - p.page.at) });
    this.goal = { at, left: Math.abs(at - p.page.at) };
  }

  // ---- several questions in one message ----

  setOf(p) { return this.sets.get(this.place(p.wire)); }

  composed() {
    const p = this.chat.state.prompt;
    return answersOf(p, this.sets.get(this.place(p.id))?.answers ?? []);
  }

  open(at) {
    const place = this.place(this.chat.state.prompt.id);
    this.sets.set(place, { answers: [], ...this.sets.get(place), at });
    this.sync();
  }

  // An act on one of them stays here.
  answerHere(p, { pick, toggle, text }) {
    const set = this.setOf(p), { at } = p.page, answers = [...set?.answers ?? []];
    if (set?.state) return false;
    const { picks = [], text: said = "" } = answers[at] ?? {};
    if (toggle !== undefined) answers[at] = { picks: picks.includes(toggle) ? picks.filter((i) => i !== toggle) : [...picks, toggle], text: said };
    else answers[at] = pick !== undefined ? { picks: [pick], text: "" } : { picks: p.multi ? picks : [], text };
    this.sets.set(this.place(p.wire), { at, answers });
    if (toggle !== undefined) return true;
    this.texts.delete(this.where);
    this.write = false;
    this.chat.input.focus();
    const next = this.nextOpen(at);
    if (next === undefined) this.follow(p.options.length);
    else if (next !== at) this.open(next);
    return true;
  }

  // The next question without an answer, the one at `at` last.
  nextOpen(at) {
    const { open } = this.composed();
    return open.find((i) => i > at) ?? open[0];
  }

  // The key under the options: to the next open question, or all the answers on their way, once.
  onward(p) {
    if (this.setOf(p)?.state) return;
    const act = this.write && this.written(p);
    if (act) this.answerHere(p, act);
    if (this.prompt?.id !== p.id) return;
    const next = this.nextOpen(p.page.at);
    if (next === undefined) this.post(p, { text: this.composed().text });
    else if (next === p.page.at) this.chat.notice = "Answer this question first.";
    else this.open(next);
  }

  // ---- on its way ----

  // Says whether it is on its way. Behind a written answer the next act waits its turn; behind any
  // other a second one would answer what comes after it. Cancel goes ahead of all of them.
  send(act) {
    const { chat } = this, p = this.prompt, { cancel } = act;
    if (!p || (p.stuck && !cancel) || !chat.canSend()) return false;
    const why = this.refusal(p, act);
    if (why) { chat.notice = why; return false; }
    return p.wire && !cancel ? this.answerHere(p, act) : this.post(p, act);
  }

  // The reply to an answer; where its end isn't known yet, what became of it.
  async outcome(call) {
    const r = await call;
    if (r.unknown === undefined) return r;
    const { sent, back, error, lost } = await this.chat.outcome(r.unknown);
    return { back, error: sent ? undefined : error ?? (lost ? "It isn't known whether your answer got there. Check the terminal." : "Your answer wasn't sent.") };
  }

  post(p, act) {
    const { chat } = this, { cancel, text } = act, set = p.wire && this.setOf(p);
    if (this.busy && !cancel && this.busy.text === undefined) return false;
    const tick = act.toggle !== undefined;
    this.error = chat.notice = null;
    if (!act.page) this.goal = null;
    // What the field was opened with is not lost when it is written over.
    const over = text !== undefined && this.write ? this.held(p).trim() : null;
    if (tick) this.ticks.set(act.toggle, !this.checked(act.toggle));
    else this.busy = act;
    if (set) set.state = "going";
    else if (text !== undefined) {
      this.given = text;
      // Answered from the message box: what is half written in the field stays.
      if (this.field.value().trim() === text) this.texts.delete(this.where);
    }
    const { epoch, want: terminal } = chat, { card } = this, gen = cancel ? ++this.gen : this.gen, nth = {};
    if (tick) this.last.set(act.toggle, nth);
    const other = () => chat.epoch !== epoch || this.card !== card, stale = () => other() || this.gen !== gen;
    // It didn't get there, and nothing here is left to show that: `left` is back in the message box.
    const lost = (why, left) => {
      // Something only covers the question: its answers wait with it.
      if (set && this.covered()) return;
      if (set) this.sets.delete(terminal + "\n" + p.wire);
      if (left) this.giveBack(terminal, left, why);
      else if (chat.epoch === epoch && this.gen === gen) chat.notice = why;
    };
    const go = async () => {
      if (stale()) {
        if (set) set.state = null;
        return text && lost(CHANGED, text);
      }
      const r = await this.outcome(chat.chatd.call("answer", { terminal, prompt: { id: p.wire ?? this.id }, act }));
      // An error with no text beside it: it may be in the CLI all the same, and isn't offered again.
      if (set && (!r.error || r.back)) set.state = r.error ? null : "sent";
      if (!r.error && r.back && r.back.trim() !== over) chat.handBack(terminal, r.back);
      if (!r.error && cancel) chat.takeBack();
      if (stale()) return r.error && lost(r.error, r.back);
      if (r.error) {
        // What waits behind it was meant for a dialog with this in it.
        this.gen++;
        this.busy = this.goal = null;
        this.ticks.clear();
        this.error = r.error;
        if (text !== undefined && r.back) {
          this.given = null;
          if (this.write && !set && this.field.value().trim() === text) this.hold(text);
        }
      } else if (tick) {
        this.later(TICK_MS, () => !other() && this.last.get(act.toggle) === nth && this.ticks.delete(act.toggle));
      } else {
        this.took = act;
        if (act.pick !== undefined) this.texts.delete(this.where);
        // The dialog stays for more: free as soon as the CLI has the text.
        const done = () => this.busy === act && !(this.busy = null);
        if (text !== undefined && p.multi && !set) done();
        else this.later(HOLD_MS, done);
        if (this.anew) this.again();
      }
      chat.acx?.notify();
    };
    // In order: two quick ticks are two answers to the same dialog.
    if (cancel) go();
    else this.line = this.line.then(go);
    return true;
  }

  later(ms, act) {
    const { acx } = this.chat;
    if (acx) sleep(acx, ms).then(() => { if (act()) this.chat.acx?.notify(); });
  }
}

export function askActions(el, chat) {
  const on = (name, act) => { el = el.on_action("yzc_ask_" + name, (_e, cx) => { act(chat.asks); cx.notify(); }); };
  on("up", (a) => a.move(-1));
  on("down", (a) => a.move(1));
  on("toggle", (a) => a.press(a.at));
  on("prev", (a) => a.turn((a.prompt?.page?.at ?? 0) - 1));
  on("next", (a) => a.turn((a.prompt?.page?.at ?? 0) + 1));
  on("send", (a) => a.sendField());
  on("leave", (a) => a.leave());
  return el;
}

// ---- drawing ----

const press = (chat, act) => (_e, cx) => { act(); chat.redraw(cx); };
// The same, for what answers: only a click that began on this card, once it is up (Gate).
const tap = (chat, act) => press(chat, () => { if (chat.asks.gate.click(chat.asks.id)) act(); });
// Until then its keys are a little lighter.
const fresh = (chat) => !chat.asks.gate.open(chat.asks.id);

// `ring`: the keyboard is on it. `off`: why it can't be pressed.
export function pill(id, label, t, { solid, ring, off, number, busy }, act, chat) {
  const color = off ? t.dim : solid ? t.solid_foreground : t.strong;
  return div().flex_none().max_w("100%").p(2).rounded(20).border_2().border_color(ring && !off ? t.strong : "#00000000")
    .child(h_flex().id(id).min_h(32).px(14).py(5).gap(6).rounded(16).items_center().text_size(13).font_medium()
      .bg(solid && !off ? t.solid : t.hover).text_color(color)
      .when(!off, (el) => el.cursor_pointer().hover((s) => solid ? s.opacity(0.88) : s.bg(t.raised)).on_click(tap(chat, act)))
      .when(fresh(chat), (el) => el.opacity(0.7))
      .when(Boolean(off), (el) => el.tooltip(off))
      .when(number != null, (el) => el.child(div().flex_none().font_family(MONO).text_size(11.5).text_color(solid && !off ? t.solid_foreground : t.dim).child(String(number))))
      .child(div().min_w(0).child(label))
      .when(Boolean(busy), (el) => el.child(svg(icon("loader")).flex_none().size(13).spin(600))));
}

// Card `id` as the gate sees it: when it came up or moved, and whether a click began on it. Around
// the whole card, in its drawing.
export function framed(chat, id, el) {
  const { gate } = chat.asks;
  if (id === chat.asks.id && !chat.input.value().trim()) chat.asks.draft = null;
  gate.drawn(id, told(chat.asks, "card"));
  return sized(chat, "card", div()).w_full().on_mouse_down("left", () => gate.down(id)).child(el);
}

// Tells the height el's content has, so that the areas of a card share what there is (cardRooms()).
// The host keeps the last size by id, and tells only another one: the next dialog's parts have their own.
// `then`: also done with each of them.
export function sized(chat, key, el, then) {
  const { sizes, id } = chat.asks, zoom = Number(settings().zoom) || 1;
  return el.id("yzc-size-" + key + "-" + id).on_size_change((s, cx) => {
    const h = Math.ceil(s.height / zoom);
    if (sizes.get(key) === h) return;
    sizes.set(key, h);
    then?.();
    cx.notify();
  });
}

export const told = (asks, part, guess = Infinity) => asks.sizes.get(part) ?? guess;

// A pane with no room to spare: no line of the thread over the card, no tabs, no hints.
export const lowPane = (chat) => (chat.paneHeight || 720) < 480;

// What a card over the message box can have: the pane without its header, the box, what is said over it
// and a line of the thread. The box stays in the pane; a card with less than it needs scrolls.
export function cardRoom(chat) {
  const width = Math.max(80, (chat.paneWidth || 680) - 90);
  const said = chat.notice ? (chat.noticeHeight || 12 + 17 * Math.ceil(String(chat.notice).length * 6.5 / width)) + 8 : 0;
  return Math.max(38, (chat.paneHeight || 720) - 33 - (chat.boxHeight || 150) - 28 - (lowPane(chat) ? 0 : 32) - said);
}

// Too low for a card's own title over a part that scrolls: the title scrolls too, after what it is about.
export const TINY = 110;

export const loader = (t, size = 14) => svg(icon("loader")).flex_none().size(size).text_color(t.strong).spin(600);

// Its own box under the options, or in place of the CLI's "Type something" row.
export function answerField(chat, p, t) {
  const a = chat.asks, ready = Boolean(a.written(p));
  return sized(chat, "field", div(), () => { a.fit(); a.reveal(a.at); }).w_full().flex_none().child(h_flex().id("yzc-ask-field").w_full().min_h(40).pl(14).pr(5).py(5).gap(8).items_end().rounded(12)
    .bg(t.surface).border_1().border_color(a.focused ? t.dim : t.border)
    .child(Textarea.new(a.field).flex_1().min_w(0).py(4).border_0().bg("#00000000").text_size(14).text_color(t.foreground))
    .child(h_flex().id("yzc-ask-send").flex_none().size(28).rounded(14).items_center().justify_center()
      .bg(ready ? t.solid : t.hover).text_color(ready ? t.solid_foreground : t.dim)
      .when(ready, (el) => el.cursor_pointer().on_click(tap(chat, () => a.sendField())))
      .child(a.busy?.text !== undefined ? svg(icon("loader")).size(14).spin(600) : svg(icon("send")).size(14))));
}

const toTerminal = (chat, t, id) => div().id(id).flex_none().px(10).py(4).rounded(12).cursor_pointer().font_medium().hover((s) => s.bg(t.hover))
  .on_click(press(chat, () => chat.toTerminal())).child("Open the terminal");

// What the person has to know before they answer: null when there is nothing.
export function dialogNotes(chat, p, t) {
  const { error } = chat.asks, held = p.stuck || cutNote(p);
  if (!held && !error) return null;
  const note = (text, color) => h_flex().w_full().px(12).py(8).gap(8).items_center().rounded(12).bg(color + "14").text_size(12.5).text_color(color)
    .child(svg(icon("alert")).flex_none().size(14)).child(div().flex_1().min_w(0).child(text));
  return sized(chat, "notes", v_flex()).w_full().gap(4)
    .when(Boolean(held), (el) => el.child(note(typeof held === "string" ? held : "Only the terminal shows this.", t.warning).flex_wrap().child(toTerminal(chat, t, "yzc-ask-terminal"))))
    .when(Boolean(error), (el) => el.child(note(error, t.danger)));
}

// The options the CLI has out of view above (-1) or below (1) the ones it shows. Its cursor brings them in.
function moreRow(chat, p, d, t) {
  const n = hiddenOptions(p)?.[d < 0 ? "above" : "below"], text = (n === true ? "More" : n + " more") + (d < 0 ? " above" : " below");
  if (!n) return null;
  return sized(chat, "more" + d, div()).w_full().flex_none().child(h_flex().id("yzc-ask-more-" + (d < 0 ? "up" : "down")).w_full().min_h(30).pl(10).pr(4).gap(8).items_center().rounded(12)
    .text_size(12.5).text_color(t.muted)
    .when(!p.stuck, (el) => el.cursor_pointer().hover((s) => s.bg(t.hover)).on_click(tap(chat, () => chat.asks.step(d))))
    .child(svg(icon(d < 0 ? "chevron-up" : "chevron-down")).flex_none().size(13)).child(div().flex_1().min_w(0).child(text)).child(toTerminal(chat, t, "yzc-ask-more-terminal" + d)));
}

function pages(chat, p, t) {
  const { at, total, fixed } = p.page, a = chat.asks;
  const place = div().font_family(MONO).text_size(11.5).text_color(t.dim).child((at + 1) + "/" + total);
  if (fixed) return place.flex_none().px(6);
  const arrow = (name, to) => div().id("yzc-ask-" + name).size(24).flex().items_center().justify_center().rounded(12)
    .text_color(to >= 0 && to < total ? t.muted : t.dot)
    .when(to >= 0 && to < total, (el) => el.cursor_pointer().hover((s) => s.bg(t.hover)).on_click(tap(chat, () => a.turn(to))))
    .child(svg(icon("chevron-" + name)).size(14));
  return h_flex().flex_none().items_center().gap(2).child(arrow("left", at - 1))
    .child(place).child(arrow("right", at + 1));
}

function tabs(chat, p, t) {
  return sized(chat, "tabs", h_flex()).w_full().px(8).gap(4).flex_wrap().children(p.page.tabs.map((tab, i) => {
    const on = i === p.page.at;
    return h_flex().id("yzc-ask-tab-" + i).h(24).max_w(180).px(9).gap(5).items_center().rounded(12).text_size(12)
      .bg(on ? t.surface : "#00000000").border_1().border_color(on ? t.border : "#00000000").text_color(on ? t.strong : t.dim)
      .when(!on, (el) => el.cursor_pointer().hover((s) => s.bg(t.hover)).on_click(tap(chat, () => chat.asks.turn(i))))
      .when(Boolean(tab.done), (el) => el.child(svg(icon("check")).flex_none().size(11).text_color(t.emerald)))
      .child(div().min_w(0).truncate().child(tab.label));
  }));
}

export function option(chat, p, i, t) {
  const a = chat.asks, o = optionOf(p.options[i]), says = (s) => p.kind === "question" ? plainMarks(s) : s;
  const on = a.at === i && !p.stuck, tick = p.multi && !o.role, checked = tick ? a.checked(i) : Boolean(o.checked);
  const going = a.busy?.pick === i, off = Boolean(p.stuck) || unseen(p, actOf(p, i)), number = numberOf(p.options, i);
  const box = h_flex().flex_none().size(16).mt(2).rounded(5).items_center().justify_center().border_1()
    .border_color(checked ? t.solid : t.dim).when(Boolean(checked), (el) => el.bg(t.solid).child(svg(icon("check")).size(11).text_color(t.solid_foreground)))
    .when(checked === null, (el) => el.id("yzc-tick-" + i).tooltip("The terminal doesn't show whether this is ticked").child(div().w(8).h(2).rounded(1).bg(t.dim)));
  return sized(chat, i, div()).w_full().flex_none().child(h_flex().id("yzc-opt-" + i).w_full().min_h(36).px(10).py(8).gap(8).items_start().rounded(12)
    .bg(on ? p.kind === "approval" ? t.raised : t.surface : "#00000000").border_1().border_color(on ? t.dim : "#00000000")
    .when(!off, (el) => el.cursor_pointer().hover((s) => s.bg(p.kind === "approval" ? t.hover : t.surface)).on_click(tap(chat, () => a.press(i))))
    .when(!off && fresh(chat), (el) => el.opacity(0.7))
    .when((chat.paneWidth || 680) >= 180, (el) => el.child(div().flex_none().pt(1).w(18).font_family(MONO).text_size(11.5).text_color(t.dim).child(String(number ?? ""))))
    .when(Boolean(tick), (el) => el.child(box))
    .child(v_flex().flex_1().min_w(0).gap(2)
      .child(div().text_size(13.5).line_height("20px").font_medium().text_color(off && !p.stuck ? t.dim : t.strong).child(says(o.label)))
      .when(Boolean(o.desc), (el) => el.child(div().text_size(12.5).line_height("18px").text_color(t.muted).child(says(o.desc))))
      .when(Boolean(o.note) && !(a.write && a.under === i), (el) => el.child(div().text_size(12.5).line_height("18px").text_color(t.muted).child("Your note: " + o.note))))
    .when(going, (el) => el.child(div().pt(3).child(loader(t))))
    .when(!going && !tick && checked, (el) => el.child(div().pt(2).child(svg(icon("check")).size(16).text_color(t.strong))))
    .when(!going && !checked && o.role === "other", (el) => el.child(div().pt(3).child(svg(icon("pencil")).size(13).text_color(t.dim)))));
}

// The options as rows, with the CLI's own hidden ones named at the ends and the text field where it
// writes to: over the own-answer row, under any other. `need`: how tall they are.
export function optionRows(chat, p, listed, t) {
  const a = chat.asks, own = a.write && !p.stuck ? a.under : -1;
  const over = own >= 0 && p.options[own].role === "other", field = own >= 0 ? told(a, "field", 40) + 2 : 0;
  const ends = [-1, 1].map((d) => moreRow(chat, p, d, t));
  return { need: field + listed.reduce((n, i) => n + (over && i === own ? 0 : told(a, i, Infinity) + 2), 0) + ends.reduce((n, el, i) => n + (el ? told(a, "more" + (i ? 1 : -1), 30) + 2 : 0), 0),
    rows: [...(ends[0] ? [ends[0]] : []), ...listed.map((i) => i !== own ? option(chat, p, i, t) : over ? answerField(chat, p, t)
      : v_flex().w_full().flex_none().gap(2).child(option(chat, p, i, t)).child(answerField(chat, p, t))), ...(ends[1] ? [ends[1]] : [])] };
}

// The question from its start, in a scroll area of its own. One that doesn't fit has the sentence that
// asks pinned over the options. With no room for areas the card scrolls as a whole.
export function questionCard(chat, raw, t) {
  const a = chat.asks, p = a.shown() ?? raw, name = chat.agentName();
  const under = mix(t.background, t.shell), low = lowPane(chat), listed = listedOf(p), own = ownSubmit(p), foot = p.options.map((_o, i) => i).filter((i) => !listed.includes(i));
  const key = (id, i, label, sent) => pill(id, label, t, { solid: a.at === i, ring: a.moved && a.at === i, off: sent && (openQuestions(p) || (p.wire && a.setOf(p)?.state && "Your answers are on their way")), busy: a.busy?.submit && sent }, () => a.press(i), chat);
  const send = p.wire && a.composed().open.some((i) => i !== p.page.at) ? "Next" : p.wire ? "Send answers" : "Submit";
  const footed = p.stuck ? [] : [...foot.map((i) => key("yzc-opt-" + i, i, optionOf(p.options[i]).label, p.options[i].role !== "cancel")),
    ...(own ? [key("yzc-ask-submit", p.options.length, send, true)] : [])];
  const sender = own ? send : optionOf(p.options[foot.find((i) => sends(p.options[i]))] ?? {}).label;
  const loose = a.write && !p.stuck && a.under < 0, notes = dialogNotes(chat, p, t);
  const tabbed = (p.page?.tabs?.length ?? 0) > 1 && !low && (chat.paneWidth || 680) >= 460;
  const footer = footed.length > 0 || (!low && !p.stuck);

  const { need: listNeed, rows } = optionRows(chat, p, listed, t);
  const inner = (notes ? told(a, "notes", 40) + 4 : 0) + (loose ? told(a, "field", 40) + 4 : 0) + (footer ? told(a, "foot", footed.length ? 40 : 22) + 4 : 0);
  const fixed = 12 + 30 + (tabbed ? told(a, "tabs", 24) + 4 : 0) + inner, room = cardRoom(chat);
  const wants = [p.q ? told(a, "q") : 0, p.detail ? told(a, "detail") : 0, listNeed];
  const least = [30, 26, a.write && !loose ? told(a, "field", 40) + 2 : Math.min(told(a, a.at, 40), 64) + 2], weights = [0.45, 0.3, 0.55];
  const share = (taken) => cardRooms(room, fixed + taken + 4 * wants.filter(Boolean).length, wants.map((want, i) => ({ want, weight: weights[i], floor: least[i] })));
  let rooms = share(0);
  const asks = plainMarks(askLine(p.q)), pin = a.sizes.has("q") && asks !== plainMarks(p.q).trim() && (!rooms || rooms[0] < wants[0]);
  const askLines = low ? 2 : 4, askRoom = pin ? Math.min(told(a, "ask", 30), 22 * askLines + 8) + 4 : 0;
  if (pin) rooms = share(askRoom);
  const body = room - 12 - 30 - 4;

  // How many options are out of view while the list is at its start.
  let left = rooms ? rooms[2] - 20 : Infinity;
  const beyond = rooms && !a.moved && !a.write && listNeed < Infinity && listNeed > rooms[2] ? listed.filter((i) => (left -= told(a, i) + 2) < 0).length : 0;
  const hint = beyond ? beyond + " more, scroll · ↑↓ move · " + (p.multi ? "space select" : "↵ choose") : p.stuck ? "" : p.via === "message" && !p.wire ? "Your answer goes to " + name + " as a message"
    : a.write ? (chat.state.agent === "pi" && a.field.value().includes("\n") ? "pi may join the lines · " : "") + "↵ send" + (p.options.length ? " · esc back" : "")
    : p.multi ? "↑↓ move · space select" + (sender ? " · " + sender + " sends" : "") : listed.length ? "↑↓ move" + (a.at === null ? "" : " · ↵ choose") : "";
  const question = () => sized(chat, "q", div()).flex_none().px(10).py(4).text_size(14).line_height("22px").child(chat.md("yzc-ask-q-" + p.id, p.q, t.strong));
  const about = () => sized(chat, "detail", div()).px(10).py(6).text_size(13).line_height("20px").child(chat.plain("yzc-ask-d-" + p.id, p.detail, t.muted));
  const columns = Math.floor(((chat.boxWidth || (chat.paneWidth || 680) - 90) - 32) / 7.6);
  const asked = (lines) => div().id("yzc-ask-line").w_full().flex_none().max_h(22 * lines + 8).overflow_y_scroll().tooltip(asks)
    .child(sized(chat, "ask", div()).px(10).py(4).text_size(14).line_height("22px").font_medium().text_color(t.strong).child(clip(asks, lines * columns)));
  const last = () => sized(chat, "foot", h_flex()).w_full().flex_none().min_h(22).px(8).gap(4).items_center().justify_end().flex_wrap()
    .when(!low, (el) => el.child(div().flex_1().min_w(0).truncate().text_size(11.5).text_color(t.dim).child(hint)))
    .when(Boolean(a.busy) && a.busy.pick === undefined && a.busy.text === undefined && !a.busy.submit, (el) => el.child(loader(t)))
    .children(footed);

  const tiny = !rooms && room < TINY, card = (el) => framed(chat, p.id, el);
  // While the field has the keyboard in a low pane it has its room first; the question gets what is left.
  const writing = (low || !rooms) && a.write && a.focused && !p.stuck;
  const free = body - told(a, "field", 40) - (notes ? told(a, "notes", 40) + 4 : 0), keys = footed.length ? told(a, "foot", 40) + 4 : 0;
  const keyed = keys > 0 && free - keys >= 34, rest = free - (keyed ? keys : 0), whole = told(a, "q") + 4 <= rest;
  const pinned = !tiny && pin && body - askRoom >= 60;
  // No line to spare for the sentence that asks: the title says it.
  const inTitle = Boolean(asks) && (writing ? !whole && rest < 34 : !rooms && pin && !pinned);
  const title = h_flex().h(30).flex_none().w_full().pl(8).pr(2).gap(8).items_center()
      .child(svg(icon("chat")).flex_none().size(14).text_color(t.violet))
      .child(div().id("yzc-ask-title").min_w(0).flex_1().truncate().text_size(12.5).font_medium().text_color(inTitle ? t.strong : t.muted)
        .when(inTitle, (el) => el.tooltip(asks)).child(inTitle ? asks : p.header || name + " asks"))
    .when((p.page?.total ?? 0) > 1, (el) => el.child(pages(chat, p, t)))
    .child(closeKey(chat, p, t));
  const el = v_flex().id("yzc-questions").key_context("YzcAsk" + (a.field.value().includes("\n") ? "" : " YzcAskLine")).w_full().p(tiny ? 2 : 6).gap(4).rounded(22).bg(t.shell)
    .when(!tiny, (el) => el.child(title));
  a.whole = !rooms;
  if (writing) {
    return card(el.when(whole && Boolean(p.q), (el) => el.child(question())).when(!whole && rest >= 34, (el) => el.child(asked(Math.floor((rest - 12) / 22))))
      .when(Boolean(notes), (el) => el.child(notes)).child(answerField(chat, p, t)).when(keyed, (el) => el.child(last())));
  }
  if (!rooms) {
    const need = wants.reduce((n, w) => n + w, 0) + inner + (tiny ? 34 : 0);
    return card(el.when(pinned, (el) => el.child(asked(askLines)))
      .child(scrollArea("yzc-ask-body", tiny ? room - 4 : Math.max(40, body - (pinned ? askRoom : 0)), v_flex().gap(2).track_scroll(a.scroll)
        .child(sized(chat, "head", v_flex()).w_full().flex_none().gap(4).when(Boolean(notes), (el) => el.child(notes))
          .when(Boolean(p.q), (el) => el.child(question())).when(Boolean(p.detail), (el) => el.child(about())).when(tiny, (el) => el.child(title)))
        .children(rows).when(loose, (el) => el.child(answerField(chat, p, t))).when(footer, (el) => el.child(last())), { need, color: !tiny && fades(chat, under) })));
  }
  return card(el.when(tabbed, (el) => el.child(tabs(chat, p, t)))
    .when(Boolean(p.q), (el) => el.child(scrollArea("yzc-prompt-q", rooms[0], v_flex().track_scroll(a.words).child(question()), { need: wants[0], color: under })))
    .when(pin, (el) => el.child(asked(askLines)))
    .when(Boolean(p.detail), (el) => el.child(scrollArea("yzc-ask-detail", rooms[1], div().child(about()), { need: wants[1], color: under })))
    .when(rows.length > 0, (el) => el.child(optionList(chat, "yzc-ask-list", rooms[2], rows, listNeed, under)))
    .when(loose, (el) => el.child(answerField(chat, p, t)))
    .when(Boolean(notes), (el) => el.child(notes))
    .when(footer, (el) => el.child(last())));
}

// Nothing fades over the row the keyboard is on.
export const fades = (chat, color) => !chat.asks.moved && !chat.asks.write && color;

export const optionList = (chat, id, room, rows, need, color) => scrollArea(id, room, v_flex().gap(2).track_scroll(chat.asks.scroll)
  .on_size_change(() => chat.asks.reveal(chat.asks.at)).child(div().flex_none().h(0)).children(rows), { need, color: fades(chat, color) });

export function closeKey(chat, p, t) {
  const many = chat.state.agent === "agy" && (p.page?.total ?? 0) > 1;
  return div().id("yzc-prompt-cancel").flex_none().size(24).flex().items_center().justify_center().rounded(12).cursor_pointer()
    .text_color(t.dim).hover((s) => s.bg(t.hover).text_color(t.strong)).tooltip(p.via === "message" ? "Hide this question (Esc)" : many ? "Skip the rest (Esc)" : "Cancel (Esc)")
    .on_click(press(chat, () => chat.asks.cancel())).child(svg(icon("x")).size(13));
}

// Any other list the CLI opened. Its own cursor is the highlight: some of these act on the arrows.
export function menuCard(chat, p, t) {
  const a = chat.asks, notes = dialogNotes(chat, p, t), wide = (chat.paneWidth || 680) >= 520, hidden = hiddenOptions(p), numbered = p.options.some((o) => o.n != null);
  const above = Boolean(p.q && p.header) || Boolean(p.typing?.text) || Boolean(p.note);
  const need = p.options.reduce((n, _o, i) => n + told(a, i), 0);
  const room = Math.max(38, Math.min(480, cardRoom(chat) - 10 - 34 - (above ? told(a, "q", 24) + 2 : 0) - (notes ? told(a, "notes", 40) + 2 : 0)));
  const key = (name, keys) => div().id("yzc-menu-key-" + name).size(24).flex().items_center().justify_center().rounded(12)
    .cursor_pointer().text_color(t.muted).hover((s) => s.bg(t.hover)).on_click(press(chat, () => chat.keys(keys)));
  const row = (i) => {
    const o = optionOf(p.options[i]), on = a.at === i;
    return sized(chat, i, div()).w_full().flex_none().child(h_flex().id("yzc-opt-" + i).w_full().min_h(34).px(10).py(6).gap(10).items_center().rounded(10).cursor_pointer()
      .border_1().border_color(on ? t.dim : "#00000000").when(on, (el) => el.bg(t.raised)).hover((s) => s.bg(t.hover)).on_click(tap(chat, () => a.press(i)))
      .when(numbered, (el) => el.child(div().flex_none().w(18).font_family(MONO).text_size(11.5).text_color(t.dim).child(String(numberOf(p.options, i) ?? ""))))
      .when(wide, (el) => el.child(div().flex_none().max_w("60%").text_size(13).font_medium().text_color(t.strong).child(o.label))
        .child(div().id("yzc-menu-desc-" + i).flex_1().min_w(0).truncate().text_size(12).text_color(t.muted).when(Boolean(o.desc), (d) => d.tooltip(o.desc)).child(o.desc ?? "")))
      .when(!wide, (el) => el.child(v_flex().flex_1().min_w(0).gap(1).child(div().text_size(13).font_medium().text_color(t.strong).child(o.label))
        .when(Boolean(o.desc), (d) => d.child(div().text_size(12).line_height("17px").text_color(t.muted).child(o.desc)))))
      .when(o.role === "more", (el) => el.child(svg(icon("chevron-right")).flex_none().size(13).text_color(t.dim)))
      .child(a.busy?.pick === i ? loader(t) : svg(icon("check")).flex_none().size(14).text_color(o.checked ? t.strong : "#00000000")));
  };
  return framed(chat, p.id, v_flex().id("yzc-menu-card").w_full().p(4).gap(2).rounded(16).bg(t.popover).border_1().border_color(t.border).shadow_md()
    .child(h_flex().h(32).pl(10).pr(4).gap(6).items_center()
      .child(div().flex_1().min_w(0).truncate().text_size(12.5).font_medium().text_color(t.muted).child(p.header || p.q || chat.agentName()))
      .when(Boolean(p.total), (el) => el.child(div().font_family(MONO).text_size(11.5).text_color(t.dim).child(p.position + "/" + p.total)))
      .when(Boolean(hidden), (el) => el.child(key("up", ["up"]).child(svg(icon("send")).size(13)))
        .child(key("down", ["down"]).child(svg(icon("arrow-down")).size(13))))
      .child(key("close", ["esc"]).tooltip("Close (Esc)").child(svg(icon("x")).size(13))))
    .when(above, (el) => el.child(sized(chat, "q", v_flex()).px(10).pb(4).gap(4).text_size(12.5).line_height("18px").text_color(t.muted)
      .when(Boolean(p.q && p.header), (d) => d.child(div().child(p.q))).when(Boolean(p.typing?.text), (d) => d.child(div().child("Search: " + p.typing.text)))
      .when(Boolean(p.note), (d) => d.child(div().text_color(t.warning).child(p.note)))))
    .child(optionList(chat, "yzc-menu-list", room, p.options.map((_o, i) => row(i)), need, t.popover))
    .when(Boolean(notes), (el) => el.child(notes)));
}
