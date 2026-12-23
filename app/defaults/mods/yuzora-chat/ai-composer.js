import { div, svg } from "gpui-kit";
import { h_flex, v_flex, Popup, Textarea } from "gpui-base";
import { settings } from "herdr";
import { ChatImage } from "yuzora:chat";
import { motion } from "yuzora:core";
import { MONO, icon, inset } from "./ui.js";
import { mix, scrollArea } from "./scroll.js";
import { contextMeter } from "./ai-context-meter.js";
import { modelButton, liveSelector } from "./ai-model-selector.js";
import { selectorKind, isPicture, modelWindow, optionAt, takesText } from "./controls.js";
import { ASKS, elapsed } from "./groups.js";
import { toolApproval } from "./ai-tool-approval.js";
import { menuCard, questionCard } from "./ai-question.js";
import { enters } from "./panel.js";

const MENU_ROWS = 7;

// What goes with the message: one row, which scrolls sideways and fades at its end.
function fileBar(chat, files, t) {
  const item = (f, i) => {
    const picture = isPicture(f);
    return h_flex().id("yzc-file-" + i).flex_none().gap(6).pl(8).pr(2).h(28).rounded(8).items_center()
      .bg(t.surface).border_1().border_color(t.border).tooltip(f.path)
      .child(picture ? div().flex_none().size(16)
        .child(ChatImage.new("yzc-file-thumb-" + i, { path: f.path, aspect: 1, fit: "cover", radius: 4 }).size_full())
        : svg(icon("file")).flex_none().size(14).text_color(t.violet))
      .child(div().min_w(0).max_w(144).truncate().text_size(12).text_color(t.foreground).child(f.name))
      .when(!picture, (el) => el.child(div().id("yzc-file-mode-" + i).px(5).py(2).rounded(6).text_size(11)
        .bg(t.shell).cursor_pointer().text_color(f.text === undefined ? t.muted : t.violet)
        .tooltip(f.text === undefined ? "Include this file’s text in the message (up to 16 KB)" : "Send the path only")
        .on_click((_e, cx) => chat.toggleContent(f, cx)).child(f.text === undefined ? "Path" : "Text")))
      .child(h_flex().id("yzc-file-remove-" + i).flex_none().size(24).items_center().justify_center().rounded(6).cursor_pointer().hover((s) => s.bg(t.hover))
        .on_click((_e, cx) => { chat.removeFile(f); cx.notify(); }).child(svg(icon("x")).size(12).text_color(t.muted)));
  };
  // A file just added is brought into view.
  if (files.length > (chat.filesDrawn ?? 0)) chat.filesScroll.scroll_to_item(files.length - 1);
  chat.filesDrawn = files.length;
  const tray = mix(t.background, t.shell), veil = (part) => tray + Math.round(part * 255).toString(16).padStart(2, "0");
  return div().relative().flex_1().min_w(0).h_full()
    .child(h_flex().id("yzc-files").size_full().gap(4).pr(16).items_center().overflow_x_scroll()
      .track_scroll(chat.filesScroll).children(files.map(item)))
    .child(h_flex().absolute().top(0).right(0).w(16).h_full().children([0.2, 0.4, 0.6, 0.8].map((part) => div().w(4).h_full().bg(veil(part)))));
}

// Above the message: its files, or what brings them in, and how long the turn takes.
function contextBar(chat, files, t) {
  const { turn } = chat, room = (chat.paneHeight || 720) >= 460;
  if (!files.length && !room) return null;
  return h_flex().w_full().h(40).pl(files.length ? 4 : 12).pr(12).gap(8).items_center().text_size(12).text_color(t.dim)
    .child(files.length ? fileBar(chat, files, t) : h_flex().flex_1().min_w(0).gap(6).items_center()
      .child(svg(icon("at")).flex_none().size(14).text_color(t.dim))
      .child(div().min_w(0).truncate().child("Type @ to add files, / for commands")))
    .when(Boolean(turn?.from) && !(turn?.to - turn?.from < 1000) && (chat.paneWidth || 680) >= 365, (el) => el.child(turn.to
      ? h_flex().flex_none().gap(4).items_center().text_size(11).text_color(t.muted).child(svg(icon("check")).size(12).text_color(t.muted)).child("Done in " + elapsed(turn.to - turn.from))
      : chat.atWork() === ASKS ? div().flex_none().text_size(11).child("Waiting for you")
        : div().flex_none().font_family(MONO).text_size(11).child("Working · " + elapsed(Date.now() - turn.from))));
}

