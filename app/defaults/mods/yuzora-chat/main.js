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
// grows, a sent message lands or the chat comes back to a thread it drew before.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, TextView, TextareaState, VirtualListScrollHandle, Scrollbar, v_virtual_list } from "gpui-base";
import { appHome, panes, focused, props, checking, pickFiles, readTextFile, run, theme, settings, shared, setShared, nextCommand, window } from "herdr";
import { Chatd, sleep, hash } from "./chatd.js";
import { paneHeader, chattable, chatFaces, setChatFace, chatShown } from "./header.js";
import { parts, pieces, bytes, PIECE } from "./mermaid.js";
import { readDraft, clearKeys, hasAttachment, attachments, pieces as draftPieces } from "./draft.js";
import { TICK, MAX_MS, unitsAt, revealStops, stopAt, shownAt } from "./reveal.js";

import { palette, icon as ICON, inset } from "./ui.js";
import { chatRow, chip, pictureFrame, replyActions } from "./ai-chat.js";
import { composer } from "./ai-composer.js";
import { addFiles, fileContent, messageWithFiles, isPicture, pastedImage, skillAt, skillChoices, modelStep } from "./controls.js";

const MENU_ROWS = 8;
const PAGE = 60;
const MEASURE_PER_FRAME = 30;
// Replies that come this close after one another show whole: the agent is writing faster than
// typing them out would read.
const BURST_MS = 2000;
// A row with Markdown a TextView may parse late is measured again until it holds still this long.
const SETTLE_MS = 400;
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
const NOT_READY = "The chat isn't connected to an agent yet: your message is kept.";
// How long after the paste-image key to look for the image in the agent's input box (it reads the clipboard itself).
const PASTE_LOOKS = [250, 400, 600, 900, 1400, 2000];
// Rows of a panel's list shown on each side of its selected row.
const PANEL_AROUND = 7;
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

