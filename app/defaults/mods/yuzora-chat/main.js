// Each pane draws its agent's session with native GPUI components. The
// chat service reads the session and screen, and sends only what changed.
//
// In a pane frame this copy owns just props().terminal. A terminal stays attached
// behind its chat, including when its tab is put away. Older personal layouts can
// still put one copy in a "view" stack instead (legacyView).
//
// The thread is a virtual list: only the rows on screen are built, so scrolling costs
// the same with ten messages or a thousand. A virtual list needs each row's height
// before it places it; rows are measured once, out of sight (the meter), and again
// when what they show changes. Until then the list keeps drawing what it measured, so a
// slot and what fills it always agree: nothing overlaps, jumps or blinks while a reply
// grows, a sent message lands or the chat comes back to a thread it drew before. thread.js
// keeps the rows, so an event costs what it changed and not the length of the thread.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, TextView, TextareaState, ScrollHandle, VirtualListScrollHandle, Scrollbar, v_virtual_list } from "gpui-base";
import { appHome, panes, focused, props, checking, pickFiles, readTextFile, run, theme, settings, shared, setShared, nextCommand, window } from "herdr";
import { Chatd, sleep, hash } from "./chatd.js";
import { paneHeader, chattable, chatFaces, setChatFace, chatShown } from "./header.js";
import { parts, bytes, htmlPieces, markdownPieces, PIECE } from "./mermaid.js";
import { readDraft, clearKeys, hasAttachment, attachments, pieces as draftPieces } from "./draft.js";
import { TICK, MAX_MS, unitsAt, revealStops, stopAt, shownAt } from "./reveal.js";

import { palette, icon as ICON, inset } from "./ui.js";
import { chatRow, rowLook, chip, jumpPill, pictureFrame, replyActions, threadEnd } from "./ai-chat.js";
import { boxRows, composer, openMenu } from "./ai-composer.js";
import { Asks, askActions, askKeys } from "./ai-question.js";
import { ModelPicker, pickerKeys } from "./ai-model-selector.js";
import { PanelField, enters, panelCard, panelId } from "./panel.js";
import { ASKS, shows, toggle, track, verb } from "./groups.js";
import { ThreadRows, untilTick } from "./thread.js";
import { addFiles, askLine, fileContent, messageWithFiles, isPicture, pastedImage, skillAt, skillChoices, modelStep } from "./controls.js";