// One key: it stops the agent, or sends what is written, and says which key does the same.
function sendKey(chat, t, tiny, working, typed, sendable) {
  const stop = working && !typed, line = chat.shiftHeld && typed;
  const [label, cap, width] = line ? ["New line", "⇧↵", 108] : stop ? ["Stop", "esc", 84] : ["Send", "↵", 78];
  const live = stop || sendable;
  const act = (_e, cx) => { if (line) chat.input.replace("\n"); else if (stop) chat.stop(); else chat.sendTyped(); chat.redraw(cx); };
  const base = h_flex().flex_none().h(32).items_center().rounded(16).overflow_hidden()
    .bg(live ? t.solid : t.hover).text_color(live ? t.solid_foreground : t.dim).text_size(12).font_medium()
    .tooltip(stop ? (chat.stoppingNow() ? "Stopping…" : "Stop (Esc)") : "Send (Enter)");
  if (tiny) return base.id("yzc-send").w(32).justify_center()
    .when(live, (el) => el.cursor_pointer().hover((s) => s.opacity(0.88)).on_click(act))
    .child(svg(icon(stop ? "stop" : "send")).size(16));
  return base.id("yzc-send-" + settings().zoom).w(width).pl(12).pr(4).justify_between().transition("width", motion("fast"))
    .when(live, (el) => el.cursor_pointer().hover((s) => s.opacity(0.88)).on_click(act))
    .child(div().flex_none().child(label))
    .child(h_flex().flex_none().h(24).min_w(24).px(cap.length > 1 ? 6 : 0).rounded(12).items_center().justify_center()
      .bg(live ? (t.dark ? "#00000018" : "#ffffff26") : t.shell).text_size(cap === "esc" ? 10.5 : 12).child(cap));
}

function toolbar(chat, t, usable) {
  const width = chat.paneWidth || 680;
  const tiny = width < 365;
  const working = Boolean(chat.state?.working) || chat.waiting();
  const typed = Boolean(chat.input.value().trim() || chat.heldText() || chat.files().length);
  const { prompt } = chat.state ?? {}, free = !prompt || prompt.via === "message" || (takesText(prompt) && Boolean(chat.input.value().trim()));
  const sendable = usable && !chat.staging && !chat.pasting && typed && free && !chat.state?.panel;
  // The width of what stands on both sides of the two buttons that open a panel.
  const edge = inset(width) + 5 + (tiny ? 4 : 8), keys = 1 + (width >= 235) + (width >= 430);
  const compact = width < 510, meter = width < 180 ? null : contextMeter(chat, t, compact, width - edge - (tiny ? 34 : 110) - inset(width));
  // What the model's name can have: nothing pushes the meter or the send key out of the box.
  const most = width - 2 * edge - keys * (tiny ? 28 : 34) - (meter ? compact ? 66 : 112 : 0) - (tiny ? 34 : chat.shiftHeld && typed ? 110 : working && !typed ? 86 : 80);
  const control = (id, name, tip, act) => h_flex().id("yzc-" + id).flex_none().size(tiny ? 26 : 32).rounded(16)
    .items_center().justify_center().text_color(t.muted).cursor_pointer().hover((s) => s.bg(t.hover).text_color(t.strong))
    .tooltip(tip).on_click((_e, cx) => { act(cx); cx.notify(); }).child(svg(icon(name)).size(16));
  return h_flex().w_full().min_w(0).items_center().gap(2).px(tiny ? 4 : 8).pt(4).pb(8)
    .child(control("attach", "plus", "Attach files · or drop them here", (cx) => chat.attach(null, cx)))
    .when(width >= 235, (el) => el.child(control("at", "at", "Mention a file (@)", () => chat.insert("@"))))
    .when(width >= 430, (el) => el.child(control("slash", "terminal", "Commands and skills (/)", () => chat.slash())))
    .child(modelButton(chat, t, tiny, width - edge - keys * (tiny ? 28 : 34) - inset(width), Math.max(26, most)))
    .child(div().flex_1().min_w(0))
    .when(Boolean(meter), (el) => el.child(meter))
    .child(sendKey(chat, t, tiny, working, typed, sendable));
}