// Plain text as HTML a TextView shows as written: nothing in it is Markdown or markup, and
// line breaks and runs of spaces stay.
function asHtml(text) {
  const esc = String(text ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  return "<p>" + esc.replace(/\t/g, "    ").replace(/ {2}/g, " &nbsp;").replace(/\r?\n/g, "<br>") + "</p>";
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
      if (name === "copy") chat.copyRow("e" + reply.i, cx);
      else if (name === "again") chat.reusePrompt(reply);
      else this.vote = vote === name ? null : { entry: reply, value: name };
      cx.notify();
    });
  }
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
    this.open = new Set();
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
    // Thread: measured heights by row key ({h, sig}), the width they were measured at,
    // whether to stick to the bottom, an item to bring to the top after a page loads.
    this.heights = new Map();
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
    this.mmd = new Map();
    this.wake = null;
    // Per terminal: what was typed and not sent, and what was sent (oldest first).
    this.drafts = new Map();
    this.uploads = new Map();
    this.selector = false;
    this.history = new Map();
    // While Up and Down walk the history: where, and what was being written before.
    this.step = null;
    this.stopping = 0;
    this.answering = null;
    this.toast = null;
    // What the agent's own input box holds while the chat shows, {terminal, text}: an image
    // pasted here, or what was typed in the terminal with one. It goes in ahead of the next message.
    this.held = null;
    // The terminal whose typed text comes to the composer (adopt()), once the chat shows it.
    this.adoptFor = null;
    this.scroll = VirtualListScrollHandle.new();
    this.threadView = cx.new(Thread, { chat: this });
    this.input = TextareaState.new({ placeholder: "Ask anything…" });
    this.input.set_auto_grow(1, 8);
    this.input.on("submit", (e, cx) => this.submit(e, cx));
    // The composer may grow with this change: a thread at its end stays there in the same frame.
    this.input.on("change", (_e, cx) => {
      if (this.atBottom()) this.follow = true;
      // Edited: no longer walking the history.
      if (this.step && this.input.value() !== this.step.text) this.step = null;
      this.updateMenu();
      cx.notify();
    });
    // A paste with no text in it: an image, for the agent.
    this.input.on("paste_other", (_e, cx) => { this.pasteImage(); cx.notify(); });
    this.input.on("focus", (_e, cx) => { this.inputFocused = true; cx.notify(); });
    this.input.on("blur", (_e, cx) => { this.inputFocused = false; cx.notify(); });
    cx.bind_keys([
      { keystroke: "up", action: "yzc_menu_up", context: "YzcMenu > Input" },
      { keystroke: "down", action: "yzc_menu_down", context: "YzcMenu > Input" },
      { keystroke: "tab", action: "yzc_menu_pick", context: "YzcMenu > Input" },
      { keystroke: "escape", action: "yzc_menu_close", context: "YzcMenu > Input" },
      // The composer's key context says what Up, Down, Esc and the digits do (composer()).
      ...["YzcHist", "YzcPrompt"].flatMap((c) => [
        { keystroke: "up", action: "yzc_hist_prev", context: c + " > Input" },
        { keystroke: "down", action: "yzc_hist_next", context: c + " > Input" },
      ]),
      ...["YzcHist", "YzcPrompt", "YzcComposer"].map((c) => ({ keystroke: "escape", action: "yzc_escape", context: c + " > Input" })),
      ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => ({ keystroke: String(n), action: "yzc_answer_" + n, context: "YzcPrompt > Input" })),
      // A panel the agent shows (/config): with nothing typed, the arrows and Space move in it.
      ...["up", "down", "left", "right", "space", "pageup", "pagedown"].map((k) => ({ keystroke: k, action: "yzc_panel_" + k, context: "YzcPanel > Input" })),
      ...["up", "down", "pageup", "pagedown", "tab"].map((k) => ({ keystroke: k, action: "yzc_panel_" + k, context: "YzcModel > Input" })),
      { keystroke: "escape", action: "yzc_escape", context: "YzcModel > Input" },
      { keystroke: "escape", action: "yzc_escape", context: "YzcPanel > Input" },
      { keystroke: "cmd-shift-j", action: "yzc_terminal", context: "YzcRoot" },
      { keystroke: "ctrl-shift-j", action: "yzc_terminal", context: "YzcRoot" },
      // Esc with the focus off the text box (a panel's key, selected text): the view's.
      { keystroke: "escape", action: "yzc_escape", context: "YzcRoot" },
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
    this.acx = this.threadCx = null;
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
        await this.chatd.open(cx, (msg) => { this.onEvent(msg); this.redraw(cx); }, () => this.poke());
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
      if (t) {
        const c = await this.chatd.call("commands");
        if (epoch !== this.epoch) return;
        this.cmds = c.items ?? [];
      }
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
    }
  }

  // The chat moves to another terminal. Each terminal's thread is kept, measured: coming back
  // draws it in the same frame instead of loading and measuring it again.
  swap(next) {
    this.epoch++;
    this.modelNav = this.gesture = null;
    this.watching = undefined;
    this.notice = null;
    this.menuSeq++;
    this.selector = false;
    this.rev = null;
    // Called while drawn: the thread is told after this frame (the host's change that moved the
    // chat has drawn it in this one).
    Promise.resolve().then(() => this.threadCx?.notify());
    if (this.want && this.inputFor === this.want) this.drafts.set(this.want, this.input.value());
    if (this.want && this.state) {
      this.cache.delete(this.want);
      this.cache.set(this.want, { state: this.state, entries: this.entries, first: this.first, heights: this.heights, open: this.open });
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
    this.heights = c?.heights ?? new Map();
    this.open = c?.open ?? new Set();
    this.follow = true;
    this.anchor = null;
    this.unseen = false;
    // Shown once its rows are measured and it is at its end: never half drawn at the top.
    this.revealed = false;
  }

  apply(s) {
    this.modelNav = this.gesture = null;
    if (this.menu?.kind === "skill" && (this.state?.session !== s?.session || s?.agent !== "codex")) this.menu = null;
    if (this.state?.session && this.state.session !== s?.session) {
      this.open.clear();
      this.heights.clear();
      this.answering = null;
      this.anchor = null;
    }
    this.state = s;
    if (AGENTS.has(s?.agent) && s.terminal) (this.had ??= new Set()).add(s.terminal);
    this.entries = s?.entries ?? [];
    this.first = this.entries.length ? this.entries[0].i : (s?.total ?? 0);
    this.follow = true;
    this.unseen = false;
    this.rev = null;
    this.settlePending();
  }

  onEvent(m) {
    if (!this.want || this.watching !== this.want || (m.ev === "snapshot" && m.state?.terminal !== this.want)) return;
    if (!this.state && m.ev !== "snapshot") return;
    const bottom = this.atBottom();
    if (m.ev === "snapshot") this.apply(m.state);
    else if (m.ev === "entries") {
      const total = this.state.total ?? 0;
      for (const e of m.entries ?? []) this.upsert(e);
      for (const k of ["total", "working", "blocked", "model", "effort", "usage", "screen", "agent"]) if (k in m) this.state[k] = m[k];
      this.settlePending();
      if (!bottom && (m.total ?? 0) > total) this.unseen = true;
      this.typeOut((m.entries ?? []).filter((e) => e.i >= total), bottom);
    } else if (m.ev === "state") {
      Object.assign(this.state, { working: m.working, blocked: m.blocked });
    } else if (m.ev === "live") {
      for (const k of ["prompt", "panel", "screen", "working", "blocked"]) if (k in m) this.state[k] = m[k];
      const p = this.state.prompt, nav = this.modelNav;
      if (p?.selector !== "model") this.modelNav = this.gesture = null;
      else if (nav && JSON.stringify(p) !== JSON.stringify(nav.prompt)) {
        this.modelNav = null;
        if (nav.pending && p.q === nav.prompt.q && Date.now() - nav.at < 1000) this.moveModel(p, nav.pending);
      }
      if (!p || (this.answering && this.answering.q !== JSON.stringify([p.q, p.options]))) this.answering = null;
      // The panel that held a message back has closed: the message can go now.
      if (!this.state.panel && this.notice === this.panelNotice()) this.notice = null;
    }
    if (bottom) this.follow = true;
  }

  // A new reply is typed out (reveal.js), one at a time: the last of what came, if it is a reply
  // and the thread is at its end on screen. Another coming meanwhile finishes it, and replies
  // that follow closely show whole. One with a diagram, or too long to keep in one piece, shows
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
        if (!this.isShown()) this.rev = null;
        this.threadCx?.notify();
      }
    });
  }

  upsert(e) {
    const at = e.i - this.first;
    if (at < 0) return;
    if (at < this.entries.length) this.entries[at] = e;
    else this.entries.push(e);
  }

  // A message sent here shows at once (pending) until the agent's session has it. That entry
  // takes the pending row's measured height, so the message doesn't blink while it is measured.
  settlePending() {
    if (!this.pending.length) return;
    const recent = this.entries.slice(-12).filter((e) => e.k === "user");
    const now = Date.now();
    this.pending = this.pending.filter((p) => {
      // A repeated message needs a new echo. agy prepends /plan in plan mode.
      const at = recent.findIndex((x) => {
        if (x.i < p.first && p.session === this.state?.session) return false;
        const echo = (x.t ?? "").trim(), sent = p.text.trim();
        return echo === sent || (p.after && echo.endsWith(sent)) ||
          (this.state?.agent === "agy" && echo === "/plan " + sent);
      });
      if (at < 0) return now - p.at < 30000;
      const [e] = recent.splice(at, 1);
      if (p.previews?.length && !e.images?.length) e.previews = p.previews;
      if (e.t !== p.text || e.images?.length || e.previews?.length) return false;
      const m = this.heights.get("p" + p.at);
      const row = this.entryRow(e, theme());
      if (m && !this.heights.has(row.key)) this.heights.set(row.key, { ...m, sig: row.sig, row });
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
      const p = this.pane(), f = focused();
      return Boolean(p?.terminal && p.tab === f?.tab && !(p.focused && f.shown) &&
        chatFaces().includes(p.terminal) && !panes().some((x) => x.tab === p.tab && x.zoomed && x.pane !== p.pane));
    }
    return chatShown();
  }

  setShown(on) {
    if (this.shown === on) return;
    if (!on) this.modelNav = this.gesture = null;
    this.shown = on;
    this.poke();
  }

  pane() {
    if (this.bound) return panes().find((x) => x.pane === this.bound.pane && x.terminal === this.bound.terminal) ?? null;
    return panes().find((x) => x.terminal === this.want) ?? null;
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
    if (!this.canSend() || this.state?.panel || this.state?.prompt || this.files().length || this.staging || this.taking) return;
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
        if (!d?.text.trim()) return this.putBack(t, text);
        for (const p of parts.slice(1)) {
          if (sent > 1) await sleep(cx, PART_MS);
          run("terminal.send_text", { text: p, terminal: t });
          sent++;
        }
        // The last shows before the chat may read the box again (adopt()).
        if (parts.length > 1) await sleep(cx, 300);
      } catch {
        this.putBack(t, parts.slice(sent).join(""));
      } finally {
        if (this.giving === t) this.giving = null;
        cx.notify();
      }
    });
  }

  // What didn't go back to the terminal: into the composer while it is empty, and kept as t's draft.
  putBack(t, text) {
    if (!text) return;
    if (this.want === t && this.inputFor === t && !this.input.value().trim()) {
      this.input.set_value(text);
      this.input.set_selected_range({ start: text.length, end: text.length });
    }
    if (!this.drafts.get(t)?.trim()) this.drafts.set(t, text);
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
    if (t !== this.want || !this.canSend() || this.state.prompt || this.state.panel) return;
    for (const k of keys) {
      try { run("terminal.send_key", { keys: k, terminal: t }); } catch { return; }
    }
  }

  // An image pasted here goes to the agent as its paste-image key in its terminal sends it: the
  // agent reads the clipboard itself and puts the image in its input box, shown over the
  // composer until the next message takes it along.
  pasteImage() {
    const t = this.want;
    if (!t || !this.canSend()) { this.notice = NOT_READY; return; }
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

  panelNotice() {
    return this.agentName() + " shows a panel: close it first (Esc), or what you send goes into it.";
  }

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
    if (this.state?.prompt?.selector) return;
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
      const menu = { kind: "skill", ...skill, items: [], sel: 0 };
      const epoch = this.epoch;
      this.menu = menu;
      this.chatd.call("skills", { terminal: this.want }).then((r) => {
        if (this.menu !== menu || this.epoch !== epoch || this.state?.agent !== "codex") return;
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
      const q = at[2];
      const seq = ++this.menuSeq;
      const keep = this.menu?.kind === "at" ? this.menu.items : [];
      this.menu = { kind: "at", start: cur - q.length - 1, end: cur, items: keep, sel: 0 };
      this.chatd.call("files", { q }).then((r) => {
        if (seq !== this.menuSeq || this.menu?.kind !== "at") return;
        this.menu.items = (r.items ?? []).map((p) => ({ label: p, kind: p.endsWith("/") ? "dir" : "file", insert: "@" + p + (p.endsWith("/") ? "" : " ") }));
        this.menu.sel = 0;
        this.acx?.notify();
      });
      return;
    }
    this.menu = null;
  }

  menuMove(d) {
    const m = this.menu;
    if (!m?.items.length) return;
    m.sel = (m.sel + d + m.items.length) % m.items.length;
  }

  pick(item) {
    const m = this.menu;
    if (!m || !item || !m.items.includes(item)) return;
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

  // Enter sends. Shift+Enter, or a "\" before Enter, makes a new line. With a menu
  // open, Enter picks from it. Enter's line break is already in the box here.
  submit(e, cx) {
    const v = this.input.value();
    const cur = this.input.selected_range().start;
    const nl = v[cur - 1] === "\n" ? cur - 1 : v.lastIndexOf("\n");
    // Enter's line break, with the "\r" before it where one is written.
    const cr = nl > 0 && v[nl - 1] === "\r" ? 1 : 0;
    const at = Math.max(nl - cr, 0);
    const without = nl >= 0 ? v.slice(0, nl - cr) + v.slice(nl + 1) : v;
    if (this.menu) {
      // An open menu takes Enter, also while it has nothing to pick yet (files are coming).
      this.input.set_value(without);
      this.input.set_selected_range({ start: at, end: at });
      if (this.menu?.items.length) this.pick(this.menu.items[this.menu.sel]);
      return cx.notify();
    }
    if (e?.shift) return;
    if (nl - cr > 0 && v[nl - cr - 1] === "\\") {
      this.input.set_value(v.slice(0, nl - cr - 1) + v.slice(nl - cr));
      this.input.set_selected_range({ start: nl, end: nl });
      return cx.notify();
    }
    this.input.set_value(without);
    if (this.state?.prompt?.selector === "model" || (!without.trim() && this.state?.prompt?.selector)) {
      this.answer(this.state.prompt.sel, this.state.prompt);
    } else if (!without.trim() && !this.files().length && this.state?.panel) {
      if (!this.state.panel.auth) this.keys(["enter"]);
    } else {
      this.sendTyped();
    }
    if (this.input.value() === without) this.input.set_selected_range({ start: at, end: at });
    this.redraw(cx);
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
  async stageImages(files, images, text, draft, cx) {
    const terminal = this.want, epoch = this.epoch;
    const current = () => this.epoch === epoch && this.canSend() && !this.state.panel && !this.state.prompt &&
      (files.length ? this.files() === files : !this.files().length) && this.input.value().replace(/\r\n?/g, "\n").trim() === draft;
    const count = async () => {
      const result = await this.chatd.call("attachments", { terminal });
      if (result.error || !Number.isInteger(result.count)) throw Error(result.error || NOT_READY);
      return result.count;
    };
    try {
      let n = await count();
      for (const file of images) {
        if (file.placed && file.placed <= n) continue;
        if (!current()) return;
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
      if (!current()) return;
      if (!n) throw Error("The image is no longer attached. Check the agent’s input in Terminal.");
      // hc treats a path pasted by the window as an unfinished human draft.
      // Put the text beside the image and verify its echo before asking the
      // service to submit this editor, instead of queueing a second paste.
      if (text) {
        const before = (await readDraft(terminal, cx))?.text ?? "";
        if (!current()) return;
        const normalize = (s) => s.replace(/\s+/g, "");
        if (!normalize(before).endsWith(normalize(text))) {
          run("terminal.send_text", { terminal, text });
          let echoed = false;
          for (const delay of [150, 240, 420, 700]) {
            await sleep(cx, delay);
            if (!current()) return;
            const after = (await readDraft(terminal, cx))?.text ?? "";
            if (normalize(after).endsWith(normalize(text)) || attachments(after) > attachments(before)) {
              echoed = true;
              break;
            }
          }
          if (!echoed) throw Error("Check the pasted message in Terminal. Nothing was submitted.");
        }
      }
      if (current()) this.submitDraft(text, draft, files, n);
    } catch (e) {
      if (epoch === this.epoch) this.notice = String(e?.message ?? e);
    } finally {
      this.staging = false;
      this.redraw(cx);
    }
  }

  // Model commands use their own request, leaving the composer's draft untouched.
  configure(text) {
    const terminal = this.want;
    if (!this.canSend() || this.state.panel || this.state.prompt || this.heldText() || this.waiting()) {
      this.notice = "Finish the current terminal input before changing the model.";
      return;
    }
    this.selector = false;
    this.notice = null;
    const epoch = this.epoch;
    this.chatd.call("send", { terminal, text }).then((r) => {
      if (this.epoch !== epoch) return;
      if (r.error) this.notice = r.error;
      this.acx?.notify();
    });
  }

  sendTyped() {
    if (this.staging || this.pasting) return;
    const draft = this.input.value().replace(/\r\n?/g, "\n").trim();
    const files = this.files();
    if (!this.canSend()) { this.notice = NOT_READY; return; }
    if (this.state.panel || this.state.prompt) {
      this.notice = this.state.panel ? this.panelNotice() : "Answer the question before sending a message.";
      return;
    }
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
    const images = remote ? [] : files.filter((f) => pastedImage(f, agent));
    let text = draft;
    try {
      if (files.length) text = messageWithFiles(draft, files.filter((f) => !images.includes(f)), remote, agent);
    } catch (e) {
      this.notice = e.message;
      return;
    }
    if (images.length || attached) {
      if (this.waiting()) { this.notice = "Wait for the current turn to finish before attaching images."; return; }
      this.staging = true;
      this.acx.spawn(async (cx) => this.stageImages(files, images, text, draft, cx));
      return;
    }
    this.submitDraft(text, draft, files, 0);
  }

  submitDraft(text, draft, files, images) {
    this.input.set_value("");
    this.uploads.delete(this.want);
    this.menu = null;
    this.selector = false;
    this.send(text, draft, files, images);
  }

  canSend() {
    const program = this.pane()?.program?.key;
    return !this.closed && this.conn === "ready" && this.chatd.alive && Boolean(this.want) &&
      this.inputFor === this.want && this.watching === this.want &&
      this.state?.terminal === this.want && AGENTS.has(this.state.agent) &&
      (program === "antigravity" ? "agy" : program) === this.state.agent &&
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

  // Esc in the composer: the agent's question or panel first while nothing is typed, then a
  // turn in progress.
  escape() {
    const s = this.state;
    if (this.selector) { this.selector = false; return; }
    if (this.menu) return this.closeMenu();
    // The agent's question or panel takes it, unless something is being typed in the box.
    if (s?.prompt?.selector === "model" || ((!this.inputFocused || !this.input.value()) && (s?.prompt || s?.panel))) return this.keys(["esc"]);
    if (s?.working || this.waiting()) this.stop();
  }

  // Stop: Esc in the agent. The thread stops waiting at once; the agent's own state follows.
  stop() {
    if (!this.canSend()) return;
    this.keys(["esc"]);
    this.sentAt = 0;
    this.pending = [];
    this.notice = null;
    this.stopping = Date.now();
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
    const pending = this.pending.find((p) => "p" + p.at === key);
    const [entry, index] = key.split("-tool-");
    const e = this.entries.find((x) => "e" + x.i === entry);
    let text = pending?.text ?? "";
    if (e?.k === "tools") {
      const items = index === undefined ? e.tools : [e.tools[index]];
      text = items.filter(Boolean).map((x) => [x.ti, x.d, x.o].filter(Boolean).join("\n")).join("\n\n");
    }
    else if (e) text = e.t ?? "";
    if (!text) return;
    cx.write_to_clipboard(text);
    this.flash("Copied to the clipboard");
    this.acx?.notify();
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
      this.notice = NOT_READY;
      return;
    }
    // A panel (/config) takes what is typed as its keys: the Enter after the text would change
    // the setting it has selected. The text stays here until the panel is closed.
    if (this.state?.panel) {
      if (!this.input.value()) {
        this.input.set_value(text);
        this.input.set_selected_range({ start: text.length, end: text.length });
      }
      this.notice = this.panelNotice();
      return;
    }
    this.notice = null;
    this.stopping = 0;
    this.remember(text);
    const held = this.heldText();
    // A slash command opens a panel or runs in the agent; it isn't a message in the thread.
    const previews = files.filter(isPicture).map(({ path }) => ({ path }));
    const pending = { text, previews, at: Date.now(), after: Boolean(held || images), held, first: this.state.total ?? 0, session: this.state.session };
    if (!text.startsWith("/") || held || files.length) this.pending.push(pending);
    this.sentAt = Date.now();
    this.follow = true;
    const t = this.want;
    this.chatd.call("send", { terminal: t, text: images ? "" : text, images }).then((r) => {
      if (r.error) {
        if (t === this.want) {
          this.notice = /shows a panel/.test(r.error) ? this.panelNotice() : r.error;
          this.pending = this.pending.filter((p) => p !== pending);
        }
        if (files.length && !this.uploads.get(t)?.length) this.uploads.set(t, files);
        this.putBack(t, draft);
      } else if (this.held?.terminal === t) this.setHeld(t, "");
      if (this.acx) this.redraw(this.acx);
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

  // Wait for the CLI to repaint before consuming another batch of wheel
  // events. A changed prompt must never receive the previous list's keys.
  moveModel(p, delta) {
    if (!delta || p?.selector !== "model" || !this.canSend() || p !== this.state.prompt) return;
    if (this.answering && Date.now() - this.answering.at < 3000) return;
    const nav = this.modelNav;
    if (nav && Date.now() - nav.at < 1000) {
      if (delta !== "scope" && nav.step !== "scope") {
        nav.pending = Math.max(-16, Math.min(16, delta + (nav.pending * delta > 0 ? nav.pending : 0)));
      }
      return;
    }
    const step = delta === "scope" ? (p.scope && delta) : modelStep(p, delta);
    if (!step) return;
    const pending = step === "scope" ? 0 : Math.max(-16, Math.min(16, delta - step));
    const sent = this.modelNav = { prompt: p, step, pending, at: Date.now() };
    this.chatd.call("navigate", { terminal: this.want, prompt: p, step }).then((r) => {
      if (sent !== this.modelNav || (!r.error && !r.stale)) return;
      this.modelNav = null;
      if (r.error) { this.notice = r.error; this.acx?.notify(); }
    });
  }

  keys(keys) {
    if (!this.canSend() || this.state.panel?.auth) return;
    if (keys[0] === "esc") this.modelNav = this.gesture = null;
    const epoch = this.epoch;
    this.chatd.call("keys", { terminal: this.want, keys }).then((r) => {
      if (r.error && epoch === this.epoch) { this.notice = r.error; this.acx?.notify(); }
    });
  }

  answer(j, p = this.state?.prompt) {
    if (!this.canSend() || !p || p !== this.state.prompt || j < 0 || j >= (p.options?.length ?? 0)) return;
    // One answer per question: a second press before it goes would answer what comes after it.
    const q = JSON.stringify([p.q, p.options]);
    if (this.answering?.q === q && Date.now() - this.answering.at < 3000) return;
    this.modelNav = this.gesture = null;
    this.answering = { q, at: Date.now() };
    const epoch = this.epoch;
    this.chatd.call("answer", { terminal: this.want, answer: j, prompt: p }).then((r) => {
      if (this.epoch !== epoch || !r.error) return;
      this.notice = r.error;
      this.answering = null;
      this.acx?.notify();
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
    this.follow = false;
    cx.notify();
  }

  clickRow(key, cx, row) {
    if (key === "earlier") { cx.spawn(async (cx) => this.earlier(cx)); return; }
    if (row?.kind === "tools" || row?.kind === "tool") {
      this.open.delete(row.expanded ? key : "!" + key);
      this.open.add(row.expanded ? "!" + key : key);
      cx.notify();
      return;
    }
    const e = this.entries.find((x) => "e" + x.i === key);
    if (!e || !["thinking", "checkpoint"].includes(e.k)) return;
    if (this.open.has(key)) this.open.delete(key);
    else this.open.add(key);
    cx.notify();
  }

  // After a message is sent until its reply comes, and while the agent works (unless it asks
  // something: its card shows then).
  waiting() {
    const s = this.state;
    if (!s || s.prompt || s.panel || s.blocked || this.stoppingNow()) return false;
    if (this.pending.length || s.working) return true;
    const last = this.entries.at(-1);
    return last?.k === "user" && !last.t?.startsWith("/") && Date.now() - this.sentAt < 120000;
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
        this.threadCx?.notify();
      });
    }
    return d ?? { state: "wait" };
  }

  // ---- the thread's rows ----

  rows(t) {
    const out = [];
    const w = this.width;
    if (this.first > 0) out.push({ key: "earlier", kind: "earlier", sig: "earlier:" + this.first + (this.loadingEarlier ? "…" : "") + "|" + w });
    // A placeholder or thinking entry can precede the first visible token.
    // Fold automatically opened groups only when the reply actually begins.
    const boundary = this.entries.findLast((e) => e.k === "user" ||
      (e.k === "assistant" && (e.t?.trim() || e.images?.length || e.previews?.length)))?.i ?? -1;
    const latest = this.entries.findLast((e) => e.k === "tools");
    const running = this.entries.some((e) => e.k === "tools" && e.tools.some((x) => x.s === "run"));
    for (const e of this.entries) {
      if (e.k === "tools") this.toolRows(out, e, e.i > boundary, e === latest, running);
      else out.push(this.entryRow(e, t));
    }
    for (const p of this.pending) out.push({ key: "p" + p.at, kind: "pending", p, sig: "p" + p.text.length + "|" + w });
    if (!out.length) out.push({ key: "hello", kind: "hello", sig: "hello:" + this.agentName() + "|" + w });
    return out;
  }

  // The virtual list dispatches clicks per row. Keep explicit choices even
  // when a new immutable copy of this group arrives with more results.
  toolRows(out, e, current, latest, running) {
    const key = "e" + e.i;
    const visible = (id, auto) => this.open.has(id) || (auto && !this.open.has("!" + id));
    const expanded = visible(key, current || e.tools.some((x) => x.s === "run"));
    out.push({ key, kind: "tools", e, expanded, sig: "tools|" + this.width });
    if (!expanded) return;
    e.tools.forEach((tool, i) => {
      const id = key + "-tool-" + i;
      const auto = running ? tool.s === "run" : (latest || !current) && i === e.tools.length - 1;
      const show = visible(id, auto);
      const sig = show ? [tool.s, tool.d?.length, tool.o?.length, tool.images?.length].join(":") : "closed";
      out.push({ key: id, kind: "tool", tool, expanded: show, sig: sig + "|" + this.width });
    });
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
      // Markdown left in one piece longer than a TextView parses at once: measured again (thread).
      m.big = (e.t?.length ?? 0) > PIECE / 3 && bytes(e.t) > PIECE;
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
    m.row = { key: m.key, kind: e.k, e, ps, big: m.big, sig: sig + "|" + this.width };
    return m.row;
  }

  // The reply being typed out, as far as it is now. Null once it is all out. It has the whole
  // reply's sig: the list gives it the room the whole one was measured to take (thread()), and
  // the text fills that room from its top, so nothing around it moves.
  typedRow(e, m, full) {
    m.stops ??= revealStops(e.t ?? "");
    const { stops, ps } = m.stops;
    const ms = Math.floor((Date.now() - this.rev.start) / TICK) * TICK + TICK;
    const i = ms >= MAX_MS ? stops.length - 1 : stopAt(stops, unitsAt(ms));
    if (i >= stops.length - 1) {
      this.rev = null;
      return null;
    }
    m.steps ??= new Map();
    let row = m.steps.get(i);
    if (row?.full !== full) {
      row = { key: m.key, kind: e.k, e, shown: shownAt(ps, stops[i]), whole: ps.length, big: m.big, sig: full.sig, full };
      m.steps.set(i, row);
      if (m.steps.size > 4) m.steps.delete(m.steps.keys().next().value);
    }
    return row;
  }

  thread(t) {
    const rows = this.rows(t);
    const zoom = Number(settings().zoom) || 1;
    const now = Date.now();
    // Rows after the last measured one wait a frame; earlier gaps (a page just loaded above)
    // take a guess so the rows below keep their places. A row whose content changed is drawn
    // as it was last drawn until the new version is. One pass: this runs on every render, over
    // every row loaded.
    let last = -1;
    const show = [];
    const sizes = [];
    const todo = [];
    const again = [];
    for (const r of rows) {
      const m = this.heights.get(r.key);
      if (m) last = show.length;
      const fits = m?.sig === r.sig;
      // A reply being typed out is measured whole, and drawn in that height.
      if (!fits && todo.length < MEASURE_PER_FRAME) todo.push(r.full ?? r);
      else if (fits && r.big && now - m.at < SETTLE_MS) again.push(r.full ?? r);
      // What stands in while a new version is measured is what was drawn last: a reply being
      // typed out that changes keeps its step, rather than showing whole for a frame.
      if (fits) {
        m.row = r;
        if (r.full) r.h = m.h;
      }
      show.push(fits || !m?.row ? r : m.row);
      sizes.push(m?.h ?? 120);
    }
    let count = last + 1;
    const settled = count === rows.length && !todo.length;
    // After the last measured row: what the agent does while its reply comes, blank otherwise.
    // Always there, so its coming and going moves nothing.
    const foot = { key: "foot", kind: "foot", sig: "foot|" + this.width };
    const fm = this.heights.get(foot.key);
    if (fm?.sig !== foot.sig) todo.push(foot);
    if (fm) {
      show.splice(count, 0, foot);
      sizes.splice(count, 0, fm.h);
      count++;
    }
    show.length = count;
    sizes.length = count;
    if (settled && this.anchor !== null) {
      const at = show.findIndex((r) => r.key === this.anchor);
      if (at >= 0) this.scroll.scroll_to_item(at, "top");
      this.anchor = null;
    }
    else if (settled && this.follow) {
      // A reply being typed out that is taller than the thread: from its top, which it fills
      // downwards, rather than at its end, which is still empty.
      const at = this.rev ? show.findIndex((r) => r.key === this.rev.key && r.full) : -1;
      if (at >= 0 && sizes[at] + (fm?.h ?? 0) > this.bodyH) this.scroll.scroll_to_item(at, "start");
      else this.scroll.scroll_to_bottom();
      this.follow = false;
      this.unseen = false;
    }
    if (settled) this.revealed = true;
    // Away from the end: a way back to it, saying whether something new is there. At the end
    // nothing is unseen (no notify: this frame already shows it).
    const bottom = this.atBottom();
    if (bottom) this.unseen = false;
    this.wasBottom = bottom;
    const pill = this.revealed && !this.follow && (!bottom || this.unseen);
    const reply = this.entries.at(-1);
    const actions = settled && reply?.k === "assistant" && reply.t && !this.rev && !this.waiting() ? this.replyBar : null;
    const list = v_virtual_list("yzc-thread", count, count ? sizes : 1, (i) => show[i].key,
      (range) => show.slice(range.start, range.end).map((r) => chatRow(this, r, t, "", actions)))
      .size_full().track_scroll(this.scroll)
      .when(!this.revealed, (el) => el.opacity(0))
      .on_item_click((key, cx) => this.clickRow(key, cx, show.find((r) => r.key === key)))
      .on_item_secondary_click((key, _e, cx) => this.copyRow(key, cx));
    const meter = div().absolute().top(0).left(0).right(0).h(0).overflow_hidden()
      .child(v_flex().w_full().children([...todo, ...again].map((r) => div().id("yzc-m-" + r.key + "-" + hash(r.sig)).w_full()
        .on_size_change((s, cx) => {
          const m = this.heights.get(r.key);
          // A row at the end that grows in place keeps the thread at its end (not one being typed
          // out: it keeps its place).
          if (m?.sig === r.sig && this.atBottom() && this.rev?.key !== r.key) this.follow = true;
          this.heights.set(r.key, { h: s.height / zoom, sig: r.sig, row: r, at: Date.now() });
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
      .on_scroll_wheel((_e, cx) => this.checkScroll(cx))
      // The end of a scrollbar drag, wherever it is let go.
      .on_window_mouse_up("left", (_e, cx) => this.checkScroll(cx))
      .child(list)
      .child(meter)
      .child(Scrollbar.vertical("yzc-thread").absolute().inset_0())
      .when(pill, (el) => el.child(h_flex().absolute().bottom(10).left(0).right(0).justify_center()
        .child(h_flex().id("yzc-latest").h(28).px(12).gap(6).items_center().rounded(14).bg(t.popover).border_1().border_color(t.border)
          .text_size(12).text_color(t.foreground).cursor_pointer().hover((s) => s.bg(t.hover))
          .on_click((_e, cx) => { this.scroll.scroll_to_bottom(); this.unseen = false; this.follow = true; cx.notify(); })
          .child(svg(ICON("chevron-down")).size(12)).child(this.unseen ? "New messages" : "Scroll to bottom"))));
  }

  plain(id, text) {
    return TextView.html(id, asHtml(text)).selectable(true);
  }

  markdown(id, text) {
    return TextView.markdown(id, text).selectable(true).raw_html(false);
  }

  // Markdown in pieces a TextView lays out at once (pieces() in mermaid.js), cut once per text.
  md(id, text) {
    let ps = this.cut?.get(text);
    if (!ps) {
      ps = pieces(text);
      this.cut ??= new Map();
      if (this.cut.size > 400) this.cut.clear();
      this.cut.set(text, ps);
    }
    if (ps.length === 1) return this.markdown(id, ps[0]);
    return v_flex().w_full().gap(12).children(ps.map((p, k) => this.markdown(id + "-" + k, p)));
  }

  // While its reply comes: a spinner and what the agent does. No loop (docs/beta2/motion.md:
  // it ignores reduced motion); a spinner only while something loads.
  typing(t) {
    const tools = this.entries.at(-1)?.tools ?? [];
    const word = tools.some((x) => x.s === "run") ? "Working" : "Thinking";
    return h_flex().w_full().h(22).gap(6).items_center().text_size(12.5)
      .child(svg(ICON("spinner")).size(12).text_color(t.working).spin(900))
      .child(div().text_color(t.dim).child(this.agentName()))
      .child(div().text_color(t.muted).frames([word, word + ".", word + "..", word + "..."], 360));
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
      .child(div().p(12).child(this.markdown(id, fenceFor(p.mermaid) + "mermaid\n" + p.mermaid + "\n" + fenceFor(p.mermaid))));
  }

  errorCard(e, t, id) {
    return h_flex().w_full().gap(8).px(12).py(10).items_start().rounded(10).bg(t.blocked + "14").border_1().border_color(t.blocked + "55")
      .child(div().flex_none().pt(1).child(svg(ICON("alert")).size(14).text_color(t.blocked)))
      .child(div().flex_1().min_w(0).text_size(12.5).text_color(t.foreground).child(this.plain(id, e.t ?? "")));
  }

  // ---- above the composer: what the agent asks or shows right now ----

  // A panel the agent opened (/usage, /status, …): its screen text, with the keys it names.
  panelCard(p, t) {
    const mono = settings().font_family;
    const key = (id, label, keys, click) => div().id("yzc-pk-" + id).px(8).h(24).flex().items_center().rounded(6).bg(t.raised)
      .text_size(11.5).text_color(t.foreground).cursor_pointer().hover((s) => s.bg(t.hover))
      .on_click((_e, cx) => { if (click) click(); else this.keys(keys); cx.notify(); }).child(label);
    if (p.auth || p.remaining != null) {
      return h_flex().w_full().items_center().gap(8).px(12).py(8).bg(t.surface).rounded(12)
        .border_1().border_color(t.border).text_size(13).text_color(t.muted)
        .child(div().flex_1().min_w(0).child(p.auth ? "Continue signing in from Terminal." : p.remaining + "% context remaining"))
        .child(p.auth ? key("auth", "Terminal", [], () => this.toTerminal()) : key("close", "Close", ["esc"]));
    }
    const lines = p.lines ?? [];
    // A list with a selected row (/config, a picker): its rows, the selected one marked and in
    // view. Else its text as a code block: monospace, as the screen shows it, and selectable.
    const sel = lines.findIndex((l) => /^\s*[❯›>]\s/.test(l));
    let body;
    if (sel >= 0) {
      // Its first row (tabs, a title) stays; the rest is a window around the selected row.
      const from = Math.max(1, Math.min(sel - PANEL_AROUND, lines.length - 2 * PANEL_AROUND - 1));
      const shown = lines.slice(from, from + 2 * PANEL_AROUND + 1);
      const row = (l, on) => div().w_full().px(6).h(20).flex().items_center().rounded(5).truncate()
        .when(on, (el) => el.bg(t.selected).text_color(t.foreground).font_medium())
        .when(!on, (el) => el.text_color(t.muted))
        .child(on ? l.replace(/^(\s*)[❯›>]/, "$1▸") : l);
      body = v_flex().w_full().p(8).text_size(11.5).when(Boolean(mono), (d) => d.font_family(mono))
        .child(row(lines[0], sel === 0))
        .when(from > 1, (el) => el.child(div().px(6).h(18).text_color(t.dim).child("⋯")))
        .children(shown.map((l, k) => row(l, from + k === sel)))
        .when(from + shown.length < lines.length, (el) => el.child(div().px(6).h(18).text_color(t.dim).child("⋯")));
    } else {
      const text = lines.join("\n");
      body = div().id("yzc-panel").max_h(300).overflow_y_scrollbar().p(12).text_size(11.5).text_color(t.foreground)
        .when(Boolean(mono), (d) => d.font_family(mono))
        .child(this.markdown("yzc-panel-text", fenceFor(text) + "\n" + text + "\n" + fenceFor(text)));
    }
    return v_flex().w_full().rounded(14).bg(t.surface).border_1().border_color(t.border).overflow_hidden()
      .child(body)
      .child(h_flex().flex_wrap().px(10).py(8).gap(6).items_center().border_t_1().border_color(t.border)
        .child(key("up", "↑", ["up"])).child(key("down", "↓", ["down"]))
        .child(key("left", "←", ["left"])).child(key("right", "→", ["right"]))
        .child(key("pgup", "PgUp", ["pageup"])).child(key("pgdn", "PgDn", ["pagedown"]))
        .child(key("tab", "Tab", ["tab"])).child(key("space", "Space", ["space"])).child(key("enter", "Enter", ["enter"]))
        .child(div().id("yzc-panel-hint").flex_1().min_w(0).truncate().px(4).text_size(11).text_color(t.dim)
          .tooltip("With nothing typed in the message box, the arrows, Space, Enter and Esc go to the panel")
          .child(p.hint ?? ""))
        .child(key("esc", "Close", ["esc"], () => this.closePanel())));
  }

  // Close: Esc until the panel is gone. Claude Code's /config takes an Esc for each level it is
  // in (its tabs, a submenu) before the one that closes it. The next Esc goes only once the
  // panel shows the last one taken, so none reaches the agent's input after it closes (two
  // there open Claude Code's rewind).
  closePanel() {
    const t = this.want;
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

  menuView(m, t) {
    const n = m.items.length;
    const from = Math.max(0, Math.min(m.sel - Math.floor(MENU_ROWS / 2), n - MENU_ROWS));
    const rows = m.items.slice(from, from + MENU_ROWS);
    const mono = settings().font_family;
    const heading = m.kind === "at" ? "Files" : m.kind === "skill"
      ? !m.skills ? "Loading skills…" : n ? "Skills · " + n : "No matching skills" : "Commands and skills";
    return v_flex().w_full().p(6).gap(2).rounded(14).bg(t.popover).border_1().border_color(t.border)
      .child(div().px(8).pt(2).pb(4).text_size(11).text_color(t.dim).child(heading))
      .children(rows.map((it, j) => {
        const sel = from + j === m.sel;
        return h_flex().id("yzc-menu-" + (from + j)).px(8).h(30).gap(10).items_center().rounded(8).cursor_pointer()
          .when(sel, (el) => el.bg(t.selected))
          .hover((s) => s.bg(t.hover))
          .on_click((_e, cx) => { this.pick(it); this.input.focus(); cx.notify(); })
          .child(div().flex_none().max_w(Math.min(360, Math.max(90, (this.paneWidth || 480) - 115))).truncate().text_size(12.5).text_color(t.foreground)
            .when(m.kind === "at" && Boolean(mono), (d) => d.font_family(mono)).child(it.label))
          .when(Boolean(it.hint), (el) => el.child(div().flex_none().text_size(11).text_color(t.dim).child(it.hint)))
          .child(div().flex_1().min_w(0).truncate().text_size(11.5).text_color(t.muted).child(it.desc ?? ""))
          .when(it.kind === "skill", (el) => el.child(div().flex_none().px(6).h(16).flex().items_center().rounded(4).bg(t.raised)
            .text_size(10).text_color(t.dim).child("skill")));
      }));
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

  // Draws the chat and its thread again: after anything but the composer's own edits, which
  // leave the thread as it is (a keystroke draws the composer alone).
  redraw(cx) {
    cx.notify();
    this.threadCx?.notify();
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
    const t = palette(theme());
    const p = this.pane();
    const ready = this.conn === "ready" && this.state && AGENTS.has(this.state.agent);
    return v_flex().id("yzc-root").key_context("YzcRoot").size_full().min_h(0).bg(t.background)
      .on_size_change((size, cx) => {
        const zoom = Number(settings().zoom) || 1;
        const w = Math.round(size.width / zoom), h = Math.round(size.height / zoom);
        if (this.paneWidth === w && this.paneHeight === h) return;
        this.paneWidth = w;
        this.paneHeight = h;
        cx.notify();
      })
      .on_drop((event, cx) => this.attach(event.paths, cx))
      .on_action("yzc_terminal", () => this.toTerminal())
      // Esc anywhere in the view: the composer's contexts bind it too, over the text box's own.
      .on_action("yzc_escape", (_e, cx) => { this.escape(); this.redraw(cx); })
      .child(div().h(32).flex_none().w_full().border_b_1().border_color(t.border).child(p ? paneHeader(p, {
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
      }) : h_flex().size_full().px(14).items_center().justify_between().text_size(12.5).text_color(t.muted)
        .child("Chat")
        .child(div().id("yzc-back").px(8).h(22).flex().items_center().rounded(6).cursor_pointer().hover((s) => s.bg(t.hover))
          .on_click((_e, cx) => { this.toTerminal(); this.redraw(cx); }).child("Back to the terminal"))))
      .child(ready ? div().flex_1().min_h(0).w_full().child(this.threadView.cached()) : this.empty(t))
      .child(h_flex().w_full().flex_none().justify_center().px(inset(this.paneWidth)).pb(14).pt(6).child(composer(this, t, Boolean(ready))));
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
