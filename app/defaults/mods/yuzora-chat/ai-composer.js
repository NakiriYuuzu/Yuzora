import { div, svg } from "gpui-kit";
import { h_flex, v_flex, Textarea } from "gpui-base";
import { ChatImage } from "yuzora:chat";
import { icon } from "./ui.js";
import { contextMeter } from "./ai-context-meter.js";
import { modelButton, modelSelector, liveSelector } from "./ai-model-selector.js";
import { selectorKind, isPicture, modelWindow } from "./controls.js";
import { isApproval, toolApproval } from "./ai-tool-approval.js";
import { messageQueue } from "./ai-message-queue.js";

function fileBar(chat, files, t) {
  const item = (f, i) => {
    const picture = isPicture(f);
    return h_flex().id("yzc-file-" + i).max_w("100%").gap(6).pl(5).pr(4).h(34).rounded(10).items_center()
      .bg(t.surface).border_1().border_color(t.border).tooltip(f.path)
      .child(picture ? div().flex_none().size(24).rounded(5).overflow_hidden()
        .child(ChatImage.new("yzc-file-thumb-" + i, { path: f.path, aspect: 1 }).size_full())
        : svg(icon("file")).size(14).text_color(t.violet))
      .child(div().min_w(0).max_w(154).truncate().text_size(12).text_color(t.foreground).child(f.name))
      .when(!picture, (el) => el.child(div().id("yzc-file-mode-" + i).px(5).py(3).rounded(6).text_size(11)
        .bg(t.shell).cursor_pointer().text_color(f.text === undefined ? t.muted : t.violet)
        .tooltip(f.text === undefined ? "Include this file’s text in the message (up to 16 KB)" : "Send the path only")
        .on_click((_e, cx) => chat.toggleContent(f, cx)).child(f.text === undefined ? "Path" : "Text")))
      .child(div().id("yzc-file-remove-" + i).p(4).rounded(8).cursor_pointer().hover((s) => s.bg(t.hover))
        .on_click((_e, cx) => { chat.removeFile(f); cx.notify(); }).child(svg(icon("x")).size(12).text_color(t.muted)));
  };
  return h_flex().w_full().gap(5).px(5).py(6).flex_wrap().children(files.map(item));
}

function toolbar(chat, t, usable) {
  const width = chat.paneWidth || 680;
  const tiny = width < 365;
  const working = Boolean(chat.state?.working) || chat.waiting();
  const typed = Boolean(chat.input.value().trim() || chat.heldText() || chat.files().length);
  const sendable = usable && !chat.staging && !chat.pasting && typed && !chat.state?.prompt && !chat.state?.panel;
  const meter = contextMeter(chat, t, width < 510);
  const control = (id, name, tip, act) => h_flex().id("yzc-" + id).flex_none().size(tiny ? 26 : 32).rounded(16)
    .items_center().justify_center().text_color(t.muted).cursor_pointer().hover((s) => s.bg(t.hover).text_color(t.foreground))
    .tooltip(tip).on_click((_e, cx) => { act(cx); cx.notify(); }).child(svg(icon(name)).size(16));
  const send = h_flex().id("yzc-send").flex_none().h(32).pl(tiny ? 8 : 12).pr(tiny ? 8 : 4).gap(8).items_center().rounded(16)
    .bg(sendable ? t.solid : t.hover).text_color(sendable ? t.solid_foreground : t.dim).text_size(12).font_medium()
    .tooltip("Send (Enter)")
    .when(sendable, (el) => el.cursor_pointer().hover((s) => s.opacity(0.88))
      .on_click((_e, cx) => { chat.sendTyped(); chat.redraw(cx); }))
    .when(!tiny, (el) => el.child("Send"))
    .child(h_flex().size(tiny ? 16 : 24).rounded(12).items_center().justify_center()
      .when(!tiny, (d) => d.bg(sendable ? (t.dark ? "#00000018" : "#ffffff26") : t.shell))
      .child(svg(icon(tiny ? "send" : "return")).size(14)));
  return h_flex().w_full().min_w(0).items_center().gap(2).px(tiny ? 4 : 8).pt(4).pb(8)
    .child(control("attach", "plus", "Attach files · or drop them here", (cx) => chat.attach(null, cx)))
    .when(width >= 235, (el) => el.child(control("at", "at", "Mention a file (@)", () => chat.insert("@"))))
    .when(width >= 430, (el) => el.child(control("slash", "terminal", "Commands and skills (/)", () => chat.slash())))
    .child(modelButton(chat, t, tiny))
    .child(div().flex_1().min_w(0))
    .when(Boolean(meter), (el) => el.child(meter))
    .when(working, (el) => el.child(control("stop", "stop", chat.stoppingNow() ? "Stopping…" : "Stop (Esc)", (cx) => { chat.stop(); chat.redraw(cx); })))
    .when(!working || typed, (el) => el.child(send));
}