// A name with the letters typed so far stronger than the rest.
function matched(label, query, t) {
  const at = query ? label.toLowerCase().indexOf(query.toLowerCase()) : -1, end = at + query.length;
  const part = (s, on) => div().min_w(0).truncate().text_color(on ? t.strong : t.muted).child(s);
  return h_flex().min_w(0).children(at < 0 ? [part(label, true)]
    : [part(label.slice(0, at)), part(label.slice(at, end), true).flex_none(), part(label.slice(end))].filter((_p, i) => [at > 0, true, end < label.length][i]));
}

// The list over the message box that has the arrows, Enter and Esc, or null: nothing else takes them for it.
export function openMenu(chat) {
  const { menu: m, state: s } = chat;
  return m && !s?.prompt && !s?.panel && (m.items.length || m.loading || m.kind === "skill") ? m : null;
}

// Files for @, commands and skills for / and $: rows around the selected one.
function contextMenu(chat, m, t) {
  const n = m.items.length, at = m.kind === "at";
  // The pane without its header, the message box, and the list's own heading and edges.
  const room = (chat.paneHeight || 720) - 33 - (chat.boxHeight || 150) - 20 - 46 - (chat.notice ? (chat.noticeHeight || 30) + 8 : 0), foot = room >= 3 * 40 + 28;
  const fit = Math.max(1, Math.min(MENU_ROWS, Math.floor((room - (foot ? 28 : 0)) / 40)));
  const from = Math.max(0, Math.min(m.sel - Math.floor(fit / 2), n - fit));
  const heading = at ? m.loading ? "Reading the folder…" : "Add context" : m.kind === "skill" ? !m.skills ? "Loading skills…" : n ? "Skills" : "No matching skills" : "Commands and skills";
  const query = chat.input.value().slice(m.start + 1, m.end);
  const key = (caps, what) => h_flex().gap(4).items_center().children(caps.map((cap) => h_flex().h(16).min_w(16).px(4).items_center().justify_center()
    .rounded(4).bg(t.hover).text_size(10).text_color(t.muted).child(cap))).child(what);
  const width = chat.boxWidth || Math.max(1, (chat.paneWidth || 680) - 2 * inset(chat.paneWidth));
  return v_flex().id("yzc-context-menu").w(width).p(4).rounded(16).bg(t.popover).border_1().border_color(t.border).shadow_lg()
    .child(h_flex().h(26).px(10).items_center().text_size(11).text_color(t.dim).child(div().flex_1().child(heading))
      .when(n > fit, (el) => el.child(div().child((m.sel + 1) + "/" + n))))
    .children(m.items.slice(from, from + fit).map((it, j) => {
      const on = from + j === m.sel;
      return h_flex().id("yzc-menu-" + (from + j)).w_full().h(40).px(10).gap(10).items_center().rounded(12).cursor_pointer()
        .when(on, (el) => el.bg(t.raised)).hover((s) => s.bg(t.raised))
        .on_click((_e, cx) => { chat.pick(it); chat.input.focus(); cx.notify(); })
        .child(svg(icon(at ? it.kind === "dir" ? "folder" : "file" : it.kind === "skill" ? "sparkle" : "terminal")).flex_none().size(16).text_color(on ? t.violet : t.dim))
        .child(div().flex_none().max_w(at ? width - 60 : Math.max(90, Math.min(360, width - 140))).text_size(14).child(matched(it.label, query, t)))
        .when(Boolean(it.hint), (el) => el.child(div().flex_none().text_size(12).text_color(t.dim).child(it.hint)))
        .child(div().flex_1().min_w(0).truncate().text_size(12).text_color(t.dim).child(it.desc ?? ""));
    }))
    .when(n > 0 && foot, (el) => el.child(h_flex().mt(4).pt(6).pb(4).px(10).gap(12).items_center().border_t_1().border_color(t.border).text_size(11).text_color(t.dim)
      .child(key(["↑", "↓"], "to move")).child(key(["↵"], at ? "to add" : "to choose")).child(key(["esc"], "to close"))));
}