const PAGE = 60;
const MEASURE_PER_FRAME = 30;
// Replies that come this close after one another show whole: the agent is writing faster than
// typing them out would read.
const BURST_MS = 2000;
// How many terminals' threads stay measured for coming back to them.
const KEEP = 8;
// Before this long, loading a thread shows nothing rather than a notice that flashes by.
const QUIET_MS = 600;
// A code fence longer than any run of backticks in src, so src shows as written.
const fenceFor = (src) => "`".repeat(Math.max(3, ...[...src.matchAll(/`+/g)].map((m) => m[0].length + 1)));
const AGENTS = new Set(["agy", "claude", "codex", "pi"]);
// Messages kept per terminal for Up and Down in the composer.
const HISTORY = 50;
// How long Stop shows it was pressed, before the agent's own state says it stopped.
const STOP_MS = 2500;
const NOT_THERE = "This didn't reach the terminal, so it is here again.";
const STOPPED = "Stopped before it was sent.";
const CLOSED = "the chat service closed";
const NOT_READY = "The chat isn't connected to an agent yet: your message is kept.";
// How soon the service is asked again for the agent the pane runs, and at most how much later each time.
const REBIND_MS = 700;
const REBIND_MAX = 5000;
// How long a reply's Copy key says it copied.
const COPIED_MS = 1600;
// A reply being typed out that no frame drew for this long shows whole.
const STALL_MS = 1000;
// The CLI has this long to move its cursor where the list already shows it.
const MOVE_MS = 1000;
// How long after the paste-image key to look for the image in the agent's input box (it reads the clipboard itself).
const PASTE_LOOKS = [250, 400, 600, 900, 1400, 2000];
// Between two questions of one call pi's screen shows neither: the card stays up this long.
const GAP_MS = 400;
// How long a sent message waits for its echo, and how long a reply is waited for.
const ECHO_MS = 30000;
const REPLY_MS = 120000;
// A message waits this long for a model or effort chosen just before it.
const SWITCH_MS = 2000;
// A command that opened nothing and wrote nothing here by now only printed in the terminal. A screen
// the service has no reader for shows a second after the input box went.
const PRINTED_MS = 3000;
// What a raw panel draws this soon after it was closed is still about that.
const SHUT_MS = 2000;
const STARTS_ANEW = /^\/(?:new|clear)\b/;
// These open an editor in the terminal, which nothing here can leave.
const OPENS_EDITOR = { agy: /^\/keybindings\b/, claude: /^\/keybindings\b/ };
// What is a command of the CLI's own, also while a question asked in the conversation waits. "/tmp/x" is none.
const COMMAND = { claude: /^(?:\/[a-z][\w:.-]*(?:\s|$)|!\S)/i, codex: /^(?:\/[a-z][\w:.-]*(?:\s|$)|!\S|\$[a-z])/i, pi: /^(?:\/[a-z][\w:.-]*(?:\s|$)|!\S)/i, agy: /^\/[a-z][\w:.-]*(?:\s|$)/i };
// How often the files for an "@…" are asked for while it is typed, and while the folder is still read.
const FILES_MS = 80;
const FILES_AGAIN_MS = 300;
// An agent that waits for the person this long without a question the chat can show has ended its turn.
const BLOCKED_MS = 5000;
// How old a request to bring the terminal's typed text over may be when the chat sees it.
const TAKE_MS = 5000;
// An agent folds a long paste into a marker that can't be edited, there or here ([Pasted text #1
// +3 lines] from 4 lines or 800 characters in Claude Code, [paste #1 +11 lines] past 10 lines or
// 1000 characters in pi). What goes back to the terminal goes in pieces under that, further apart
// than Claude Code takes the pieces of one paste to be.
const PART_LINES = 3;
const PART_CHARS = 700;
const PART_MS = 150;
// What pi types for an image pasted in it: the path of the file it saved the image to.
const PI_IMAGE = /pi-clipboard-[0-9a-f-]{36}\.[a-z]+/gi;
const piImages = (s) => (String(s ?? "").match(PI_IMAGE) ?? []).length;

// text in pieces of at most PART_LINES lines and PART_CHARS characters, in order (a piece starts
// with the line break that ends the one before it).
function pasteParts(text) {
  const segs = [];
  text.split("\n").forEach((line, i) => {
    const cps = [...line];
    for (let k = 0; k === 0 || k < cps.length; k += PART_CHARS - 1) segs.push((i && k === 0 ? "\n" : "") + cps.slice(k, k + PART_CHARS - 1).join(""));
  });
  const parts = [];
  let cur = "";
  for (const s of segs) {
    const breaks = (cur.match(/\n/g) ?? []).length + (s.startsWith("\n") ? 1 : 0);
    if (cur && (breaks >= PART_LINES || [...cur].length + [...s].length > PART_CHARS)) { parts.push(cur); cur = ""; }
    cur += s;
  }
  if (cur) parts.push(cur);
  return parts;
}

// Mounted only under the last complete reply. This view owns its callbacks,
// so the virtual list can rebuild its rows without registering any handlers.
class ReplyActions extends View {
  init(props) { this.chat = props.chat; }
  render() {
    const chat = this.chat, reply = chat.entries.at(-1);
    if (reply?.k !== "assistant") return div();
    const vote = this.vote?.entry === reply ? this.vote.value : null;
    return replyActions(palette(theme()), vote, (name, cx) => {
      if (chat.entries.at(-1) !== reply) return;
      if (name === "copy") {
        cx.write_to_clipboard(reply.t);
        this.copied = reply;
        cx.timer.after(COPIED_MS, (cx) => { this.copied = null; cx.notify(); });
      } else if (name === "again") chat.reusePrompt(reply);
      else this.vote = vote === name ? null : { entry: reply, value: name };
      cx.notify();
    }, this.copied === reply);
  }
}

// The strip over the chat: a view of its own, so a keystroke leaves it alone.
class Header extends View {
  init(props, cx) {
    this.chat = props.chat;
    cx.spawn(async (owner) => { this.chat.headerCx = owner; });
  }
  render() { return this.chat.header(); }
}

// The thread, a view of its own mounted cached (render()): a keystroke in the composer draws the
// composer alone. Chat holds its state, and draws it again whenever what it shows changes (redraw()).
class Thread extends View {
  init(props, cx) {
    this.chat = props.chat;
    this.chat.replyBar = cx.new(ReplyActions, { chat: this.chat });
    // A promise may resume inside another pane's application. The child task's
    // own context always addresses this thread and never the waking pane.
    cx.spawn(async (owner) => { this.chat.threadCx = owner; });
  }
  render() { return this.chat.thread(palette(theme())); }
}

export default class Chat extends View {
  init(_props, cx) {
    const frame = props();
    this.bound = frame?.chatPane && frame.pane ? frame : null;
    this.chatd = new Chatd();
    this.conn = "starting";
    this.error = null;
    this.notice = null;
    this.state = null;
    this.entries = [];
    this.first = 0;
    this.pending = [];
    // The rows the person opened or closed, the groups seen at work (groups.js), and what an
    // opened tool call holds, by row key.
    this.open = new Set();
    this.seen = new Map();
    this.bodies = new Map();
    this.list = new ThreadRows();
    this.groupLive = false;
    this.alarms = {};
    this.sigs = {};
    this.cmds = null;
    this.menu = null;
    this.menuSeq = 0;
    this.menuClosed = null;
    this.want = undefined;
    this.watching = undefined;
    this.epoch = 0;
    this.shown = undefined;
    this.shownSent = undefined;
    this.hovered = false;
    // Thread: the width its rows were measured at, whether to stick to the bottom, an item to
    // bring to the top after a page loads.
    this.cache = new Map();
    this.revealed = true;
    this.bodyH = 0;
    this.sentAt = 0;
    this.watchAt = 0;
    this.memo = new WeakMap();
    this.width = 0;
    this.follow = true;
    this.anchor = null;
    this.unseen = false;
    // The reply being typed out ({key, start}, reveal()), and until when replies show whole.
    this.rev = null;
    this.burstUntil = 0;
    // The first reply not brought into view yet, and the message just sent, which stands at the top.
    this.goal = this.top = null;
    this.mmd = new Map();
    this.wake = null;
    // Per terminal: what was typed and not sent, and what was sent (oldest first).
    this.drafts = new Map();
    this.uploads = new Map();
    this.history = new Map();
    // While Up and Down walk the history: where, and what was being written before.
    this.step = null;
    this.stopping = 0;
    // The messages that wait for a model just chosen; the sends whose end isn't known yet, by number;
    // what Enter was pressed for before the agent could take it.
    this.holds = new Set();
    this.checks = new Map();
    this.later = null;
    // The raw panel that was closed here: how it read (sig), and what the terminal shows of it now.
    this.shut = null;
    this.filesAt = 0;
    this.answering = null;
    // When the turn at work began, {from, to}, where that was seen.
    this.turn = null;
    this.bindWait = REBIND_MS;
    // The questions put away (putAway()), by id: the turn each belongs to.
    this.away = new Map();
    this.toast = null;
    // What the agent's own input box holds while the chat shows, {terminal, text}: an image
    // pasted here, or what was typed in the terminal with one. It goes in ahead of the next message.
    this.held = null;
    // The terminal whose typed text comes to the composer (adopt()), once the chat shows it.
    this.adoptFor = null;
    this.scroll = VirtualListScrollHandle.new();
    this.filesScroll = ScrollHandle.new();
    this.threadView = cx.new(Thread, { chat: this });
    this.headerView = cx.new(Header, { chat: this });
    this.input = TextareaState.new({});
    this.input.set_auto_grow(1, this.boxRows = 8);
    // The composer may grow with this change: a thread at its end stays there in the same frame.
    this.input.on("change", (_e, cx) => {
      if (this.atBottom()) this.follow = true;
      // Edited: no longer walking the history.
      const text = this.input.value();
      if (this.step && text !== this.step.text) this.step = null;
      if (text !== this.later) this.later = null;
      if (text !== this.menu?.text) this.updateMenu();
      // The text box draws itself: what is around it changes with few keys.
      const look = this.typingLook(text);
      if (look === null || look !== this.typed) cx.notify();
    });
    // A paste with no text in it: an image, for the agent.
    this.input.on("paste_other", (_e, cx) => { this.pasteImage(); cx.notify(); });
    this.input.on("focus", (_e, cx) => { this.inputFocused = true; cx.notify(); });
    this.input.on("blur", (_e, cx) => { this.inputFocused = false; cx.notify(); });
    this.asks = new Asks(this);
    this.field = new PanelField(this);
    this.picker = new ModelPicker(this, cx);
    this.meterOpen = false;
    cx.bind_keys([
      { keystroke: "up", action: "yzc_menu_up", context: "YzcMenu > Input" },
      { keystroke: "down", action: "yzc_menu_down", context: "YzcMenu > Input" },
      { keystroke: "tab", action: "yzc_menu_pick", context: "YzcMenu > Input" },
      { keystroke: "escape", action: "yzc_menu_close", context: "YzcMenu > Input" },
      // Before the text box puts a line break over what is selected.
      ...["YzcMenu", "YzcHist", "YzcPrompt", "YzcComposer", "YzcPanel", "YzcModel"].flatMap((c) => ["enter", "cmd-enter", "ctrl-enter"].map((keystroke) => ({ keystroke, action: "yzc_send", context: c + " > Input" }))),
      // The composer's key context says what Up, Down, Esc and the digits do (composer()).
      { keystroke: "up", action: "yzc_hist_prev", context: "YzcHist > Input" },
      { keystroke: "down", action: "yzc_hist_next", context: "YzcHist > Input" },
      ...["YzcHist", "YzcPrompt", "YzcComposer", "YzcField"].map((c) => ({ keystroke: "escape", action: "yzc_escape", context: c + " > Input" })),
      ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => ({ keystroke: String(n), action: "yzc_answer_" + n, context: "Yzc" + n + " > Input" })),
      // A panel the agent shows (/config): with nothing typed, the arrows and Space move in it.
      ...["up", "down", "left", "right", "space", "pageup", "pagedown"].map((k) => ({ keystroke: k, action: "yzc_panel_" + k, context: "YzcPanel > Input" })),
      ...["up", "down", "left", "right", "pageup", "pagedown", "tab"].map((k) => ({ keystroke: k, action: "yzc_panel_" + k, context: "YzcModel > Input" })),
      ...["up", "down", "tab"].map((k) => ({ keystroke: k, action: "yzc_field_" + k, context: "YzcField > Input" })),
      { keystroke: "escape", action: "yzc_escape", context: "YzcModel > Input" },
      { keystroke: "escape", action: "yzc_escape", context: "YzcPanel > Input" },
      { keystroke: "cmd-shift-j", action: "yzc_terminal", context: "YzcRoot" },
      { keystroke: "ctrl-shift-j", action: "yzc_terminal", context: "YzcRoot" },
      // Esc with the focus off the text box (a panel's key, selected text): the view's.
      { keystroke: "escape", action: "yzc_escape", context: "YzcRoot" },
      // A question's pages.
      ...["YzcPaged", "YzcAsk"].flatMap((c) => [
        { keystroke: "tab", action: "yzc_ask_next", context: c + " > Input" },
        { keystroke: "shift-tab", action: "yzc_ask_prev", context: c + " > Input" },
      ]),
      ...askKeys, ...pickerKeys,
    ]);
    if (checking()) return;
    cx.spawn(async (cx) => this.run(cx));
    cx.spawn(async (cx) => {
      for (;;) {
        const c = await nextCommand();
        if (c === "hide") { this.setShown(false); continue; }
        // Mod key bindings are broadcast to all visible copies.
        if (this.bound && focused()?.pane !== this.bound.pane) continue;
        if (c === "terminal") this.toTerminal();
        if (c === "focus" && this.isShown()) this.input.focus();
        if (c === "chat") this.toChat();
        if (c === "toggle") { if (this.isShown()) this.toTerminal(); else this.toChat(); }
        this.redraw(cx);
      }
    });
  }

  poke() {
    const w = this.wake;
    this.wake = null;
    if (w) w();
  }

  close() {
    this.epoch++;
    this.closed = true;
    this.chatd.close();
    this.acx = this.threadCx = this.headerCx = null;
  }

  // Connects (starting the chat service when needed), then follows what render asks for:
  // which terminal to watch and whether the view is on screen.
  async run(cx) {
    this.acx = cx;
    // A shell or a mod pane needs only the strip. Start networking on first use.
    while (this.bound && !this.want) await new Promise((resolve) => { this.wake = resolve; });
    if (this.adoptFor) cx.spawn(async (cx) => this.adopt(cx));
    while (!this.closed) {
      try {
        this.conn = "starting";
        this.connAt = Date.now();
        this.redraw(cx);
        sleep(cx, QUIET_MS + 50).then(() => this.redraw(cx));
        await this.chatd.open(cx, (msg) => this.arrived(msg), () => {
          for (const done of this.checks.values()) if (typeof done === "function") done({ lost: true });
          this.checks.clear();
          this.poke();
        });
        if (this.closed) return;
        this.conn = "ready";
        this.error = null;
        this.epoch++;
        this.watching = undefined;
        this.shownSent = undefined;
        this.mmd.clear();
        this.redraw(cx);
        while (this.chatd.alive) {
          await this.sync(cx);
          if (this.want === this.watching && this.shown === this.shownSent && this.chatd.alive) {
            await new Promise((resolve) => { this.wake = resolve; });
          }
        }
      } catch (e) {
        if (this.closed) return;
        this.conn = "error";
        this.error = String(e?.message ?? e);
        this.redraw(cx);
      }
      // Retry (empty()) cuts the wait short.
      await Promise.race([sleep(cx, this.conn === "error" ? 4000 : 800), new Promise((resolve) => { this.retryNow = resolve; })]);
      this.retryNow = null;
    }
  }

  retry() {
    const r = this.retryNow;
    this.retryNow = null;
    if (r) r();
  }

  // Until the service has found the agent the pane runs, it is asked again.
  rebind() {
    const program = this.program();
    const other = this.shown && this.state && this.watching === this.want && AGENTS.has(program) && (program !== this.state.agent || this.state.ended);
    if (!other) this.bindWait = REBIND_MS;
    this.alarm("bind", other ? this.alarms.bind ?? Date.now() + this.bindWait : null, () => {
      this.bindWait = Math.min(REBIND_MAX, 2 * this.bindWait);
      this.refresh();
    });
  }

  // Asks for the terminal's session again (the sidecar binds it anew).
  refresh() {
    this.epoch++;
    this.watching = undefined;
    this.watchAt = Date.now();
    this.poke();
  }

  async sync(cx) {
    if (this.want !== this.watching) {
      const t = this.want;
      const epoch = this.epoch;
      sleep(cx, QUIET_MS + 50).then(() => this.redraw(cx));
      // What Herdr says it runs: where herdr-core can't tell the foreground (Windows), it names the agent.
      const program = t ? panes().find((p) => p.terminal === t)?.program?.key : undefined;
      const r = await this.chatd.call("watch", { terminal: t ?? "", program });
      if (epoch !== this.epoch || !this.chatd.alive) return;
      // A cached thread is display-only until this socket acknowledges its target.
      if (t && r.state?.terminal !== t) throw new Error(r.error || "The chat service returned a different terminal.");
      this.watching = t;
      this.apply(r.state ?? null);
      this.redraw(cx);
      this.beat();
      if (t) await this.askCommands();
      if (epoch !== this.epoch) return;
      this.catchUp();
    }
    if (this.shown !== this.shownSent) {
      this.shownSent = this.shown;
      await this.chatd.call("visible", { on: Boolean(this.shown) });
      // shown is what the last render saw, and a chat put away isn't drawn: it can still say
      // true. Only a chat on screen takes the keyboard; a hidden one would take it from the terminal.
      if (this.shown && this.isShown() && (!this.bound || this.pane()?.focused)) {
        this.follow = true;
        this.input.focus();
      }
      this.redraw(cx);
      this.beat();
    }
    this.rebind();
  }

  // The commands and skills of this agent in this conversation, once.
  askCommands() {
    const of = this.state?.agent + " " + this.state?.session;
    if (this.cmdsOf?.of === of) return this.cmdsOf.asked;
    if (this.cmdsOf && this.cmdsOf.of.split(" ")[0] !== of.split(" ")[0]) this.cmds = null;
    const mine = this.cmdsOf = { of };
    return mine.asked = this.chatd.call("commands").then((r) => {
      if (this.cmdsOf !== mine) return;
      if (r.error) this.cmdsOf = null;
      this.cmds = r.items ?? [];
      if (!this.input.value().startsWith("/")) return;
      this.updateMenu();
      this.acx?.notify();
    });
  }

  // The chat moves to another terminal. Each terminal's thread is kept, measured: coming back
  // draws it in the same frame instead of loading and measuring it again.
  swap(next) {
    this.epoch++;
    this.modelNav = this.gesture = null;
    this.watching = undefined;
    this.notice = null;
    this.later = this.shut = null;
    this.rev = null;
    this.alarms = {};
    this.stopping = 0;
    this.turn = this.cmdsOf = null;
    this.asks.reset();
    this.field.reset();
    this.picker.reset();
    this.meterOpen = false;
    // Called while drawn: the thread is told after this frame (the host's change that moved the
    // chat has drawn it in this one).
    Promise.resolve().then(() => this.threadCx?.notify());
    if (this.want && this.inputFor === this.want) this.drafts.set(this.want, this.input.value());
    if (this.want && this.state) {
      this.cache.delete(this.want);
      this.cache.set(this.want, { state: this.state, entries: this.entries, first: this.first,
        list: this.list, open: this.open, seen: this.seen, bodies: this.bodies });
      while (this.cache.size > KEEP) this.cache.delete(this.cache.keys().next().value);
    }
    this.restore(next);
    this.want = next;
    this.pending = [];
    this.cmds = null;
    this.menu = null;
    this.step = null;
    this.answering = null;
    this.held = null;
    this.watchAt = Date.now();
    // The composer shows that terminal's draft: set after this frame, not while it is drawn.
    Promise.resolve().then(() => {
      if (this.closed || this.want !== next) return;
      this.asks.sync();
      this.field.sync();
      const draft = (next && this.drafts.get(next)) || "";
      this.inputFor = next;
      if (this.input.value() === draft) return;
      this.menuClosed = draft;
      this.input.set_value(draft);
      this.input.set_selected_range({ start: draft.length, end: draft.length });
      this.acx?.notify();
    });
  }

  restore(t) {
    const c = t ? this.cache.get(t) : null;
    this.state = c?.state ?? null;
    this.entries = c?.entries ?? [];
    this.first = c?.first ?? 0;
    this.list = c?.list ?? new ThreadRows();
    this.open = c?.open ?? new Set();
    this.seen = c?.seen ?? new Map();
    this.bodies = c?.bodies ?? new Map();
    this.sigs = {};
    this.follow = true;
    this.goal = this.top = this.anchor = null;
    this.unseen = false;
    // Shown once its rows are measured and it is at its end: never half drawn at the top.
    this.revealed = false;
  }

  apply(s) {
    this.modelNav = this.gesture = null;
    this.alarm("gap", null);
    // The same rows again: one who scrolled up stays there.
    const same = this.state?.session && this.state.session === s?.session && this.first === (s.entries?.[0]?.i ?? s.total ?? 0);
    const stays = same && !this.follow && !this.atBottom();
    if (this.menu?.kind === "skill" && (this.state?.session !== s?.session || s?.agent !== "codex")) this.menu = null;
    if (this.state?.session && this.state.session !== s?.session) {
      this.open.clear();
      this.seen.clear();
      this.bodies = new Map();
      this.list = new ThreadRows();
      this.answering = null;
      this.anchor = null;
      this.turn = null;
      this.top = null;
    }
    this.command = null;
    if (this.state?.agent !== s?.agent) this.picker.reset();
    this.state = s;
    this.hush();
    this.entries = s?.entries ?? [];
    this.first = this.entries.length ? this.entries[0].i : (s?.total ?? 0);
    for (const key of this.bodies.keys()) this.checkBody(key);
    this.sigs = { prompt: JSON.stringify(s?.prompt ?? null) };
    if (s?.prompt) this.prompted(s.prompt);
    if (AGENTS.has(s?.agent) && s.terminal) (this.had ??= new Set()).add(s.terminal);
    this.follow = !stays;
    this.unseen = stays && this.unseen;
    this.rev = this.goal = null;
    this.settlePending();
    this.list.reset(this.entries, this.first, this.seen);
    this.asks.sync();
    this.field.sync();
    this.settleNotice();
    if (this.cmdsOf) this.askCommands();
  }

  // An event draws only the view it changed: many change nothing on show.
  arrived(m) {
    if (m.ev === "settled") return this.settled(m);
    if (this.onEvent(m)) this.acx?.notify();
    this.catchUp();
    if (this.threadStale()) this.threadCx?.notify();
    this.beat();
  }

  // The keys of m that differ from the state go into it. Says whether any did.
  take(m, keys) {
    let changed = false;
    for (const k of keys) {
      if (!(k in m)) continue;
      const now = JSON.stringify(m[k] ?? null);
      if (now === (this.sigs[k] ?? JSON.stringify(this.state[k] ?? null))) continue;
      this.sigs[k] = now;
      this.state[k] = m[k];
      changed = true;
      if (k === "prompt") this.prompted(m.prompt);
      if (k === "panel") this.hush();
      if (k === "agent") { this.picker.reset(); this.askCommands(); }
    }
    return changed;
  }

  // A raw panel closed here stays closed until it shows something else. What it draws at first is its
  // answer to the Esc (vim's "^["): only what still shows after that is something else.
  hush() {
    const { shut, state } = this, panel = state?.panel ?? null;
    if (!shut) return;
    if (panel && (!panel.raw || (Date.now() >= shut.until && JSON.stringify(panel) !== shut.sig))) this.shut = null;
    else {
      shut.now = panel;
      if (state) state.panel = null;
      if (!panel && Date.now() >= shut.until) this.shut = null;
    }
  }

  // Shows a closed panel again. `changed`: only if it isn't the same one any more.
  unshut(changed) {
    const { shut } = this;
    if (!shut || (changed && shut.now && JSON.stringify(shut.now) === shut.sig)) return;
    this.shut = null;
    if (!shut.now || !this.state) return;
    this.state.panel = shut.now;
    this.asks.sync();
    this.field.sync();
    this.settleNotice();
    this.acx?.notify();
  }

  // Whether a panel is over the agent's own input box, on show here or closed.
  covered() { return Boolean(this.state?.panel || this.shut?.now); }

  // Whether this event only says that no question shows for a moment: another one follows, or it is
  // gone for good once the time is up.
  between(m) {
    const p = this.state.prompt, waits = "blocked" in m ? m.blocked : this.state.blocked;
    if (!("prompt" in m)) return false;
    if (m.prompt || !p || p.kind !== "question" || p.via === "message" || m.panel || !waits || !this.acx) {
      this.alarm("gap", null);
      return false;
    }
    if (!this.alarms.gap) this.alarm("gap", Date.now() + GAP_MS, () => {
      this.take({ prompt: null }, ["prompt"]);
      this.asks.sync();
      this.settleNotice();
      this.redraw(this.acx);
    });
    return true;
  }

  // Answers whether what is around the thread shows something else now.
  onEvent(m) {
    if (!this.want || this.watching !== this.want || (m.ev === "snapshot" && m.state?.terminal !== this.want)) return false;
    if (!this.state && m.ev !== "snapshot") return false;
    const bottom = this.atBottom();
    let changed = false;
    if (m.ev === "snapshot") {
      this.apply(m.state);
      changed = true;
    } else {
      const waiting = this.waiting(), { notice, answering } = this, { prompt, panel, working } = this.state;
      if (m.ev === "entries") {
        const total = this.state.total ?? 0;
        const from = Math.min(...(m.entries ?? []).map((e) => this.upsert(e)));
        if ("total" in m) this.state.total = m.total;
        changed = this.take(m, ["working", "blocked", "model", "effort", "modelRev", "usage", "screen", "agent", "ended"]);
        this.settlePending();
        if (from < Infinity) this.list.segment(this.entries, this.first, from, this.seen);
        if (!bottom && (m.total ?? 0) > total) this.unseen = true;
        const added = (m.entries ?? []).filter((e) => e.i >= total), reply = added.find((e) => e.k === "assistant" && e.t?.trim());
        if (bottom && reply) this.goal ??= "e" + reply.i;
        this.typeOut(added, bottom);
      } else if (m.ev === "state") changed = this.take(m, ["working", "blocked", "ended"]);
      else if (m.ev === "live") {
        // The same question again after none: another one, though it reads the same.
        const again = m.prompt && this.alarms.gap;
        changed = this.take(m, [...(this.between(m) ? [] : ["prompt"]), "panel", "screen", "model", "effort", "modelRev", "working", "blocked", "ended"]);
        if (again) this.asks.again();
        const p = this.state.prompt;
        if (!p || this.answering?.id !== p.id) this.answering = null;
        if (p !== prompt || this.state.panel !== panel) this.asks.sync();
        if (this.state.panel !== panel) this.field.sync();
      }
      if (this.state.working && !working && !(this.turn && !this.turn.to)) this.turn = { from: Date.now() };
      this.settleNotice();
      if (this.command && (this.state.prompt || this.state.panel || this.state.working || this.state.total !== this.command.total)) this.command = null;
      changed ||= waiting !== this.waiting() || notice !== this.notice || answering !== this.answering;
    }
    // Only a thread that grows or shrinks has to be brought to its end again.
    if (bottom && this.threadStale()) this.follow = true;
    return changed;
  }

  // A dialog the CLI shows, new or with its cursor elsewhere. In its model list the highlight on
  // show (state.prompt) runs ahead of the CLI's own cursor (this.cursor) while keys are on their way.
  prompted(p) {
    const nav = this.modelNav, now = Date.now();
    if (p?.selector !== "model") this.modelNav = this.gesture = null;
    this.cursor = p;
    if (p && this.away.get(this.want + " " + p.id) === this.asked()) this.state.prompt = null;
    if (!p?.selector) return;
    const shown = this.state.prompt = { ...p };
    if (!nav || p.selector !== "model") return;
    const { prompt, step, pending } = nav, fresh = now - nav.at < MOVE_MS;
    const same = p.q === prompt.q && JSON.stringify(p.options) === JSON.stringify(prompt.options);
    if (same && fresh && step !== "scope" && p.sel !== prompt.sel + step) { shown.sel = nav.goal; return; }
    this.modelNav = null;
    if (pending && fresh && p.q === prompt.q) this.moveModel(shown, pending);
  }

  // What a notice is about: the dialog or panel on show, a connection that isn't there, or nothing of these.
  scene() {
    const s = this.state;
    if (s?.panel) return "panel";
    if (s?.prompt && s.prompt.via !== "message") return "dialog " + s.prompt.id;
    return this.canSend() ? "" : "off";
  }

  get notice() { return this.said?.text ?? null; }

  set notice(text) { this.tell(text); }

  // Says it over the message box until what it is about has gone; "turn": until the agent is done.
  tell(text, about = this.scene()) { this.said = text ? { text, about } : null; }

  settleNotice() {
    const { said } = this;
    if (!said) return;
    if (said.about === "turn") {
      if (!this.state?.working && !this.waiting()) this.said = null;
      return;
    }
    const now = this.scene();
    if (now === said.about) return;
    const free = !said.about || said.about === "ran";
    if (free && (!now || now === "off")) return;
    // Said just before a dialog came: about that one, except where a command's answer is.
    if (free && said.about !== "ran") said.about = now;
    else this.said = null;
  }

  // The person's last message, by its number.
  asked() { return this.entries.findLast((e) => e.k === "user")?.i ?? -1; }

  // A question put away without an answer stays away until the person's next message.
  putAway(p) {
    this.away.set(this.want + " " + p.id, this.asked());
    this.state.prompt = null;
    this.asks.sync();
    this.settleNotice();
  }

  // What the groups at work say of it: ASKS while the agent waits for the person.
  atWork() {
    const s = this.state, p = s?.prompt;
    if (p ? ["question", "approval"].includes(p.kind) && p.via !== "message" : s?.blocked) return ASKS;
    return Boolean(s?.working);
  }

  // What the thread shows besides its rows.
  threadLook() {
    return [this.atWork(), this.waiting(), this.unseen, this.follow, this.loadingEarlier, this.first, this.rev?.key,
      ...this.pending.map((p) => p.at)].join();
  }

  threadStale() { return this.list.stale || this.threadLook() !== this.looked; }

  // One alarm a name, at the time last asked for; null calls it off.
  alarm(name, when, act) {
    if (when === this.alarms[name]) return;
    const { alarms } = this;
    alarms[name] = when;
    if (when === null || when === Infinity) return;
    this.acx?.timer.after(when - Date.now(), () => {
      if (this.closed || this.alarms !== alarms || alarms[name] !== when) return;
      alarms[name] = null;
      act();
    });
  }

  // After each change: a group that ended folds a while later, and the times of those at work
  // are drawn again when one reads differently.
  beat() {
    const { hot } = this.list, working = this.atWork(), now = Date.now();
    const again = () => { this.threadCx?.notify(); this.beat(); };
    const fold = track(this.seen, hot, working, now);
    this.alarm("fold", fold === null ? null : now + fold, again);
    const tick = this.shown ? untilTick(hot, working, now) : null;
    this.alarm("tick", tick === null ? null : now + tick, again);
    const late = () => { this.settlePending(); this.settleNotice(); this.redraw(this.acx); this.beat(); };
    this.alarm("echo", this.pending.length ? Math.min(...this.pending.map((p) => p.until)) : null, late);
    this.alarm("reply", this.sentAt && this.sentAt + REPLY_MS > now ? this.sentAt + REPLY_MS : null, late);
    // A question in the middle of a turn doesn't end it. One the agent never began has no time.
    const { turn, state: s } = this, asks = working === ASKS;
    // The time the person takes is not the turn's: its start moves along with it.
    if (turn && !turn.to && asks) turn.asked ??= now;
    else if (turn?.asked) {
      if (!turn.to) turn.from += now - turn.asked;
      turn.asked = null;
    }
    this.alarm("blocked", turn?.asked && !turn.to && !s.prompt && !s.panel ? turn.asked + BLOCKED_MS : null, () => { turn.to = turn.asked; this.acx?.notify(); this.beat(); });
    if (turn && s?.working) turn.worked = true;
    else if (turn && !turn.to && !s?.blocked && !this.asking() && !this.waiting() && !this.stoppingNow()) {
      turn.to = now;
      if (!turn.worked) this.turn = null;
    }
    this.alarm("turn", this.shown && turn && !turn.to && !asks ? now + 1000 - (now - turn.from) % 1000 : null, () => { this.acx?.notify(); this.beat(); });
  }

  // A new reply is typed out (reveal.js), one at a time: the last of what came, if it is a reply
  // and the thread is at its end on screen. Another coming meanwhile finishes it, and replies
  // that follow closely show whole. One with a diagram, or a long one, shows
  // whole too.
  typeOut(added, bottom) {
    if (!added.length) return;
    const now = Date.now();
    if (this.rev) {
      this.rev = null;
      this.burstUntil = now + BURST_MS;
    } else if (now < this.burstUntil) {
      if (added.some((e) => e.k === "assistant")) this.burstUntil = now + BURST_MS;
    } else {
      const last = added.at(-1);
      if (bottom && this.isShown() && last.k === "assistant" && !last.images?.length && last.t && !last.t.includes("mermaid") && bytes(last.t) <= PIECE) this.reveal("e" + last.i);
    }
  }

  // Draws a step every TICK until the reply is out (typedRow() ends it) or the chat is put away.
  // The reply takes the room it will fill from the start (thread()): nothing moves meanwhile, so
  // scrolling leaves it typing.
  reveal(key) {
    const r = this.rev = { key, start: Date.now() };
    this.acx?.spawn(async (cx) => {
      while (this.rev === r) {
        await sleep(cx, TICK);
        if (this.rev !== r) break;
        // Nothing draws a window that is covered or minimized: whole, then, when it is drawn again.
        if (!this.isShown() || Date.now() - (r.drawn ?? r.start) > STALL_MS) this.rev = null;
        this.threadCx?.notify();
      }
    });
  }

  // Answers the entry's number, or Infinity for one before those loaded.
  upsert(e) {
    const at = e.i - this.first;
    if (at < 0) return Infinity;
    if (at < this.entries.length) this.entries[at] = e;
    else this.entries.push(e);
    if (this.bodies.size) e.tools?.forEach((_x, n) => this.checkBody("e" + e.i + "-tool-" + n));
    return e.i;
  }

  // An opened call that ended since it was read has more to show.
  checkBody(key) {
    const body = this.bodies.get(key), [, i, n] = /^e(\d+)-tool-(\d+)$/.exec(key).map(Number);
    const tool = this.entries[i - this.first]?.tools?.[n];
    if (!body || !tool || body.s === tool.s) return;
    if (this.open.has(key)) this.fetchBody(key, i, n);
    else this.bodies.delete(key);
  }

  // What an opened call was given and gave: the entries leave it out.
  fetchBody(key, i, n) {
    const { list, bodies } = this, s = this.entries[i - this.first]?.tools?.[n]?.s;
    return this.chatd.call("tool", { terminal: this.want, i, n }).then((r) => {
      bodies.set(key, r.error ? { s, error: r.error } : { s, d: r.d, o: r.o, images: r.images });
      list.again(key);
      // It ended while this was on its way.
      if (list === this.list) this.checkBody(key);
      if (list === this.list) this.threadCx?.notify();
      return bodies.get(key);
    });
  }

  // A message sent here shows at once (pending) until the agent's session has it. That entry
  // takes the pending row's measured height, so the message doesn't blink while it is measured.
  settlePending() {
    if (!this.pending.length) return;
    const recent = this.entries.slice(-12).filter((e) => e.k === "user");
    const now = Date.now();
    this.pending = this.pending.filter((p) => {
      // A repeated message needs a new echo.
      const at = recent.findIndex((x) => {
        if (x.i < p.first && p.session === this.state?.session) return false;
        const echo = (x.t ?? "").trim(), sent = p.text.trim();
        return echo === sent || (p.after && echo.endsWith(sent));
      });
      // Behind a turn at work it still waits.
      if (this.state?.working) p.until = Math.max(p.until, now + ECHO_MS);
      if (at < 0) return now < p.until;
      const [e] = recent.splice(at, 1);
      if (this.top === "p" + p.at) this.top = "e" + e.i;
      if (p.previews?.length && !e.images?.length) e.previews = p.previews;
      if (e.t !== p.text || e.images?.length || e.previews?.length) return false;
      const { heights } = this.list, m = heights.get("p" + p.at);
      const row = this.entryRow(e, theme());
      if (m && !heights.has(row.key)) heights.set(row.key, { ...m, sig: row.sig, row });
      return false;
    });
  }

  // slack: how much the viewport just shrank, so "at the end" means as the user last saw it.
  atBottom(slack = 0) {
    try {
      const o = this.scroll.offset(), v = this.scroll.viewport_size(), c = this.scroll.content_size();
      return c.height <= v.height + 1 || o.y + v.height + slack >= c.height - 40;
    } catch { return true; }
  }

  // Scrolling moves the list, not this view: draw again when the way back to the end comes or
  // goes. The list may move after the event, so look again a moment later too.
  checkScroll(cx) {
    if (this.atBottom() !== this.wasBottom) cx.notify();
    if (this.scrollAgain) return;
    this.scrollAgain = true;
    cx.timer.after(40, (acx) => {
      this.scrollAgain = false;
      if (this.atBottom() !== this.wasBottom) acx.notify();
    });
  }

  // ---- what to show ----

  target() {
    if (this.bound) return this.pane()?.terminal ?? null;
    const f = focused();
    const here = panes().filter((p) => chattable(p) && (!f || p.tab === f.tab));
    const chosen = shared("yuzora-chat.terminal");
    if (here.some((p) => p.terminal === chosen)) return chosen;
    // Its agent exited (the terminal is back at the shell): still that terminal, so the view
    // says the session ended rather than that there is no agent.
    if (this.had?.has(chosen) && panes().some((p) => p.terminal === chosen && (!f || p.tab === f.tab))) return chosen;
    const faces = chatFaces();
    return (here.find((p) => faces.includes(p.terminal)) ?? here.find((p) => p.focused) ?? here[0])?.terminal ?? null;
  }

  isShown() {
    if (this.bound) {
      const p = this.pane(), { focused: f, faces } = this.host ?? { focused: focused(), faces: chatFaces() };
      return Boolean(p?.terminal && p.tab === f?.tab && !(p.focused && f.shown) &&
        faces.includes(p.terminal) && !this.allPanes().some((x) => x.tab === p.tab && x.zoomed && x.pane !== p.pane));
    }
    return chatShown();
  }

  setShown(on) {
    if (this.shown === on) return;
    if (!on) this.modelNav = this.gesture = null;
    this.shown = on;
    this.poke();
  }

  // Each read copies every pane into the script: a render reads them once (render()).
  allPanes() { return this.host?.panes ?? panes(); }

  pane() {
    const all = this.allPanes();
    if (this.bound) return all.find((x) => x.pane === this.bound.pane && x.terminal === this.bound.terminal) ?? null;
    return all.find((x) => x.terminal === this.want) ?? null;
  }

  agentName() {
    return this.pane()?.program?.name ?? "Agent";
  }

  toTerminal() {
    this.hovered = false;
    const p = this.pane();
    if (p?.terminal) this.giveBack(p.terminal);
    if (p?.terminal) setChatFace(p.terminal, false);
    this.setShown(false);
    if (!this.bound) run("layout.select", { stack: "view", child: "main" });
    if (p) run("pane.focus", { pane: p.pane });
  }

  // From a key bound to "yuzora-chat.chat": the focused agent's chat.
  toChat() {
    const f = focused();
    const p = this.bound ? this.pane() : panes().find((x) => x.pane === f?.pane);
    if (!p || !chattable(p)) return;
    setChatFace(p.terminal, true);
    if (this.bound) {
      this.hovered = false;
      this.takeDraft = true;
      run("pane.focus", { pane: p.pane });
      return;
    }
    setShared("yuzora-chat.terminal", p.terminal);
    setShared("yuzora-chat.take", { terminal: p.terminal, at: Date.now() });
    run("layout.select", { stack: "view", child: "chat" });
    this.input.focus();
  }

  // ---- the agent's own input box ----

  // Back to the terminal: what is typed here goes to the agent's input box, after what it holds
  // ([Image #1]), as what was typed there comes here (adopt). Pasted as a person's paste goes,
  // without Enter, in pieces an agent doesn't fold (pasteParts). When the box stays empty after
  // the first, or can't be read, it didn't go (run() doesn't say): the text comes back here, as
  // what a piece that fails leaves unsent does.
  giveBack(t) {
    const text = this.input.value().replace(/\r\n?/g, "\n");
    if (!text.trim()) return;
    // A panel (/config) or a menu has the screen: a paste would go into it. The text stays here.
    if (!this.canSend() || this.covered() || this.state?.prompt || this.files().length || this.staging || this.taking) return;
    const parts = this.acx ? pasteParts(text) : [text];
    try {
      run("terminal.send_text", { text: parts[0], terminal: t });
    } catch {
      return;
    }
    this.input.set_value("");
    this.drafts.set(t, "");
    this.menu = null;
    this.step = null;
    if (!this.acx) return;
    this.giving = t;
    this.acx.spawn(async (cx) => {
      let sent = 1;
      try {
        let d = null;
        for (let waited = 0; waited < 1600; waited += PART_MS) {
          await sleep(cx, PART_MS);
          d = await readDraft(t, cx);
          if (d?.text.trim()) break;
        }
        // No input box to read: a panel or a menu that opened meanwhile took the paste.
        if (!d?.text.trim()) return this.handBack(t, text, NOT_THERE);
        for (const p of parts.slice(1)) {
          if (sent > 1) await sleep(cx, PART_MS);
          run("terminal.send_text", { text: p, terminal: t });
          sent++;
        }
        // The last shows before the chat may read the box again (adopt()).
        if (parts.length > 1) await sleep(cx, 300);
      } catch {
        this.handBack(t, parts.slice(sent).join(""), NOT_THERE);
      } finally {
        if (this.giving === t) this.giving = null;
        cx.notify();
      }
    });
  }

  adoptSoon(t) {
    this.adoptFor = t;
    this.acx?.spawn(async (cx) => this.adopt(cx));
  }

  // The chat takes over from the terminal: what was typed in the agent's input box there comes
  // to the composer, and leaves the box. Left there, it would go in ahead of the next message,
  // unseen, and herdr-core holds a message back while a person's draft waits (up to a minute
  // after their last key). Text with something pasted in it ([Image #1]) stays: the paste
  // lives in the agent, and shows over the composer instead.
  async adopt(cx) {
    const t = this.adoptFor;
    // Not this.adopting: render() holds that while the chat takes a terminal's face.
    if (!t || this.taking) return;
    this.adoptFor = null;
    this.taking = true;
    try {
      // After swap() has put this terminal's chat draft in the composer, and giveBack() has
      // pasted all of it there.
      await sleep(cx, 0);
      for (let i = 0; this.giving === t && i < 100; i++) await sleep(cx, 50);
      for (let i = 0; this.want === t && !this.canSend() && i < 60; i++) await sleep(cx, 50);
      if (this.want !== t || !this.canSend() || this.state.prompt || this.state.panel) return;
      const editor = await this.chatd.call("attachments", { terminal: t });
      if (editor.error || this.want !== t || !this.canSend()) return;
      for (const file of this.files()) if (file.placed > editor.count) delete file.placed;
      const d = await readDraft(t, cx);
      if (this.want !== t || !this.canSend() || this.state.prompt || this.state.panel) return;
      if (editor.count > 0 && !hasAttachment(d?.text)) {
        return this.holdImages(t, editor.count, d?.text);
      }
      // Part of it out of sight (a box taller than it shows), or the cursor short of its end (the
      // keys that empty the box clear what is before the cursor): it stays there too, not cut in two.
      if (!d?.text || d.partial || !d.atEnd || hasAttachment(d.text)) return this.setHeld(t, d?.text ?? "");
      const typed = this.input.value();
      const joined = !typed.trim() ? d.text : typed.replace(/\s+$/, "") + (/\n/.test(typed + d.text) ? "\n" : " ") + d.text;
      this.menuClosed = joined;
      this.menu = null;
      this.input.set_value(joined);
      this.input.set_selected_range({ start: joined.length, end: joined.length });
      this.drafts.set(t, joined);
      this.setHeld(t, "");
      this.typeInto(t, clearKeys(d.text));
      // An agent that didn't take those keys still has the text: it goes back there, not twice.
      await sleep(cx, 300);
      const left = await readDraft(t, cx);
      if (left?.text && this.want === t) {
        if (this.input.value() === joined) {
          this.menuClosed = typed;
          this.input.set_value(typed);
          this.input.set_selected_range({ start: typed.length, end: typed.length });
          this.drafts.set(t, typed);
        }
        this.setHeld(t, left.text);
      } else this.flash("Brought over what you typed in the terminal");
    } finally {
      this.taking = false;
      cx.notify();
      if (this.adoptFor) cx.spawn(async (cx) => this.adopt(cx));
    }
  }

  setHeld(t, text) {
    this.held = text ? { terminal: t, text } : null;
  }

  // agy shows a count above the editor instead of a token in the text.
  holdImages(t, count, text) {
    const labels = Array.from({ length: count }, (_, i) => "[Image #" + (i + 1) + "]");
    this.setHeld(t, [...labels, text].filter(Boolean).join(" "));
  }

  heldText() {
    return this.held?.terminal === this.want ? this.held.text : "";
  }

  // Keys to the terminal's input box, as the person's (by address: whichever terminal the
  // sidecar watches right now). Keys in keys.json's names.
  typeInto(t, keys) {
    if (t !== this.want || !this.canSend() || this.state.prompt || this.covered()) return;
    for (const k of keys) {
      try { run("terminal.send_key", { keys: k, terminal: t }); } catch { return; }
    }
  }

  // An image pasted here goes to the agent as its paste-image key in its terminal sends it: the
  // agent reads the clipboard itself and puts the image in its input box, shown over the
  // composer until the next message takes it along.
  pasteImage() {
    const t = this.want;
    if (!t || !this.canSend()) { this.notice = this.notReady(); return; }
    if (this.staging || this.pasting || this.state.prompt || this.state.panel) {
      this.notice = "Finish the current input before pasting an image.";
      return;
    }
    if (t.includes("/")) {
      this.notice = this.agentName() + " runs on another machine and reads its clipboard there: paste the image in its terminal.";
      return;
    }
    this.notice = null;
    this.pasting = Date.now();
    this.acx?.spawn(async (cx) => {
      // What the input held before (an image pasted earlier): the new one adds to it.
      const before = (await readDraft(t, cx))?.text;
      if (this.want !== t || !this.canSend() || this.state.prompt || this.state.panel) {
        this.pasting = 0;
        cx.notify();
        return;
      }
      const agy = this.state.agent === "agy";
      const had = agy ? (await this.chatd.call("attachments", { terminal: t })).count : attachments(before);
      if (this.want !== t || !this.canSend() || !Number.isInteger(had)) {
        this.pasting = 0;
        cx.notify();
        return;
      }
      this.typeInto(t, [this.imageKey()]);
      let waited = 0;
      let got = false;
      let path = null;
      for (const at of PASTE_LOOKS) {
        await sleep(cx, at - waited);
        waited = at;
        if (this.want !== t) break;
        const d = await readDraft(t, cx);
        if (agy) {
          const { count } = await this.chatd.call("attachments", { terminal: t });
          if (this.want !== t || !this.canSend()) break;
          if (count > had) { this.holdImages(t, count, d?.text); got = true; break; }
          continue;
        }
        // pi types the image's path: text, which comes here when that is all its box holds.
        const typed = d && piImages(d.text) > piImages(before);
        if (typed && before === "") path = d.text;
        else if (d) this.setHeld(t, d.text);
        cx.notify();
        if (typed || (d && attachments(d.text) > had)) { got = true; break; }
      }
      this.pasting = 0;
      if (path && this.want === t) await this.takePath(t, path, cx);
      else if (this.want === t && !got) this.notice = this.agentName() + " found no image on the clipboard.";
      cx.notify();
    });
  }

  // The path pi typed for an image: into the composer where the caret is, out of pi's box (as
  // adopt() takes what was typed there). If pi keeps it, it stays there and shows over the composer.
  async takePath(t, path, cx) {
    const v = this.input.value();
    const r = this.input.selected_range();
    const pre = v.slice(0, r.start), post = v.slice(r.end);
    const ins = (pre && !/\s$/.test(pre) ? " " : "") + path + (post && !/^\s/.test(post) ? " " : "");
    const next = pre + ins + post;
    this.menuClosed = next;
    this.input.set_value(next);
    this.input.set_selected_range({ start: (pre + ins).length, end: (pre + ins).length });
    this.drafts.set(t, next);
    this.setHeld(t, "");
    this.typeInto(t, clearKeys(path));
    await sleep(cx, 300);
    const left = await readDraft(t, cx);
    if (left?.text && this.want === t) {
      if (this.input.value() === next) {
        this.menuClosed = v;
        this.input.set_value(v);
        this.input.set_selected_range(r);
        this.drafts.set(t, v);
      }
      this.setHeld(t, left.text);
    }
  }

  panelFirst() { this.notice = this.panelNotice(); }

  panelNotice() { return "Close what " + this.agentName() + " shows first, or answer it above."; }

  // Claude Code on Windows reads the clipboard's image on Alt+V (Ctrl+V there pastes text only).
  imageKey() {
    return this.state?.agent === "claude" && window()?.platform === "windows" ? "alt-v" : "ctrl-v";
  }

  // The ✕ on what the agent's input holds: emptied there.
  dropHeld() {
    const t = this.want;
    const text = this.heldText();
    if (!t || !text || this.staging) return;
    if (this.state?.agent === "agy" && /\[Image #\d+\]/i.test(text)) {
      this.toTerminal();
      return;
    }
    this.typeInto(t, clearKeys(text));
    this.setHeld(t, "");
    this.acx?.spawn(async (cx) => {
      // What the keys didn't reach (out of sight in a box taller than it showed, or after the
      // cursor) comes into reach, and goes a round later.
      let d = null;
      for (let i = 0; i < 8; i++) {
        await sleep(cx, 400);
        d = await readDraft(t, cx);
        if (this.want !== t || !d?.text) break;
        this.typeInto(t, clearKeys(d.text));
      }
      if (this.want === t && d) this.setHeld(t, d.text);
      cx.notify();
    });
  }

  // ---- composer ----

  updateMenu() {
    this.lookUp();
    if (this.menu) this.menu.text = this.input.value();
  }

  lookUp() {
    // A dialog is on show where the menu would be, and what is typed is its answer.
    if (this.state?.prompt || this.state?.panel) { this.menu = null; return; }
    const v = this.input.value();
    if (this.menuClosed !== null && this.menuClosed === v) return;
    this.menuClosed = null;
    const cur = this.input.selected_range().start;
    const pre = v.slice(0, cur);
    const skill = this.state?.agent === "codex" && this.canSend() && skillAt(v, cur);
    if (skill) {
      const prior = this.menu;
      if (prior?.kind === "skill" && prior.start === skill.start) {
        Object.assign(prior, skill, { sel: 0 });
        if (prior.skills) prior.items = skillChoices(prior.skills, skill.query);
        return;
      }
      const menu = { kind: "skill", ...skill, items: [], sel: 0, old: true };
      const epoch = this.epoch;
      this.menu = menu;
      this.chatd.call("skills", { terminal: this.want }).then((r) => {
        if (this.menu !== menu || this.epoch !== epoch || this.state?.agent !== "codex") return;
        menu.old = false;
        menu.skills = r.items ?? [];
        menu.items = skillChoices(menu.skills, menu.query);
        this.acx?.notify();
      });
      return;
    }
    const slash = /^\/([^\s]*)$/.exec(pre);
    if (slash && this.cmds) {
      const q = slash[1].toLowerCase();
      const rank = (c) => (c.name.startsWith(q) ? 0 : c.name.includes(q) ? 1 : (c.desc ?? "").toLowerCase().includes(q) ? 2 : -1);
      const items = this.cmds.map((c) => [rank(c), c]).filter(([r]) => r >= 0).sort((a, b) => a[0] - b[0]).slice(0, 60)
        .map(([, c]) => ({ label: "/" + c.name, desc: c.desc, hint: c.hint, kind: c.kind, insert: "/" + c.name + " " }));
      this.menu = items.length ? { kind: "slash", start: 0, end: cur, items, sel: 0 } : null;
      return;
    }
    const at = /(^|\s)@([^\s@]*)$/.exec(pre);
    if (at && this.canSend()) {
      const q = at[2], { items = [], loading } = this.menu?.kind === "at" ? this.menu : {};
      // The last list stays on show, and nothing is picked from it, until the one for this comes.
      this.menu = { kind: "at", q, start: cur - q.length - 1, end: cur, items, sel: 0, old: true, loading };
      return this.askFiles(this.filesAt + FILES_MS - Date.now());
    }
    this.menu = null;
  }

  // The files for the "@…" there is by then: one request at a time is due.
  askFiles(wait) {
    if (this.filesDue) return;
    const ask = () => {
      const { menu } = this;
      this.filesDue = false;
      if (menu?.kind !== "at") return;
      this.filesAt = Date.now();
      this.chatd.call("files", { q: menu.q }).then((r) => {
        if (menu !== this.menu || r.stale) return;
        menu.loading = Boolean(r.loading);
        if (r.loading) this.askFiles(FILES_AGAIN_MS);
        else Object.assign(menu, { old: false, sel: 0, items: (r.items ?? []).map((p) => ({ label: p, kind: p.endsWith("/") ? "dir" : "file", insert: "@" + p + (p.endsWith("/") ? "" : " ") })) });
        this.acx?.notify();
      });
    };
    if (wait <= 0 || !this.acx) return ask();
    this.filesDue = true;
    sleep(this.acx, wait).then(ask);
  }

  menuMove(d) {
    const m = this.menu;
    if (!m?.items.length) return;
    m.sel = (m.sel + d + m.items.length) % m.items.length;
    m.moved = true;
  }

  pick(item) {
    const m = this.menu;
    if (!m || !item || m.old || !m.items.includes(item)) return;
    const v = this.input.value();
    const end = m.end + (m.kind === "skill" && v[m.end] === " " ? 1 : 0);
    this.input.set_value(v.slice(0, m.start) + item.insert + v.slice(end));
    const pos = m.start + item.insert.length;
    this.input.set_selected_range({ start: pos, end: pos });
    this.menu = null;
    this.updateMenu();
  }

  closeMenu() {
    this.menu = null;
    this.menuClosed = this.input.value();
  }

  insert(text) {
    const r = this.input.selected_range();
    const v = this.input.value();
    const lead = text === "@" && r.start > 0 && !/\s/.test(v[r.start - 1]) ? " " : "";
    this.input.set_value(v.slice(0, r.start) + lead + text + v.slice(r.end));
    const pos = r.start + lead.length + text.length;
    this.input.set_selected_range({ start: pos, end: pos });
    this.input.focus();
    this.updateMenu();
  }

  // Enter sends the text as it reads. A "\" before Enter makes a new line, as Shift+Enter does. A list on show takes it.
  submit(cx) {
    const v = this.input.value(), { start, end } = this.input.selected_range(), menu = openMenu(this);
    if (menu && (menu.old || menu.items.length)) {
      if (!this.runsTyped(v)) {
        this.pick(menu.items[menu.sel]);
        return cx.notify();
      }
      this.closeMenu();
    } else this.menu = null;
    if (start === end && v[start - 1] === "\\") {
      this.input.set_selected_range({ start: start - 1, end });
      this.input.replace("\n");
      return cx.notify();
    }
    const { panel } = this.state ?? {}, p = panel ? null : this.state?.prompt, { gate } = this.asks, empty = !v.trim();
    if (["model", "effort"].includes(p?.kind) && empty) {
      if (p.sel != null && gate.open(p.id)) this.answer(p.sel, p);
    } else if (p && !this.asMessage(p)) this.answerTyped(v);
    else if (panel && empty && !this.files().length) {
      if (!enters(panel)) this.panelFirst();
      else if (this.field.up()) this.field.press("enter");
    } else this.sendTyped();
    this.redraw(cx);
  }

  // Enter in the list of commands runs what is typed when that is a whole command, or one the list
  // doesn't have; it completes the start of the highlighted one, or takes the one moved to.
  runsTyped(text) {
    const m = this.menu, typed = text.trim().toLowerCase(), label = m.items[m.sel]?.label.toLowerCase();
    if (m.kind !== "slash" || typed.length < 2 || (m.moved && label !== typed)) return false;
    return m.items.some((it) => it.label.toLowerCase() === typed) || !label?.startsWith(typed);
  }

  files() { return this.uploads.get(this.want) ?? []; }

  attach(paths, cx) {
    const terminal = this.want;
    if (!terminal || this.staging) return;
    cx.spawn(async (cx) => {
      try {
        const picked = paths ?? await pickFiles({ prompt: "Attach", multiple: true });
        if (terminal !== this.want || !picked?.length) return;
        this.uploads.set(terminal, addFiles(this.files(), picked));
        this.notice = null;
      } catch (e) {
        if (terminal === this.want) this.notice = String(e?.message ?? e);
      }
      cx.notify();
    });
  }

  removeFile(file) {
    if (this.staging) return;
    if (file.placed) {
      this.notice = "The agent already has this attachment. Check its input in Terminal.";
      this.toTerminal();
      return;
    }
    this.uploads.set(this.want, this.files().filter((f) => f !== file));
  }

  toggleContent(file, cx) {
    if (this.staging) return;
    if (file.text !== undefined) { delete file.text; cx.notify(); return; }
    cx.spawn(async (cx) => {
      try {
        const content = await readTextFile(file.path);
        if (!this.files().includes(file)) return;
        file.text = fileContent(content);
        this.notice = null;
      } catch (e) {
        if (this.files().includes(file)) this.notice = String(e?.message ?? e);
      }
      cx.notify();
    });
  }

  // The CLI treats a path pasted on its own as an image. A path in the
  // middle of a prompt would be ordinary text. Confirm each paste and
  // recheck the original draft before submitting anything.
  async stageImages(files, images, cx) {
    const terminal = this.want, epoch = this.epoch, { agent } = this.state;
    // The text in the agent's box now, out of the composer: what is typed there from then on is the next message's.
    let moved = null;
    const check = () => {
      if (this.epoch === epoch && this.canSend() && !this.state.panel && !this.asking() && (files.length ? this.files() === files : !this.files().length)) return;
      throw Error("Nothing was sent: the agent or the attachments changed meanwhile.");
    };
    const count = async () => {
      const result = await this.chatd.call("attachments", { terminal });
      if (result.error || !Number.isInteger(result.count)) throw Error(result.error || NOT_READY);
      return result.count;
    };
    try {
      let n = await count();
      for (const file of images) {
        if (file.placed && file.placed <= n) continue;
        check();
        run("terminal.send_text", { terminal, text: file.path });
        let observed = n;
        for (const delay of [120, 180, 300, 500, 900]) {
          await sleep(cx, delay);
          if (epoch !== this.epoch) return;
          observed = await count();
          if (observed !== n) break;
        }
        if (observed !== n + 1) throw Error("Image not confirmed. Check the agent’s input in Terminal before retrying.");
        file.placed = ++n;
      }
      check();
      if (!n) throw Error("The image is no longer attached. Check the agent’s input in Terminal.");
      // hc treats a path pasted by the window as an unfinished human draft.
      // Put the text beside the image and verify its echo before asking the
      // service to submit this editor, instead of queueing a second paste.
      const before = (await readDraft(terminal, cx))?.text ?? "";
      check();
      const draft = this.draft(), text = this.message(draft, files, images, agent);
      const normalize = (s) => s.replace(/\s+/g, ""), ends = (s) => normalize(before).endsWith(normalize(s));
      const { left } = this;
      if (left?.terminal === terminal && left.text !== text && ends(left.text)) throw Error("The agent's input still holds the text you tried before. Send or clear it in Terminal.");
      if (text) {
        this.input.set_value("");
        moved = { draft, text };
        if (!ends(text)) {
          run("terminal.send_text", { terminal, text });
          let echoed = false;
          for (const delay of [150, 240, 420, 700]) {
            await sleep(cx, delay);
            check();
            const after = (await readDraft(terminal, cx))?.text ?? "";
            if (normalize(after).endsWith(normalize(text)) || attachments(after) > attachments(before)) {
              echoed = true;
              break;
            }
          }
          if (!echoed) throw Error("Check the pasted message in Terminal. Nothing was submitted.");
        }
      }
      check();
      moved = this.left = null;
      this.uploads.delete(terminal);
      this.menu = null;
      this.send(text, draft, files, n);
    } catch (e) {
      const why = String(e?.message ?? e);
      if (moved) this.left = { terminal, text: moved.text };
      if (moved?.draft) this.handBack(terminal, moved.draft, why);
      else if (terminal === this.want) this.notice = why;
    } finally {
      this.staging = false;
      this.redraw(cx);
    }
  }

  // Model commands use their own request, leaving the composer's draft untouched.
  configure(text) {
    const terminal = this.want;
    if (!this.canSend()) { this.notice = this.notReady(); return; }
    if (this.state.panel || this.state.prompt) { this.notice = "Close what " + this.agentName() + " shows first."; return; }
    if (this.waiting()) return this.tell("Wait until " + this.agentName() + " is done.", "turn");
    if (this.heldText()) { this.notice = "Send or remove what is in " + this.agentName() + "'s own input first."; return; }
    this.notice = null;
    const epoch = this.epoch, command = this.command = { total: this.state.total };
    const reply = this.chatd.call("send", { terminal, text }).then((r) => this.known(r, terminal));
    this.printed(text, command, reply);
    reply.then((r) => {
      // The command itself was not typed here.
      if (r.back && r.back.trim() !== text) this.handBack(terminal, r.back.replace(text, "").trim());
      if (this.epoch !== epoch) return;
      if (r.error) this.notice = this.refusal(r);
      this.acx?.notify();
    });
  }

  // What the composer shows of the text in it, or null where a key may change anything: with a
  // list, a question or a panel on show. whole() keeps the one it drew.
  typingLook(text) {
    if (this.menu || this.picker.open || this.state?.prompt || this.state?.panel) return null;
    return [Boolean(text), Boolean(text.trim()), Boolean(this.step)].join();
  }

  // The words in the empty message box.
  hint() {
    if (this.input.value()) return "";
    const p = this.state?.panel ? null : this.asks.shown();
    if (p?.via === "message") return "Answer: " + (p.header || askLine(p.q) || "the question");
    return this.state?.working && !this.asking() ? "Working… Esc to stop, or keep typing" : "Ask anything. Type @ to add context";
  }

  notReady() {
    if (this.state?.ended) return "The agent has ended. Start one in the terminal: your message is kept.";
    return this.starting() ? this.agentName() + " isn't ready yet. Your message goes as soon as it is." : NOT_READY;
  }

  // An agent runs here, and the chat is about to have its session.
  starting() {
    return Boolean(this.want) && this.conn !== "error" && AGENTS.has(this.program()) && !this.state?.ended && this.isShown() &&
      (!this.bound || this.bound.terminal === this.want) && (this.watching !== this.want || this.state?.agent !== this.program());
  }

  // What Enter was pressed for before the agent could take it goes now, if it still reads the same.
  catchUp() {
    const { later } = this;
    if (later === null || !this.canSend()) return;
    this.later = null;
    if (this.input.value() !== later) return;
    if (this.state.panel) this.panelFirst();
    else if (this.state.prompt) this.notice = this.questionNotice();
    else this.sendTyped();
    this.acx?.notify();
  }

  // Whether the agent waits for an answer here. A question asked in the conversation holds nothing up.
  asking() { return Boolean(this.state?.prompt) && this.state.prompt.via !== "message"; }

  // An answer that takes files or pictures along is a message like any other, and a command is a command.
  asMessage(p) {
    return p.via === "message" && (this.files().length > 0 || Boolean(this.heldText()) || Boolean(COMMAND[this.state.agent]?.test(this.draft())));
  }

  draft() { return this.input.value().replace(/\r\n?/g, "\n").trim(); }

  message(draft, files, images, agent) {
    return files.length ? messageWithFiles(draft, files.filter((f) => !images.includes(f)), this.want.includes("/"), agent) : draft;
  }

  sendTyped() {
    if (this.staging || this.pasting) return;
    const draft = this.draft(), files = this.files();
    if (!this.canSend()) {
      this.notice = this.notReady();
      this.later = this.starting() ? this.input.value() : null;
      return;
    }
    if (this.state.panel) return this.panelFirst();
    if (this.state.prompt && !this.asMessage(this.state.prompt)) return this.answerTyped(this.input.value());
    const remote = this.want.includes("/");
    const attached = !remote && /\[Image #\d+\]/i.test(this.heldText());
    if (!draft && !files.length && !attached) {
      if (this.heldText()) {
        this.keys(["enter"]);
        this.setHeld(this.want, "");
        this.sentAt = Date.now();
        this.follow = true;
      }
      return;
    }
    const agent = this.state.agent;
    if (OPENS_EDITOR[agent]?.test(draft)) {
      this.notice = draft.split(/\s/)[0] + " opens an editor in the terminal. Run it there.";
      return;
    }
    const images = remote ? [] : files.filter((f) => pastedImage(f, agent));
    let text;
    try {
      text = this.message(draft, files, images, agent);
    } catch (e) {
      this.notice = e.message;
      return;
    }
    if (images.length || attached) {
      if (this.waiting()) return this.tell("Wait for the current turn to finish before attaching images.", "turn");
      this.staging = true;
      this.acx.spawn(async (cx) => this.stageImages(files, images, cx));
      return;
    }
    this.submitDraft(text, draft, files, 0);
  }

  // What is typed answers the dialog. It comes back when the CLI doesn't have it (asks.given: what it was given).
  answerTyped(text) {
    const { asks } = this, { id } = this.state.prompt;
    if (!this.canSend()) { this.notice = this.notReady(); return; }
    asks.enter(text);
    if (!text.trim() || this.input.value()) return;
    asks.line.then(() => {
      if (asks.id !== id || !asks.error || asks.given !== null) return;
      if (this.input.value()) this.bringBack(text, asks.error);
      else this.input.set_value(text);
      this.acx?.notify();
    });
  }

  // What went to the agent from here can be back in its own input box: a message queued behind a
  // turn that was stopped, the answer to a question that was cancelled. It comes here instead.
  takeBack() {
    const t = this.want;
    this.chatd.call("back", { terminal: t }).then((r) => this.handBack(t, r.text));
  }

  // Text that didn't go, to the message box of the terminal it was for.
  handBack(t, text, why = this.agentName() + " gave this back. It wasn't sent.") {
    if (!text) return;
    if (t === this.want) {
      // It isn't on its way any more.
      const back = "\n" + text.trim() + "\n", on = this.pending.filter((p) => !back.includes("\n" + p.text.trim() + "\n"));
      if (on.length < this.pending.length && !on.length) this.sentAt = 0;
      this.pending = on;
    }
    if (t === this.want && this.inputFor === t) return this.bringBack(text, why);
    const had = this.drafts.get(t);
    this.drafts.set(t, had?.trim() ? had + "\n" + text : text);
  }

  // Under what is being written. Written for something else, it is no answer to a question on show (Asks.enter()).
  bringBack(text, why) {
    const now = this.input.value().trim();
    const back = now ? now + "\n" + text : text;
    this.input.set_value(back);
    this.input.set_selected_range({ start: back.length, end: back.length });
    this.asks.draft = back.trim();
    this.notice = why;
    this.acx?.notify();
  }

  submitDraft(text, draft, files, images) {
    this.input.set_value("");
    this.uploads.delete(this.want);
    this.menu = null;
    this.send(text, draft, files, images);
  }

  // The agent Herdr says the pane runs.
  program() {
    const key = this.pane()?.program?.key;
    return key === "antigravity" ? "agy" : key;
  }

  canSend() {
    return !this.closed && this.conn === "ready" && this.chatd.alive && Boolean(this.want) &&
      this.inputFor === this.want && this.watching === this.want &&
      this.state?.terminal === this.want && AGENTS.has(this.state.agent) && !this.state.ended &&
      this.program() === this.state.agent &&
      (!this.bound || (this.bound.terminal === this.want && this.isShown()));
  }

  // Up and Down in an empty composer, or while walking: the messages sent to this terminal,
  // newest first; past the newest, what was being written.
  recall(d) {
    const list = this.history.get(this.want) ?? [];
    if (!list.length || (!this.step && d > 0)) return;
    const s = this.step ?? { i: list.length, draft: this.input.value() };
    const i = Math.max(0, Math.min(list.length, s.i + d));
    if (i === s.i) return;
    const text = i === list.length ? s.draft : list[i];
    this.step = i === list.length ? null : { ...s, i, text };
    // No menu for a recalled "/command".
    this.menuClosed = text;
    this.menu = null;
    this.input.set_value(text);
    this.input.set_selected_range({ start: text.length, end: text.length });
  }

  remember(text) {
    if (!this.want) return;
    const list = this.history.get(this.want) ?? [];
    if (list.at(-1) !== text) list.push(text);
    while (list.length > HISTORY) list.shift();
    this.history.set(this.want, list);
    this.step = null;
  }

  // Esc: what is open here first, then the agent's question or panel, then a turn in progress.
  escape() {
    const s = this.state, p = s?.panel ? null : s?.prompt;
    if (this.picker.open) return this.picker.close();
    if (this.meterOpen) { this.meterOpen = false; return; }
    if (openMenu(this)) return this.closeMenu();
    if (this.later !== null) { this.later = this.notice = null; return; }
    // What is written stays.
    if (s?.panel || ["model", "effort"].includes(p?.kind)) return this.keys(["esc"]);
    if (p) return this.asks.cancel();
    if (s?.working || this.waiting()) this.stop();
  }

  // Stop: Esc in the agent. The thread stops waiting at once, and again if the agent didn't get it.
  stop() {
    // A second Esc behind the first opens Rewind in Claude Code and agy.
    if (!this.canSend() || this.stoppingNow()) return;
    const held = [...this.holds].filter((h) => h.terminal === this.want);
    for (const h of held) h.stop({ error: STOPPED });
    // They were all there was to stop.
    if (held.length && !this.state.working && this.pending.every((p) => held.includes(p.hold))) return;
    const at = this.stopping = Date.now(), { epoch } = this;
    this.notice = null;
    this.keys(["esc"]).then((went) => {
      if (this.epoch !== epoch) return;
      if (went) {
        this.takeBack();
        if (this.sentAt <= at) this.sentAt = 0;
        this.pending = this.pending.filter((p) => p.at > at || p.terminal !== this.want);
        if (this.turn) this.turn.to ??= at;
      } else if (this.stopping === at) this.stopping = 0;
      if (this.acx) this.redraw(this.acx);
      this.beat();
    });
    this.acx?.spawn(async (cx) => { await sleep(cx, STOP_MS + 50); this.redraw(cx); });
  }

  stoppingNow() {
    return Date.now() - this.stopping < STOP_MS;
  }

  // A short note above the composer that goes by itself ("Copied").
  flash(text) {
    const at = Date.now();
    this.toast = { text, at };
    this.acx?.spawn(async (cx) => {
      await sleep(cx, 1500);
      if (this.toast?.at === at) { this.toast = null; cx.notify(); }
    });
  }

  // Right-click on a row: its text to the clipboard.
  copyRow(key, cx) {
    const copy = (text, cx) => {
      if (!text) return;
      cx.write_to_clipboard(text);
      this.flash("Copied to the clipboard");
      this.acx?.notify();
    };
    const seg = this.list.segOf(key);
    if (!seg) return copy(this.pending.find((p) => "p" + p.at === key)?.text, cx);
    if (seg.kind === "entry") return copy(seg.e.t, cx);
    const line = (x) => [[verb(x, x.s === "run"), x.detail].filter(Boolean).join(" "), x.result].filter(Boolean).join("\n");
    const [entry, part, n] = key.split("-");
    if (!part) return copy(seg.parts.map((e) => e.k === "tools" ? e.tools.map(line).join("\n\n") : e.t).filter(Boolean).join("\n\n"), cx);
    const e = seg.parts.find((x) => "e" + x.i === entry);
    if (part !== "tool") return copy(e.t, cx);
    const whole = (body) => [line(e.tools[n]), body?.d, body?.o].filter(Boolean).join("\n");
    const body = this.bodies.get(key);
    if ((body && !body.error) || !this.acx) return copy(whole(body), cx);
    this.acx.spawn(async (cx) => copy(whole(await this.fetchBody(key, e.i, Number(n))), cx));
  }

  reusePrompt(reply) {
    if (!this.canSend() || this.entries.at(-1) !== reply) return;
    if (this.input.value() || this.files().length || this.heldText()) return this.flash("Finish your draft first");
    const user = this.entries.findLast((e) => e.k === "user");
    const text = user?.t?.replace(/^(?:\[Image #\d+\]\s*)+/i, "");
    if (!text) return this.flash(user ? "Attach the images again" : "Load earlier messages first");
    this.menuClosed = text;
    this.input.set_value(text);
    this.input.set_selected_range({ start: text.length, end: text.length });
    this.input.focus();
    if (user.images?.length || user.previews?.length) this.flash("Attach the images again before sending");
    this.acx?.notify();
  }

  send(text, draft, files, images) {
    // A reply still being typed out is all there before what is sent goes under it.
    this.rev = null;
    if (!this.canSend()) {
      if (!this.input.value()) this.input.set_value(text);
      this.notice = this.notReady();
      return;
    }
    // A panel takes what is typed as its keys: the Enter after the text would change the setting it
    // has selected. The text stays here until the panel is closed.
    if (this.state?.panel) {
      if (!this.input.value()) {
        this.input.set_value(text);
        this.input.set_selected_range({ start: text.length, end: text.length });
      }
      return this.panelFirst();
    }
    this.notice = null;
    this.stopping = 0;
    const at = Date.now(), t = this.want, hold = this.picker.busy ? { terminal: t } : null;
    const go = () => this.chatd.call("send", { terminal: t, text: images ? "" : text, images });
    // A model or effort chosen just before it is the one it is for.
    const reply = !hold ? go() : Promise.race([this.picker.settled().then((r) => r?.error && { error: r.error + " Your message is kept." }), sleep(this.acx, SWITCH_MS), new Promise((stop) => { hold.stop = stop; })])
      .then((r) => {
        this.holds.delete(hold);
        return r?.error ? { ...r, unsent: true } : go();
      });
    if (hold) this.holds.add(hold);
    this.remember(text);
    const held = this.heldText(), previews = files.filter(isPicture).map(({ path }) => ({ path }));
    const pending = { text, previews, at, terminal: t, hold, until: at + ECHO_MS, after: Boolean(held || images), held, first: this.state.total ?? 0, session: this.state.session };
    // A slash command opens a panel or runs in the agent; it isn't a message in the thread.
    const { sentAt, turn } = this, command = !text.startsWith("/") || held || files.length ? null : { total: this.state.total };
    this.follow = true;
    this.goal = null;
    const known = reply.then((r) => this.known(r, t, pending));
    if (command) this.printed(text, this.command = command, known);
    else {
      if (!this.waiting()) this.turn = { from: at };
      if (!this.state.working) this.top = "p" + at;
      this.pending.push(pending);
      this.sentAt = at;
    }
    known.then((r) => {
      if (r.error) {
        const why = this.refusal(r), back = r.back ?? "", mine = !r.lost && (r.unsent || images > 0 || back.includes(text));
        if (t === this.want) {
          // Without its text it may still go in: the row waits for its echo.
          if (mine) this.pending = this.pending.filter((p) => p !== pending);
          if (mine && this.sentAt === at) Object.assign(this, { sentAt, turn: this.state?.working ? this.turn : turn });
          if (this.command === command) this.command = null;
          this.tell(why, r.lost ? "" : undefined);
        }
        if (mine && files.length && !this.uploads.get(t)?.length) this.uploads.set(t, files);
        this.handBack(t, !mine ? back : back.includes(text) ? back.replace(text, () => draft) : [back, draft].filter(Boolean).join("\n"), why);
      } else {
        if (this.held?.terminal === t) this.setHeld(t, "");
        this.handBack(t, r.back);
      }
      if (this.acx) this.redraw(this.acx);
    });
    this.beat();
  }

  // Why it wasn't sent. What is in the way is on show, or is about to be: also if it was closed here before.
  refusal(r) {
    if (r.open === "panel") {
      this.unshut();
      return this.panelNotice();
    }
    return r.open === "question" ? this.questionNotice() : r.error;
  }

  questionNotice() { return this.agentName() + " asks something. Answer it first."; }

  // A reply to a send once its end is known. Until then its row stays, and nobody can send it again.
  async known(r, terminal, pending) {
    if (r.unknown !== undefined) {
      if (pending) pending.until = Infinity;
      if (terminal === this.want) this.tell("Checking whether " + this.agentName() + " got this…", "check");
      this.beat();
      this.acx?.notify();
      r = await this.outcome(r.unknown);
      if (pending) pending.until = Date.now() + ECHO_MS;
      if (this.said?.about === "check") this.said = null;
      if (!r.sent && !r.lost) r = { error: this.agentName() + " didn't get this.", ...r };
    }
    return r.lost || r.error === CLOSED ? { lost: true, error: "The connection to " + this.agentName() + " was lost. Look in the terminal whether it got your message: ↑ brings it back here." } : r;
  }

  // What became of a send or an answer the service couldn't tell the end of in time: {sent, back, error},
  // or {lost} when the connection went first. It can be here before anyone asks.
  outcome(n) {
    const early = this.checks.get(n);
    this.checks.delete(n);
    return early ? Promise.resolve(early) : new Promise((done) => this.checks.set(n, done));
  }

  settled(m) {
    const done = this.checks.get(m.unknown);
    this.checks.delete(m.unknown);
    if (done) done(m);
    else this.checks.set(m.unknown, m);
  }

  // A command that only printed left nothing to read: say where its answer is.
  printed(text, command, reply) {
    if (!this.acx || STARTS_ANEW.test(text)) return;
    Promise.all([reply, sleep(this.acx, PRINTED_MS)]).then(() => {
      if (command !== this.command || this.notice) return;
      this.command = null;
      this.tell(text.split(/\s/)[0] + " ran in " + this.agentName() + ". What it printed is in the terminal.", "ran");
      this.acx?.notify();
    });
  }

  modelWheel(p, e) {
    if (e.delta_lines) {
      this.gesture = null;
      return this.moveModel(p, -Math.sign(e.delta_lines.y));
    }
    const dy = -e.delta.y, now = Date.now();
    if (e.touch_phase === "cancelled") { this.gesture = null; return; }
    if (!dy) return;
    const g = this.gesture;
    const pixels = dy + (g && now - g.at < 250 && e.touch_phase !== "started" && dy * g.pixels > 0 ? g.pixels : 0);
    this.gesture = { pixels: pixels % 32, at: now };
    this.moveModel(p, Math.trunc(pixels / 32));
  }

  // The highlight moves at once; the keys go in batches, each after the CLI shows the one before
  // it (prompted()). A changed prompt must never receive the previous list's keys.
  moveModel(p, delta) {
    if (!delta || p?.selector !== "model" || !this.canSend() || p !== this.state.prompt) return;
    if (this.answering && Date.now() - this.answering.at < 3000) return;
    const last = p.options.length - 1, nav = this.modelNav;
    const ahead = (from, by) => {
      const sel = Math.max(0, Math.min(last, from + by));
      if (sel === p.sel) return sel;
      p.sel = sel;
      this.acx?.notify();
      return sel;
    };
    if (nav && Date.now() - nav.at < MOVE_MS) {
      if (delta === "scope" || nav.step === "scope") return;
      nav.pending = Math.max(-16, Math.min(16, delta + (nav.pending * delta > 0 ? nav.pending : 0)));
      nav.goal = ahead(nav.prompt.sel, nav.step + nav.pending);
      return;
    }
    const prompt = this.cursor, step = delta === "scope" ? (p.scope && delta) : modelStep(prompt, delta);
    if (!step) return;
    const pending = step === "scope" ? 0 : Math.max(-16, Math.min(16, delta - step));
    const goal = step === "scope" ? p.sel : ahead(prompt.sel, step + pending);
    const sent = this.modelNav = { prompt, step, pending, goal, at: Date.now() };
    // Back to where the CLI's cursor is, when it didn't follow.
    const back = () => {
      if (sent !== this.modelNav) return;
      this.modelNav = null;
      if (this.state?.prompt?.id === p.id) this.state.prompt.sel = this.cursor.sel;
      this.acx?.notify();
    };
    if (this.acx) sleep(this.acx, MOVE_MS).then(back);
    this.chatd.call("navigate", { terminal: this.want, prompt, step }).then((r) => {
      if (sent !== this.modelNav || (!r.error && !r.stale)) return;
      if (r.error) this.notice = r.error;
      back();
    });
  }

  // For what is on show, if it still is by then: `id` is the panel they were meant for. Answers whether they went.
  keys(keys, id) {
    const { panel, prompt } = this.state ?? {}, gone = id !== undefined && (!panel || panelId(panel) !== id);
    const changed = (r) => { if (r.error || keys.at(-1) === "enter") this.notice = r.error ?? "The screen changed before that key got there. Try again."; };
    if (gone) changed({});
    if (gone || !this.canSend() || (panel?.auth && !(panel.closes && keys[0] === "esc"))) return Promise.resolve(false);
    if (keys[0] === "esc") {
      this.modelNav = this.gesture = null;
      this.field.searching = false;
    }
    const epoch = this.epoch, on = panel ? { panel: panelId(panel) } : this.asking() ? { prompt: { id: prompt.id } } : {};
    return this.chatd.call("keys", { terminal: this.want, keys, ...on }).then((r) => {
      if (epoch === this.epoch && (r.error || r.stale)) {
        changed(r);
        this.acx?.notify();
      }
      return !r.error && !r.stale;
    });
  }

  // A row of the CLI's own model or effort list. Questions go through asks.
  answer(j, p = this.state?.prompt) {
    if (!this.canSend() || !p || p !== this.state.prompt || j < 0 || j >= (p.options?.length ?? 0)) return;
    // One answer per dialog: a second press before it goes would answer what comes after it.
    if (this.answering?.id === p.id && Date.now() - this.answering.at < 3000) return;
    this.modelNav = this.gesture = null;
    p.sel = j;
    const mine = this.answering = { id: p.id, at: Date.now() };
    const epoch = this.epoch;
    // Back to where the CLI's cursor is, when it didn't take it.
    const back = () => {
      if (this.answering !== mine) return;
      this.answering = null;
      if (this.state?.prompt?.id === p.id) this.state.prompt.sel = this.cursor.sel;
      this.acx?.notify();
    };
    this.chatd.call("answer", { terminal: this.want, prompt: { id: p.id }, act: { pick: j } }).then((r) => {
      if (this.epoch !== epoch) return;
      if (!r.error) return this.acx && sleep(this.acx, MOVE_MS).then(back);
      this.notice = r.error;
      back();
    });
  }

  async earlier(cx) {
    if (this.loadingEarlier || this.first <= 0 || !this.canSend()) return;
    const state = this.state;
    this.loadingEarlier = true;
    cx.notify();
    const r = await this.chatd.call("page", { before: this.first, count: PAGE });
    const older = r.entries ?? [];
    this.loadingEarlier = false;
    if (!older.length || state !== this.state) return cx.notify();
    // Groups can occupy several rows. Anchor to the message, not a row count.
    this.anchor = "e" + this.first;
    this.entries = [...older, ...this.entries];
    this.first = older[0].i;
    this.list.prepend(this.entries, this.first, this.seen, this.open);
    this.follow = false;
    cx.notify();
  }

  clickRow(key, cx, row) {
    if (key === "earlier") { cx.spawn(async (cx) => this.earlier(cx)); return; }
    if (row?.kind === "step" ? !row.tool : !["chain", "tools", "tool", "checkpoint"].includes(row?.kind)) return;
    const shut = row.kind === "checkpoint" ? shows(this.open, key, false) : row.expanded;
    toggle(this.open, key, shut);
    if (row.tool && !shut && !this.bodies.get(key)?.d && !this.bodies.get(key)?.o) this.fetchBody(key, row.i, row.n);
    this.list.again(key);
    cx.notify();
  }

  // After a message is sent until its reply comes, and while the agent works (unless it asks
  // something: its card shows then).
  waiting() {
    const s = this.state;
    if (!s || this.asking() || s.panel || s.blocked || s.ended || this.stoppingNow()) return false;
    if (this.pending.length || s.working) return true;
    const last = this.entries.at(-1);
    return last?.k === "user" && !last.t?.startsWith("/") && Date.now() - this.sentAt < REPLY_MS;
  }

  // ---- mermaid ----

  diagram(src, t) {
    const colors = { bg: t.surface, fill: t.raised, text: t.foreground, line: t.muted, border: t.dim };
    const key = hash(JSON.stringify(colors)) + ":" + src;
    let d = this.mmd.get(key);
    if (!d && this.conn === "ready") {
      d = { state: "wait" };
      this.mmd.set(key, d);
      this.chatd.call("mermaid", { src, colors }).then((r) => {
        Object.assign(d, r.error ? { state: "err", error: r.error } : { state: "ok", file: r.file, w: r.w, h: r.h });
        if (this.atBottom()) this.follow = true;
        this.threadCx?.notify();
      });
    }
    return d ?? { state: "wait" };
  }

  // ---- the thread's rows ----

  // Brings the rows up to date (thread.js).
  rows(t) {
    const w = this.width, first = this.first, list = this.list;
    const head = first > 0 ? [{ key: "earlier", kind: "earlier", sig: "earlier:" + first + (this.loadingEarlier ? "…" : "") + "|" + w }] : [];
    const tail = this.pending.map((p) => ({ key: "p" + p.at, kind: "pending", p, sig: "p" + p.text.length + "|" + w }));
    if (!head.length && !tail.length && !list.segs.length) tail.push({ key: "hello", kind: "hello", sig: "hello:" + this.agentName() + "|" + w });
    list.sync({
      open: this.open, seen: this.seen, working: this.atWork(), now: Date.now(), width: w, head, tail, typing: this.rev?.key ?? null,
      entry: (e) => this.entryRow(e, t), body: (key) => this.bodies.get(key),
    });
    this.groupLive = list.live;
    return list;
  }

  // An entry's row. An entry never changes in place (a change arrives as a new object),
  // so its row is kept until it is opened or closed or the width changes: a render then
  // costs a lookup per entry instead of a signature built for each. A reply that may
  // hold a diagram is rebuilt every time (only its split is kept): diagrams finish
  // drawing on their own.
  entryRow(e, t) {
    let m = this.memo.get(e);
    if (!m) {
      m = { key: "e" + e.i, head: e.k + ":" + (e.t?.length ?? 0) + ":", tail: "", split: null, row: null };
      if (e.images?.length || e.previews?.length) m.tail += ":images:" + (e.images?.length || e.previews.length);
      if (e.k === "assistant" && e.t && e.t.includes("mermaid")) m.split = parts(e.t);
      this.memo.set(e, m);
    }
    const full = this.wholeRow(e, m, t);
    return (this.rev?.key === m.key && this.typedRow(e, m, full)) || full;
  }

  wholeRow(e, m, t) {
    const open = this.open.has(m.key);
    if (m.row && !m.split && m.open === open && m.width === this.width) return m.row;
    let sig = m.head + open + m.tail;
    let ps = null;
    if (m.split) {
      ps = m.split.map((p) => (p.mermaid !== undefined ? { ...p, d: this.diagram(p.mermaid, t) } : p));
      sig += ":" + ps.map((p) => (p.d ? p.d.state + (p.d.w ?? "") : "")).join("");
    }
    m.open = open;
    m.width = this.width;
    m.row = { key: m.key, kind: e.k, e, ps, sig: sig + "|" + this.width };
    return m.row;
  }

  // The reply being typed out, as far as it is now. Null once it is all out. It has the whole
  // reply's sig: the list gives it the room the whole one was measured to take (thread()), and
  // the text fills that room from its top, so nothing around it moves.
  typedRow(e, m, full) {
    this.rev.drawn = Date.now();
    const ps = this.cut(markdownPieces, e.t ?? ""), stops = m.stops ??= revealStops(ps);
    const ms = Math.floor((Date.now() - this.rev.start) / TICK) * TICK + TICK;
    const i = ms >= MAX_MS ? stops.length - 1 : stopAt(stops, unitsAt(ms));
    if (i >= stops.length - 1) {
      this.rev = null;
      return null;
    }
    m.steps ??= new Map();
    let row = m.steps.get(i);
    if (row?.full !== full) {
      row = { key: m.key, kind: e.k, e, shown: shownAt(ps, stops[i]), whole: ps.length, sig: full.sig, full };
      m.steps.set(i, row);
      if (m.steps.size > 4) m.steps.delete(m.steps.keys().next().value);
    }
    return row;
  }

  thread(t) {
    // Known from the pane before the thread's own size is: no draw at no width.
    this.width ||= this.paneWidth || 0;
    const list = this.rows(t);
    const zoom = Number(settings().zoom) || 1;
    // The last row: what the agent does while its reply comes, blank otherwise. Always there, so
    // its coming and going moves nothing.
    const foot = { key: "foot", kind: "foot", sig: "foot|" + this.width };
    const fm = list.heights.get(foot.key);
    const { show, sizes, settled, ready } = list.view(foot, this.bodyH || this.paneHeight || 720);
    const under = (at) => sizes.slice(at).reduce((a, b) => a + b, 0);
    // The message just sent stands at the top: blank room under what follows it, until that fills the thread.
    const top = this.top && fm ? list.indexOf(this.top) : -1;
    if (top >= 0) sizes[sizes.length - 1] += Math.max(0, this.bodyH - under(top));
    // From the end: the thread opens there, and shows as soon as what fills it is measured.
    const meters = [...list.todo.values()].slice(-MEASURE_PER_FRAME);
    let end = false;
    if (fm?.sig !== foot.sig) meters.push(foot);
    if (settled && this.anchor !== null) {
      const at = list.indexOf(this.anchor);
      if (at >= 0) this.scroll.scroll_to_item(at, "top");
      this.anchor = null;
    }
    else if (settled && this.follow) {
      // A reply that doesn't fit the thread under the message it answers: from that message on, not at its end.
      const at = list.indexOf(this.goal ?? this.rev?.key), from = at < 0 ? at : list.turnAt(at, this.bodyH / 2);
      if (from >= 0 && under(from) > this.bodyH) this.scroll.scroll_to_item(from, "start");
      else { this.scroll.scroll_to_bottom(); end = true; }
      // One with a diagram still being drawn has another height soon.
      if (!show[at]?.ps?.some((p) => p.d?.state === "wait")) this.goal = null;
      this.follow = false;
      this.unseen = false;
    } else if (ready && this.follow && this.anchor === null) {
      this.scroll.scroll_to_bottom();
      end = true;
    }
    if (ready) this.revealed = true;
    // Away from the end: a way back to it, saying whether something new is there. At the end
    // nothing is unseen (no notify: this frame already shows it).
    // The handle still says where the list was before this frame takes it to its end.
    const bottom = end || this.atBottom();
    if (bottom) this.unseen = false;
    this.wasBottom = bottom;
    const pill = this.revealed && !this.follow && !(this.bodyH < 60) && (!bottom || this.unseen);
    const reply = this.entries.at(-1);
    const actions = settled && reply?.k === "assistant" && reply.t && !this.rev && !this.waiting() ? this.replyBar : null;
    this.looked = this.threadLook();
    // A row that reads the same is neither described nor built again: all chatRow() reads is in here.
    const around = JSON.stringify([t, zoom, settings().font_family, this.width, this.state?.session]);
    if (this.around !== around) { this.around = around; this.look = (this.look ?? 0) + 1; }
    const view = v_virtual_list("yzc-thread", show.length, show.length ? sizes : 1, (i) => show[i].key,
      (range) => show.slice(range.start, range.end).map((r) => chatRow(this, r, t, "", actions)),
      (i) => this.look + ":" + rowLook(this, show[i], actions))
      .size_full().track_scroll(this.scroll)
      .when(!this.revealed, (el) => el.opacity(0))
      .on_item_click((key, cx) => this.clickRow(key, cx, show.find((r) => r.key === key)))
      .on_item_secondary_click((key, _e, cx) => this.copyRow(key, cx));
    const meter = div().absolute().top(0).left(0).right(0).h(0).overflow_hidden()
      .child(v_flex().w_full().children(meters.map((r) => div().id("yzc-m-" + r.key + "-" + hash(r.sig)).w_full()
        .on_size_change((s, cx) => {
          const m = list.heights.get(r.key);
          // A row at the end that grows in place keeps the thread at its end (not one being typed
          // out: it keeps its place).
          if (m?.sig === r.sig && this.atBottom() && this.rev?.key !== r.key) this.follow = true;
          list.measured(r, s.height / zoom);
          cx.notify();
        })
        .child(chatRow(this, r, t, "m")))));
    return v_flex().id("yzc-body").relative().size_full()
      .on_size_change((s, cx) => {
        const w = Math.round(s.width / zoom), h = Math.round(s.height / zoom);
        if (w === this.width && h === this.bodyH) return;
        // A thread at its end stays there when the composer, a card or the window changes its size.
        if (this.atBottom(Math.max(0, this.bodyH - h))) this.follow = true;
        this.width = w;
        this.bodyH = h;
        cx.notify();
      })
      .on_scroll_wheel((_e, cx) => { this.goal = null; this.checkScroll(cx); })
      // The end of a scrollbar drag, wherever it is let go.
      .on_window_mouse_up("left", (_e, cx) => this.checkScroll(cx))
      .child(view)
      .child(meter)
      .child(threadEnd(t))
      .child(Scrollbar.vertical("yzc-thread").absolute().inset_0())
      .when(pill, (el) => el.child(jumpPill(t, this.unseen, (cx) => {
        this.scroll.scroll_to_bottom();
        this.unseen = false;
        this.follow = true;
        cx.notify();
      }, Boolean(this.rev) || this.atWork() === true)));
  }

  // Text in pieces a TextView lays out at once (mermaid.js), cut once per text.
  cut(how, text) {
    const cuts = this.cuts ??= new Map();
    if (!cuts.has(how) || cuts.get(how).size > 400) cuts.set(how, new Map());
    const known = cuts.get(how);
    if (!known.has(text)) known.set(text, how(text));
    return known.get(text);
  }

  // A text view paints its own color, not the one around it.
  plain(id, text, color) {
    const ps = this.cut(htmlPieces, text ?? "");
    const part = (id, html) => TextView.html(id, html).selectable(true).when(Boolean(color), (el) => el.text_color(color));
    return ps.length === 1 ? part(id, ps[0]) : v_flex().min_w(0).children(ps.map((p, k) => part(id + "-" + k, p)));
  }

  // One piece of Markdown (markdownPieces).
  text(id, md, color) {
    return TextView.markdown(id, md).selectable(true).raw_html(false).when(Boolean(color), (el) => el.text_color(color));
  }

  md(id, text, color) {
    const ps = this.cut(markdownPieces, text);
    if (ps.length === 1) return this.text(id, ps[0], color);
    return v_flex().w_full().gap(12).children(ps.map((p, k) => this.text(id + "-" + k, p, color)));
  }

  mermaid(p, t, id) {
    const d = p.d;
    if (d.state === "ok" && d.w > 0 && d.h > 0 && /^mmd\/[a-f0-9]{16}\.png$/.test(d.file)) {
      return pictureFrame(this, id, { path: appHome() + "/yuzora-chat/" + d.file }, t);
    }
    const card = v_flex().w_full().rounded(12).border_1().border_color(t.border).bg(t.surface).overflow_hidden();
    const failed = d.state !== "wait";
    const note = d.state === "err" ? "Couldn't draw this diagram: " + d.error : failed ? "The diagram came out empty" : "Drawing the diagram…";
    return card
      .child(h_flex().px(12).h(30).gap(6).items_center().border_b_1().border_color(t.border).text_size(11.5).text_color(failed ? t.blocked : t.dim)
        .child(failed ? svg(ICON("alert")).size(12) : svg(ICON("spinner")).size(12).spin(900)).child(note))
      .child(div().p(12).child(this.md(id, fenceFor(p.mermaid) + "mermaid\n" + p.mermaid + "\n" + fenceFor(p.mermaid))));
  }

  errorCard(e, t, id) {
    return h_flex().w_full().gap(8).px(12).py(10).items_start().rounded(10).bg(t.blocked + "14").border_1().border_color(t.blocked + "55")
      .child(div().flex_none().pt(1).child(svg(ICON("alert")).size(14).text_color(t.blocked)))
      .child(div().flex_1().min_w(0).text_size(12.5).text_color(t.foreground).child(this.plain(id, e.t ?? "", t.foreground)));
  }

  // ---- above the composer: what the agent asks or shows right now ----

  panelCard(p, t) { return panelCard(this, p, t); }

  // Close: Esc until the panel is gone. Claude Code's /config takes an Esc for each level it is
  // in (its tabs, a submenu) before the one that closes it. The next Esc goes only once the
  // panel shows the last one taken, so none reaches the agent's input after it closes (two
  // there open Claude Code's rewind).
  closePanel() {
    const t = this.want, { panel } = this.state ?? {};
    if (panel?.raw) {
      // Whether Esc closes one nobody reads isn't known: out of the way here either way.
      this.keys(["esc"]);
      const sig = this.sigs.panel = JSON.stringify(panel), until = Date.now() + SHUT_MS;
      this.shut = { sig, until, now: panel };
      this.state.panel = null;
      this.alarm("shut", until, () => this.unshut(true));
      this.asks.sync();
      this.field.sync();
      this.settleNotice();
      return;
    }
    let seen = JSON.stringify(this.state?.panel ?? null);
    this.keys(["esc"]);
    this.acx?.spawn(async (cx) => {
      const until = Date.now() + 4000;
      for (let left = 3; left > 0 && Date.now() < until;) {
        await sleep(cx, 120);
        if (this.want !== t || !this.state?.panel) return;
        const now = JSON.stringify(this.state.panel);
        if (now === seen) continue;
        seen = now;
        left--;
        this.keys(["esc"]);
      }
    });
  }

  // What the agent's input box holds ([Image #1], text typed in its terminal with it): it goes
  // in ahead of the next message. ✕ empties it there.
  heldView(text, t) {
    const parts = draftPieces(text).filter((p) => p.attachment || p.text.trim());
    return h_flex().id("yzc-held").w_full().px(12).pt(10).gap(6).items_center()
      .tooltip("In " + this.agentName() + "'s own input, in the terminal: it goes with your next message")
      .children(parts.map((p, k) => p.attachment
        ? chip(p.attachment, t, t.raised)
        : div().min_w(0).flex_shrink_1().truncate().text_size(12).text_color(t.muted).child(p.text.trim())))
      .when(this.pasting > 0, (el) => el.child(h_flex().flex_none().gap(5).items_center().text_size(11.5).text_color(t.muted)
        .child(svg(ICON("spinner")).size(12).spin(900)).child("Pasting the image…")))
      .when(parts.length > 0, (el) => el.child(div().id("yzc-held-x").flex_none().size(20).flex().items_center().justify_center().rounded(5).cursor_pointer()
        .hover((st) => st.bg(t.hover)).tooltip("Remove it from " + this.agentName() + "'s input")
        .on_click((_e, cx) => { cx.stop_propagation(); this.dropHeld(); cx.notify(); })
        .child(svg(ICON("x")).size(11).text_color(t.muted))));
  }

  // The "/" chip: starts a command in an empty composer, opens the menu again for one being
  // written, and otherwise only goes to the composer.
  slash() {
    const v = this.input.value();
    if (!v.trim()) {
      this.input.set_value("/");
      this.input.set_selected_range({ start: 1, end: 1 });
      this.input.focus();
      this.menuClosed = null;
      return this.updateMenu();
    }
    this.input.focus();
    if (v.startsWith("/")) {
      this.menuClosed = null;
      this.updateMenu();
    }
  }

  // ---- drawing ----

  // Draws the chat again, and its thread when that shows something else: after anything but the
  // composer's own edits (a keystroke draws the composer alone).
  redraw(cx) {
    cx.notify();
    if (this.threadStale()) this.threadCx?.notify();
    if (this.hovered !== this.headerLooked) this.headerCx?.notify();
  }

  // Compatibility with a personal copy of the original two-block layout.
  legacyView() {
    // Another tab is focused than the one whose terminal opened the chat: put the chat away, so that
    // tab shows its terminals. The face stays on, and that terminal's header brings it back.
    const owner = panes().find((x) => x.terminal === shared("yuzora-chat.terminal"));
    const f = focused();
    if (!(owner && chatFaces().includes(owner.terminal)) && this.isShown() && !this.adopting) {
      // Shown with no terminal behind it (a layout restored with the chat up): it is the face
      // of the one it shows.
      const t = this.target();
      if (t) {
        this.adopting = true;
        Promise.resolve().then(() => { this.adopting = false; setChatFace(t, true); setShared("yuzora-chat.terminal", t); });
      }
    }
    // Another tab whose agent shows its chat: the chat moves to it, without its terminal first.
    const there = owner && f && owner.tab !== f.tab ? panes().find((x) => x.tab === f.tab && chatFaces().includes(x.terminal)) : null;
    if (there && this.isShown() && !this.moving) {
      this.moving = true;
      Promise.resolve().then(() => { this.moving = false; setShared("yuzora-chat.terminal", there.terminal); });
    }
    if (!there && owner && f && owner.tab !== f.tab && chatFaces().includes(owner.terminal) && this.isShown()) {
      if (!this.leaving) {
        this.leaving = true;
        this.hovered = false;
        Promise.resolve().then(() => { this.leaving = false; run("layout.select", { stack: "view", child: "main" }); });
      }
      this.setShown(false);
      return false;
    }
    const want = this.target();
    const shown = this.isShown();
    // The chat takes over from a terminal: what was typed there comes along (adopt()). Told by
    // the pane header and toChat(): a chat put away isn't drawn, so it can't see itself come back.
    const take = shared("yuzora-chat.take");
    if (take?.at && take.at !== this.took && shown) {
      this.took = take.at;
      if (Date.now() - take.at < TAKE_MS && shown && take.terminal === want) this.adoptSoon(want);
    } else if (shown && want && (want !== this.want || !this.shown)) this.adoptSoon(want);
    if (want !== this.want) { this.swap(want); this.poke(); }
    this.setShown(shown);
    return true;
  }

  render(cx) {
    this.host = { panes: panes(), focused: focused(), faces: chatFaces() };
    try { return this.whole(); } finally { this.host = null; }
  }

  whole() {
    if (this.bound) {
      const p = this.pane();
      if (!p) return div();
      const shown = this.isShown();
      this.setShown(shown);
      if (!shown) return paneHeader(p, {
        face: "terminal", chat: chattable(p), hovered: this.hovered, width: this.paneWidth,
        on: {
          hover: (hovered, cx) => { this.hovered = hovered; cx.notify(); },
          focus: () => run("pane.focus", { pane: p.pane }),
          face: () => this.toChat(),
          split: (direction) => run("pane.split", { direction, pane: p.pane }),
          zoom: () => run("pane.zoom", { pane: p.pane }),
          close: () => run("pane.close", { pane: p.pane }),
        },
      }).on_size_change((size, cx) => {
        const w = Math.round(size.width / (Number(settings().zoom) || 1));
        if (this.paneWidth !== w) { this.paneWidth = w; cx.notify(); }
      });
      if (this.want !== p.terminal) { this.swap(p.terminal); this.takeDraft = true; this.poke(); }
      if (this.takeDraft) { this.takeDraft = false; this.adoptSoon(p.terminal); }
    } else if (!this.legacyView()) return div().size_full().bg(theme().background);
    // Another agent was started in the terminal (sync() asks for its session).
    if (this.program() !== this.ran) { this.ran = this.program(); this.poke(); }
    const t = palette(theme()), rows = boxRows(this);
    // After this frame: the text box is told while nothing draws it.
    if (rows !== this.boxRows) {
      this.boxRows = rows;
      Promise.resolve().then(() => this.input.set_auto_grow(1, rows));
    }
    const p = this.pane();
    const ready = this.conn === "ready" && this.state && AGENTS.has(this.state.agent);
    this.typed = this.typingLook(this.input.value());
    return askActions(v_flex(), this).id("yzc-root").key_context("YzcRoot").size_full().min_h(0).bg(t.background)
      .on_size_change((size, cx) => {
        const zoom = Number(settings().zoom) || 1;
        const w = Math.round(size.width / zoom), h = Math.round(size.height / zoom);
        if (this.paneWidth === w && this.paneHeight === h) return;
        this.paneWidth = w;
        this.paneHeight = h;
        cx.notify();
        this.headerCx?.notify();
      })
      .on_drop((event, cx) => this.attach(event.paths, cx))
      .on_action("yzc_terminal", () => this.toTerminal())
      // Esc anywhere in the view: the composer's contexts bind it too, over the text box's own.
      .on_action("yzc_escape", (_e, cx) => { this.escape(); this.redraw(cx); })
      .child(div().h(32).flex_none().w_full().border_b_1().border_color(t.border).child(p ? this.headerView.cached()
        : h_flex().size_full().px(14).items_center().justify_between().text_size(12.5).text_color(t.muted)
        .child("Chat")
        .child(div().id("yzc-back").px(8).h(22).flex().items_center().rounded(6).cursor_pointer().hover((s) => s.bg(t.hover))
          .on_click((_e, cx) => { this.toTerminal(); this.redraw(cx); }).child("Back to the terminal"))))
      .child(ready ? div().flex_1().min_h(0).w_full().child(this.threadView.cached()) : this.empty(t))
      .when(Boolean(ready && this.state.ended), (el) => el.child(h_flex().flex_none().justify_center().items_center().gap(10).pt(6).text_size(12.5).text_color(t.muted)
        .child("Agent session ended")
        .child(this.action(t, "yzc-ended-terminal", "Back to Terminal", false, () => this.toTerminal()))))
      // Apart from the thread: what goes on there leaves the message box as it was drawn.
      .child(h_flex().id("yzc-message").isolate().w_full().flex_none().justify_center().px(inset(this.paneWidth)).pb(14).pt(6).child(composer(this, t, Boolean(ready))));
  }

  header() {
    this.headerLooked = this.hovered;
    const p = this.pane();
    if (!p) return div();
    return paneHeader(p, {
      face: "chat", width: this.paneWidth,
      hovered: this.hovered,
      chat: true,
      on: {
        hover: (hovered, cx) => { this.hovered = hovered; cx.notify(); },
        focus: () => this.input.focus(),
        face: (face) => { if (face === "terminal") this.toTerminal(); },
        split: (direction) => { if (!this.bound) this.toTerminal(); run("pane.split", { direction, pane: p.pane }); },
        zoom: () => { if (!this.bound) this.toTerminal(); run("pane.zoom", { pane: p.pane }); },
        close: () => {
          run("pane.close", { pane: p.pane });
          if (!this.bound) { setShared("yuzora-chat.terminal", null); this.toTerminal(); }
        },
      },
    });
  }

  // A button of the empty view: act on click.
  action(t, id, label, primary, act) {
    return div().id(id).px(12).h(28).flex().items_center().rounded(8).cursor_pointer()
      .text_size(12.5).font_medium().bg(primary ? t.solid : t.raised).text_color(primary ? t.solid_foreground : t.foreground)
      .hover((s) => s.opacity(0.85)).on_click((_e, cx) => { act(); this.redraw(cx); }).child(label);
  }

  empty(t) {
    // Starting or loading usually takes a moment: nothing then, rather than a notice that flashes by.
    const since = this.conn === "starting" ? this.connAt : this.conn === "ready" && this.want && !this.state ? this.watchAt : 0;
    if (since && Date.now() - since < QUIET_MS) return div().flex_1().min_h(0);
    const p = this.pane();
    const button = (id, label, primary, act) => this.action(t, id, label, primary, act);
    const terminal = (label) => p ? this.action(t, "yzc-to-terminal", label, false, () => this.toTerminal()) : null;
    let title = "Starting the chat service…", detail = "", actions = [];
    if (this.conn === "error") {
      title = "The chat service isn't running";
      detail = this.error ?? "";
      actions = [button("yzc-retry", "Retry", true, () => this.retry()), terminal("Switch to Terminal")];
    } else if (this.conn === "ready" && !this.want) {
      title = "No agent in this tab";
      detail = "The chat reads Antigravity, Claude Code, Codex and pi sessions. Start one in this tab, then come back.";
      const f = focused();
      if (panes().some((x) => !f || x.tab === f.tab)) actions = [this.action(t, "yzc-to-terminal", "Back to Terminal", false, () => this.toTerminal())];
    } else if (this.conn === "ready" && this.state && !AGENTS.has(this.state.agent)) {
      if (chattable(p)) {
        // The agent runs, and hasn't written its session yet (it is starting, or nothing was sent).
        title = "Waiting for " + this.agentName() + " session…";
        detail = "It shows here once the agent writes it. Send something in the terminal, or refresh.";
        actions = [button("yzc-refresh", "Refresh", true, () => this.refresh()), terminal("Switch to Terminal")];
      } else if (this.had?.has(this.want)) {
        title = "Agent session ended";
        detail = "The agent in this terminal has exited.";
        actions = [terminal("Back to Terminal")];
      } else {
        title = "Not an agent session the chat can read";
        detail = "The chat reads Antigravity, Claude Code, Codex and pi sessions.";
        actions = [terminal("Switch to Terminal")];
      }
    } else if (this.conn === "ready") title = "Loading the session…";
    actions = actions.filter(Boolean);
    return v_flex().flex_1().min_h(0).items_center().justify_center().gap(8).px(40)
      .child(svg(ICON("chat")).size(28).text_color(t.dim))
      .child(div().text_size(14).font_semibold().text_color(t.foreground).child(title))
      .when(Boolean(detail), (el) => el.child(div().max_w(460).text_size(12.5).text_color(t.muted).child(detail)))
      .when(actions.length > 0, (el) => el.child(h_flex().pt(6).gap(8).children(actions)));
  }
}
