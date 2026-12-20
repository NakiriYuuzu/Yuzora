import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { icon } from "./ui.js";
import { effortCommand, modelWindow } from "./controls.js";

function glyph(name, color) {
  return svg(icon(name)).size(14).flex_none().text_color(color);
}

export function modelButton(chat, t, tiny) {
  const s = chat.state;
  const name = s?.screen?.model || s?.model || "Model";
  const effort = s?.screen?.effort || s?.effort;
  return h_flex().id("yzc-model").min_w(0).flex_shrink_1().max_w(330).h(32).px(tiny ? 5 : 9).gap(6).rounded(16).items_center()
    .text_color(t.foreground).cursor_pointer().hover((el) => el.bg(t.hover))
    .when(chat.selector, (el) => el.bg(t.hover))
    .tooltip(name + (effort ? " · " + effort : "") + " · Change model or reasoning effort")
    .on_click((_e, cx) => {
      if (!chat.canSend()) chat.notice = "Connect to an agent first.";
      else if (s.prompt?.selector) chat.keys(["esc"]);
      else if (s.prompt || s.panel) chat.notice = "Close the current menu before changing models.";
      else if (chat.waiting()) chat.notice = "Wait for the current turn to finish before changing models.";
      else { chat.notice = null; chat.closeMenu(); chat.selector = !chat.selector; chat.input.focus(); }
      cx.notify();
    })
    .child(glyph("sparkle", t.muted))
    .when(!tiny, (el) => el.child(div().min_w(0).truncate().text_size(12).font_medium().child(name)))
    .when(!tiny && chat.paneWidth >= 550, (el) => el.child(glyph("effort", t.dim))
      .child(div().flex_none().text_size(12).text_color(t.muted).child(effort || "Thinking")))
    .when(!tiny || chat.paneWidth >= 235, (el) => el.child(glyph(chat.selector ? "chevron-down" : "chevron-right", t.dim)));
}

// The menu is scoped to this composer and keeps its unsent text. The CLI's
// picker, when open, supplies the actual models and their descriptions.
export function modelSelector(chat, t) {
  const s = chat.state, effort = effortCommand(s?.agent);
  if (!effort) return div();
  const level = s.screen?.effort || s.effort;
  const action = (id, glyphName, name, detail, command) =>
    h_flex().id("yzc-change-" + id).w_full().gap(10).px(10).py(8).rounded(12).items_center().cursor_pointer()
      .hover((el) => el.bg(t.hover)).on_click((_e, cx) => { chat.configure(command); cx.notify(); })
      .child(glyph(glyphName, t.muted))
      .child(v_flex().flex_1().min_w(0).gap(2)
        .child(div().truncate().text_color(t.foreground).text_size(14).child(name))
        .child(div().truncate().text_color(t.dim).text_size(12).child(detail)))
      .child(glyph("chevron-right", t.dim));
  return v_flex().id("yzc-selector").w_full().max_w(320).p(4).rounded(16).border_1().border_color(t.border).bg(t.popover).shadow_md()
    .child(action("model", "sparkle", s.screen?.model || s.model || "Select model", "Choose from " + chat.agentName() + " models", "/model"))
    .child(div().mx(6).my(4).h(1).bg(t.border))
    .child(action("effort", "effort", "Reasoning effort" + (level ? " · " + level : ""),
      effort === "/model" ? "Choose a model, then the effort" : "Choose a supported level", effort));
}

function track(chat, p, t) {
  return h_flex().mx(6).mb(6).p(2).rounded(16).gap(2).items_center().bg(t.shell)
    .children(p.options.map((label, i) => {
      const level = label.replace(/^[✓✔]\s*/, "").split(/\s/)[0];
      return h_flex().id("yzc-level-" + i).h(28).flex_1().min_w(0).justify_center().items_center().rounded(14)
        .when(i === p.sel, (d) => d.bg(t.surface).shadow_sm()).text_color(i === p.sel ? t.foreground : t.muted)
        .hover((d) => d.bg(t.hover)).cursor_pointer().tooltip(label)
        .on_click((_e, cx) => { chat.answer(i, p); cx.notify(); })
        .child(div().text_size(11).truncate().child(level === "minimal" ? "min" : level));
    }));
}

export function liveSelector(chat, p, title, t) {
  const model = p.selector === "model";
  const { start, count } = model ? modelWindow(p, chat.paneHeight) : { start: 0, count: p.options.length };
  const slider = (p.track || p.q === "Thinking Level") && (chat.paneWidth || 500) >= 48 * p.options.length + 50;
  const step = (key, label, delta) => div().id("yzc-picker-" + key).px(7).py(3).rounded(8).cursor_pointer()
    .hover((d) => d.bg(t.hover)).on_click(() => model ? chat.moveModel(p, delta) : chat.keys([key])).child(label);
  const choice = (label, j) => {
    const disclosure = j === p.disclosure;
    const [name, ...rest] = label.replace(/[✓✔]/g, "").trim().replace(/^[▸▾]\s*/, "").replace(/ (\[[^\]]+\])$/, "  $1").split(/\s{2,}/);
    const symbol = disclosure ? (label.startsWith("▾") ? "chevron-down" : "chevron-right") : model ? "sparkle" : "effort";
    return h_flex().id("yzc-opt-" + j).w_full().gap(10).px(10).py(8).rounded(12).tooltip(label)
      .when(model, (d) => d.h(46).flex_none().py(4))
      .items_center().cursor_pointer().when(p.sel === j, (d) => d.bg(t.shell)).hover((d) => d.bg(t.hover))
      .on_click((_e, cx) => { chat.answer(j, p); cx.notify(); })
      .child(glyph(symbol, t.muted))
      .child(v_flex().min_w(0).flex_1().gap(2)
        .child(div().truncate().text_size(13).font_medium().text_color(t.foreground).child(name))
        .when(rest.length > 0, (d) => d.child(div().truncate().text_size(12).text_color(t.dim).child(rest.join(" ")))))
      .when(!disclosure && p.sel === j, (d) => d.child(glyph("check", t.foreground)));
  };
  return v_flex().w_full().max_w(model ? 368 : 320).gap(1).p(4).rounded(16).bg(t.popover).border_1().border_color(t.border).shadow_md()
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
    .when(!slider, (d) => d.children(p.options.slice(start, start + count).map((label, i) => choice(label, start + i))));
}