// What waits for the person, by the kind the sidecar read, never by its words.
function dialog(chat, p, t) {
  switch (p.kind) {
    case "approval": return toolApproval(chat, p, t);
    case "question": return questionCard(chat, p, t);
    case "menu": return menuCard(chat, p, t);
    default: return liveSelector(chat, p, selectorKind(p) ?? "Choose", t);
  }
}

// The key context the message box is in: what the arrows, Space, the digits and Esc do.
function keysFor(chat, typed) {
  const { state: s } = chat, p = s?.panel ? null : chat.asks.shown();
  // The picker's search box sits inside the message box: these names bind nothing there.
  if (chat.picker.open) return "YzcPicking";
  if (!s?.panel && p?.kind === "model") return "YzcModel";
  if (openMenu(chat)) return "YzcMenu";
  if (typed) return chat.step ? "YzcHist" : "YzcComposer";
  if ((s?.panel && !s.panel.auth) || p?.kind === "effort" || p?.kind === "menu") return "YzcPanel";
  // A digit is bound only while it is one of the options: any other is text.
  if (p) return ["YzcPrompt", p.multi && "YzcMulti", p.page && "YzcPaged", ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => optionAt(p.options ?? [], n) >= 0 && "Yzc" + n)].filter(Boolean).join(" ");
  return "YzcHist";
}

const lowBox = (chat) => Boolean(chat.state?.prompt) && (chat.paneHeight || 720) < 300;

// How many lines the message may show, so that its keys stay in the pane, with a strip of the card or the thread over it.
export function boxRows(chat) {
  const height = chat.paneHeight || 720, around = lowBox(chat) ? 24 : height < 460 ? 84 : 124;
  return Math.max(1, Math.min(8, Math.floor((height - 33 - 20 - 46 - around - (chat.notice ? (chat.noticeHeight || 30) + 8 : 0)) / 23)));
}