function question(chat, p, t) {
  if (isApproval(p)) return toolApproval(chat, p, t);
  const title = selectorKind(p);
  return title ? liveSelector(chat, p, title, t) : messageQueue(chat, p, t);
}

export function composer(chat, t, ready) {
  const m = chat.menu, s = chat.state, files = chat.files();
  const typed = chat.input.value(), held = chat.heldText();
  const prompt = s?.prompt, model = !s?.panel && prompt?.selector === "model";
  const keys = model ? "YzcModel" : m ? "YzcMenu" : !typed && ((s?.panel && !s.panel.auth) || prompt?.selector) ? "YzcPanel" : prompt && !typed ? "YzcPrompt"
    : !typed || chat.step ? "YzcHist" : "YzcComposer";
  let box = v_flex().id("yzc-composer").w_full().rounded(18).border_1()
    .border_color(chat.inputFocused ? t.focus : t.border).bg(t.surface).shadow_sm().key_context(keys)
    .on_action("yzc_menu_up", (_e, cx) => { chat.menuMove(-1); cx.notify(); })
    .on_action("yzc_menu_down", (_e, cx) => { chat.menuMove(1); cx.notify(); })
    .on_action("yzc_menu_pick", (_e, cx) => { chat.pick(chat.menu?.items[chat.menu.sel]); cx.notify(); })
    .on_action("yzc_menu_close", (_e, cx) => { chat.closeMenu(); cx.notify(); })
    .on_action("yzc_hist_prev", (_e, cx) => { chat.recall(-1); cx.notify(); })
    .on_action("yzc_hist_next", (_e, cx) => { chat.recall(1); cx.notify(); });
  for (let n = 1; n <= 9; n++) {
    box = box.on_action("yzc_answer_" + n, (_e, cx) => { chat.answer(n - 1, prompt); cx.notify(); });
  }
  for (const key of ["up", "down", "left", "right", "space", "pageup", "pagedown", "tab"]) {
    box = box.on_action("yzc_panel_" + key, (_e, cx) => {
      if (model) {
        const page = modelWindow(prompt, chat.paneHeight).count;
        chat.moveModel(prompt, { up: -1, down: 1, pageup: -page, pagedown: page, tab: "scope" }[key]);
      } else if (key !== "tab") chat.keys([key]);
      cx.notify();
    });
  }
  box = box.when(!ready, (el) => el.opacity(0.65))
    .when(Boolean(held) || chat.pasting > 0, (el) => el.child(chat.heldView(held, t)))
    .child(Textarea.new(chat.input).w_full().min_h(64).px(16).pt(14).pb(4).border_0().bg("#00000000").text_size(15).text_color(t.foreground))
    .child(toolbar(chat, t, ready && chat.canSend()));
  const options = s?.panel ? chat.panelCard(s.panel, t) : s?.prompt ? question(chat, s.prompt, t) :
    chat.selector ? modelSelector(chat, t) : m?.items.length || m?.kind === "skill" ? chat.menuView(m, t) : null;
  return v_flex().w_full().min_w(0).gap(8)
    .when(model, (el) => el.child(options))
    .when(!model && Boolean(options), (el) => el.child(div().id("yzc-options").w_full().max_h(Math.max(96, Math.min(385, (chat.paneHeight || 720) - 225)))
      .overflow_y_scrollbar().child(options)))
    .when(Boolean(chat.notice), (el) => el.child(h_flex().px(12).py(6).gap(8).items_center().rounded(10).bg(t.warning + "14")
      .text_size(12).text_color(t.warning).child(div().flex_1().min_w(0).child(chat.notice))
      .child(div().id("yzc-notice-x").flex_none().size(18).flex().items_center().justify_center().rounded(5).cursor_pointer()
        .hover((st) => st.bg(t.hover)).tooltip("Dismiss")
        .on_click((_e, cx) => { chat.notice = null; cx.notify(); })
        .child(svg(icon("x")).size(11).text_color(t.muted)))))
    .when(Boolean(chat.toast), (el) => el.child(h_flex().px(12).py(6).rounded(10).bg(t.raised)
      .text_size(12).text_color(t.muted).child(chat.toast?.text ?? "")))
    .child(v_flex().w_full().rounded(22).p(4).bg(t.shell)
      .when(files.length > 0, (el) => el.child(div().id("yzc-files").max_h(92).overflow_y_scrollbar().child(fileBar(chat, files, t))))
      .child(box));
}
