// Pieces every Yuzora settings page draws with, in the settings dialog's look
// (frame/settings): a scrolling page, headings, rows, buttons, notes.
// Each yuzora-settings-* mod keeps its own copy with the pieces it uses: a mod imports only its own folder.

import { div, svg } from "gpui-kit";
import { v_flex, h_flex, Input } from "gpui-base";

const CLEAR = "#00000000";

export function title(th, text, about) {
  return v_flex()
    .pb(10)
    .gap(4)
    .child(div().text_size(17).font_semibold().text_color(th.foreground).child(text))
    .when(Boolean(about), (el) => el.child(div().text_size(12.5).line_height("18px").text_color(th.dim).child(about)));
}

/** kind: "plain" (default), "primary", "danger"; disabled draws it dim and ignores clicks. */
export function button(th, id, label, onClick, kind = "plain", disabled = false) {
  const primary = kind === "primary";
  const danger = kind === "danger";
  return div()
    .id(id)
    .px(11)
    .py(4)
    .rounded(7)
    .border_1()
    .border_color(primary ? th.accent : danger ? th.ansi1 : th.border)
    .bg(primary ? th.accent : th.raised)
    .text_size(12.5)
    .text_color(primary ? th.accent_foreground : danger ? th.ansi1 : th.foreground)
    .when(disabled, (el) => el.opacity(0.45))
    .when(!disabled, (el) => el.cursor_pointer().hover((s) => (primary ? s.opacity(0.9) : s.bg(th.hover))).on_click(onClick))
    .child(label);
}

/** A small label: source, state. */
export function badge(th, text, color) {
  return div().px(6).py(1).rounded(4).border_1().border_color(color ?? th.border).text_size(11).text_color(color ?? th.muted).child(text);
}

/** tone: "error", "warning", "ok", or muted. */
export function note(th, text, tone) {
  const color = tone === "error" ? th.ansi1 : tone === "warning" ? th.blocked : tone === "ok" ? th.ansi2 : th.dim;
  return div().text_size(12).line_height("17px").text_color(color).child(text);
}

export function spinner(th) {
  return svg("mods/workspace-chrome/spinner.svg").size(12).text_color(th.working).spin(900);
}

/** A labeled input: the label over it, a hint (or problem) under it. */
export function field(th, label, control, hint, tone) {
  return v_flex()
    .gap(4)
    .child(div().text_size(12).text_color(th.muted).child(label))
    .child(control)
    .when(Boolean(hint), (el) => el.child(note(th, hint, tone)));
}

/** An Input in the dialog's frame. */
export function input(th, state, focused, mono) {
  return Input.new(state)
    .h(30)
    .px(10)
    .rounded(7)
    .border_1()
    .border_color(focused ? th.accent : th.input)
    .bg(th.background)
    .text_size(13)
    .text_color(th.foreground)
    .when(Boolean(mono), (el) => el.font_family(mono));
}

/** A clickable line in a list. */
export function item(th, id, on, onClick, child) {
  return h_flex()
    .id(id)
    .w_full()
    .gap(10)
    .px(10)
    .py(7)
    .items_center()
    .rounded(7)
    .cursor_pointer()
    .bg(on ? th.raised : CLEAR)
    .hover((s) => s.bg(th.raised))
    .on_click(onClick)
    .child(child);
}