export function composer(chat, t, ready) {
  const m = openMenu(chat), s = chat.state, files = chat.files();
  chat.picker.sync();
  const typed = chat.input.value(), held = chat.heldText(), hint = chat.hint();
  const prompt = s?.prompt, model = !s?.panel && prompt?.kind === "model";
  // One line and no keys under it, where a card needs the room.
  const low = lowBox(chat), top = low ? 6 : 14;
  let box = v_flex().id("yzc-composer").w_full().rounded(18).border_1()
    .border_color(chat.inputFocused ? t.focus : t.border).bg(t.surface).shadow_sm().key_context(keysFor(chat, typed))
    .on_modifiers_changed((e, cx) => {
      if (Boolean(chat.shiftHeld) === e.modifiers.shift) return;
      chat.shiftHeld = e.modifiers.shift;
      cx.notify();
    })
    .on_action("yzc_send", (_e, cx) => { chat.submit(cx); })
    .on_action("yzc_menu_up", (_e, cx) => { chat.menuMove(-1); cx.notify(); })
    .on_action("yzc_menu_down", (_e, cx) => { chat.menuMove(1); cx.notify(); })
    .on_action("yzc_menu_pick", (_e, cx) => { chat.pick(chat.menu?.items[chat.menu.sel]); cx.notify(); })
    .on_action("yzc_menu_close", (_e, cx) => { chat.closeMenu(); cx.notify(); })
    .on_action("yzc_hist_prev", (_e, cx) => { chat.recall(-1); cx.notify(); })
    .on_action("yzc_hist_next", (_e, cx) => { chat.recall(1); cx.notify(); });
  for (let n = 1; n <= 9; n++) {
    box = box.on_action("yzc_answer_" + n, (_e, cx) => {
      const i = optionAt(chat.asks.shown()?.options ?? [], n);
      if (i >= 0) chat.asks.press(i);
      cx.notify();
    });
  }
  for (const key of ["up", "down", "left", "right", "space", "pageup", "pagedown", "tab"]) {
    box = box.on_action("yzc_panel_" + key, (_e, cx) => {
      const { panel } = chat.state ?? {};
      // Space ticks what is marked, as Enter opens it.
      if (panel) { if ((key !== "space" || enters(panel)) && chat.field.up()) chat.field.press(key); }
      else if (model && (key === "left" || key === "right")) chat.keys([key]);
      else if (model) {
        const page = modelWindow(prompt, chat.paneHeight).count;
        chat.moveModel(prompt, { up: -1, down: 1, pageup: -page, pagedown: page, tab: "scope" }[key]);
      } else if (key !== "tab") chat.keys([key]);
      cx.notify();
    });
  }
  box = box.when(!ready, (el) => el.opacity(0.65))
    .when(Boolean(held) || chat.pasting > 0, (el) => el.child(chat.heldView(held, t)))
    // The box can't be given other words for when it is empty, so they are drawn over it.
    .child(div().relative().w_full()
      .child(Textarea.new(chat.input).w_full().min_h(low ? 34 : 64).px(16).pt(top).pb(4).border_0().bg("#00000000").text_size(15).text_color(t.foreground))
      .when(Boolean(hint), (el) => el.child(div().absolute().top(top).left(16).right(16).truncate().text_size(15).text_color(t.dim).child(hint))))
    .when(!low, (el) => el.child(toolbar(chat, t, ready && chat.canSend())));
  const options = s?.panel ? chat.panelCard(s.panel, t) : prompt ? dialog(chat, prompt, t) : null;
  const bar = contextBar(chat, files, t);
  // These keep their own scroll areas inside, so their keys and answers never scroll away.
  const whole = model || Boolean(s?.panel) || ["question", "approval", "menu"].includes(prompt?.kind);
  if (!chat.notice) chat.noticeHeight = 0;
  return v_flex().relative().w_full().min_w(0).gap(8)
    .when(whole, (el) => el.child(options))
    .when(!whole && Boolean(options), (el) => el.child(scrollArea("yzc-options", Math.max(96, Math.min(385, (chat.paneHeight || 720) - 225)), div().child(options))))
    .when(Boolean(chat.notice), (el) => el.child(h_flex().id("yzc-notice").on_size_change((size, cx) => {
      const h = Math.round(size.height / (Number(settings().zoom) || 1));
      if (chat.noticeHeight === h) return;
      chat.noticeHeight = h;
      cx.notify();
    }).px(12).py(6).gap(8).items_center().rounded(10).bg(t.warning + "14")
      .text_size(12).text_color(t.warning).child(div().flex_1().min_w(0).child(chat.notice))
      .child(div().id("yzc-notice-x").flex_none().size(18).flex().items_center().justify_center().rounded(5).cursor_pointer()
        .hover((st) => st.bg(t.hover)).tooltip("Dismiss")
        .on_click((_e, cx) => { chat.notice = null; cx.notify(); })
        .child(svg(icon("x")).size(11).text_color(t.muted)))))
    // Over the thread's end, so that nothing moves for it.
    .when(Boolean(chat.toast), (el) => el.child(h_flex().absolute().bottom_full().left(0).right(0).pb(8).justify_center()
      .child(div().px(12).py(6).rounded(14).bg(t.raised).border_1().border_color(t.border).shadow_md().text_size(12).text_color(t.muted).child(chat.toast?.text ?? ""))))
    .child(v_flex().id("yzc-box").relative().w_full().rounded(22).p(4).bg(t.shell)
      .on_size_change((size, cx) => {
        const [w, h] = [size.width, size.height].map((n) => Math.round(n / (Number(settings().zoom) || 1)));
        if (chat.boxHeight === h && chat.boxWidth === w) return;
        chat.boxHeight = h;
        chat.boxWidth = w;
        cx.notify();
      })
      .when(Boolean(bar), (el) => el.child(bar))
      .child(box)
      // Not a Popover: that takes the keyboard from the message box, where the arrows and Enter act on this list.
      .when(Boolean(m), (el) => el.child(Popup.new("yzc-menu-pop", div().w_full().h(0)).anchor("bottom_left").absolute().top(0).left(0).right(0)
        .content(div().pb(8).child(contextMenu(chat, m, t))))));
}
