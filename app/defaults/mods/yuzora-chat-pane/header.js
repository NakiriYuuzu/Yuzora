// The per-pane chat surface and legacy terminal header share the same strip.
// Kept in both mods' folders, byte for byte (crates/yuzora-chat/tests/mods.rs checks).
import { div, svg, image } from "gpui-kit";
import { h_flex } from "gpui-base";
import { panes, theme, home, layout, shared, setShared, window } from "herdr";

const ICON = (name) => "mods/yuzora-chat/icons/" + name + ".svg";

/** Herdr program keys whose sessions the chat can read. */
export const CHATTABLE = new Set(["antigravity", "claude", "codex", "pi"]);

/** An agent the chat can read, here or in a Space on another machine (read there through herdr-core). */
export function chattable(p) {
  return Boolean(p?.terminal) && CHATTABLE.has(p.program?.key);
}

const FACES = "yuzora-chat.faces";

/** Full addresses of terminals showing Chat, independent of tab focus or zoom. */
export function chatFaces() {
  const v = shared(FACES);
  return Array.isArray(v) ? v : [];
}

export function setChatFace(terminal, on) {
  const live = new Set(panes().map((x) => x.terminal));
  const next = chatFaces().filter((t) => t !== terminal && live.has(t));
  if (on) next.push(terminal);
  setShared(FACES, next);
}

function findNode(n, id) {
  if (!n || typeof n !== "object") return null;
  if (n.id === id) return n;
  for (const c of n.children ?? []) {
    const f = findNode(c, id);
    if (f) return f;
  }
  return null;
}

/** Visibility for personal copies of the previous stack-based layout. */
export function chatShown() {
  let v = null;
  try { v = findNode(layout(), "view"); } catch {}
  return !v || v.active === "chat";
}

function icon(p, size, color) {
  if (!p?.icon) return null;
  return p.tint ? svg(p.icon).size(size).flex_none().text_color(color) : image(p.icon).w(size).h(size).flex_none();
}

// The folder under ~ when it is in home: a Windows home ("C:\\Users\\me") in any case and
// with either slash.
function folder(cwd) {
  if (!cwd) return "";
  const h = (home() || "").replace(/[\\/]+$/, "");
  if (!h) return cwd;
  const win = /^[A-Za-z]:|^\\\\/.test(h);
  const norm = s => s.replace(/\\/g, "/").toLowerCase();
  const head = cwd.slice(0, h.length), rest = cwd.slice(h.length);
  const same = win ? norm(head) === norm(h) : head === h;
  return same && (rest === "" || rest[0] === "/" || (win && rest[0] === "\\")) ? "~" + rest : cwd;
}

function programInk(theme, background) {
  const rgb = [1, 3, 5].map(i => parseInt(background.slice(i, i + 2), 16));
  const linear = channel => {
    const srgb = channel / 255;
    return srgb <= 0.04045 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4;
  };
  const light = 0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2]);
  const black = (light + 0.05) / 0.05;
  const white = 1.05 / (light + 0.05);
  const ink = black >= white ? 0 : 255;
  const mix = weight => "#" + rgb.map(channel =>
    Math.round(channel + (ink - channel) * weight).toString(16).padStart(2, "0")
  ).join("");
  const foreground = mix(1);
  return {
    ...theme, foreground, muted: foreground, dim: mix(0.78), hover: mix(0.12),
    accent: foreground, working: foreground, blocked: foreground, done: foreground,
  };
}

/**
 * The header for pane `p` (an entry of panes()).
 * o.face: "terminal" | "chat", which face is showing.
 * o.hovered: whether to show the split / zoom / close buttons. Their room is kept either
 *   way, so nothing in the strip moves when the pointer comes in (the toggle moving under
 *   the pointer used to land clicks on Split or Close).
 * o.on: { hover(bool, cx), face(name), split(direction), zoom(), close(), focus() }.
 * o.chat: whether the Chat | Terminal toggle shows (the program has a session the chat reads).
 */
export function paneHeader(p, o) {
  const width = o.width || 680;
  const compact = width < 450, small = width < 355;
  const base = theme();
  const background = o.face === "terminal" ? p.program_background : null;
  const t = background ? programInk(base, background) : base;
  const all = panes();
  // A program that sets no title leaves the terminal's address ("t16"): that isn't a name.
  const title = p.title && p.title !== p.terminal && !/^t\d+$/.test(p.title) ? p.title : null;
  const name = p.name || ((p.program?.agent || p.program?.shell) && p.program.name) || title || p.program?.name || "terminal";
  const lit = p.focused || o.face === "chat";
  const pic = icon(p.program, 14, lit ? t.foreground : t.dim);
  const st = p.status;
  const id = (s) => "ph-" + s + "-" + p.pane + "-" + o.face;
  const button = (key, glyph, tip, act) => !o.hovered ? div().flex_none().size(20)
    : div().id(id(key)).flex_none().p(3).rounded(4).text_color(t.dim)
      .hover((s) => s.bg(t.hover).text_color(t.foreground)).tooltip(tip)
      .on_click((_e, cx) => { cx.stop_propagation(); act(); })
      .child(svg("mods/pane/" + glyph + ".svg").size(14));
  // The chat's own key back to the terminal (yuzora-chat/main.js binds it while the chat has focus).
  const back = window()?.platform === "macos" ? "⌘⇧J" : "Ctrl+Shift+J";
  const segment = (face, glyph, label) => {
    const on = o.face === face;
    return h_flex().id(id("seg-" + face)).h(20).px(small ? 5 : 7).gap(5).items_center().rounded(5).text_size(11).font_medium()
      .when(on && small, (el) => el.tooltip(label))
      .when(on, (el) => el.bg(t.background === base.background ? t.raised : t.hover).text_color(t.foreground))
      .when(!on, (el) => el.text_color(t.dim).cursor_pointer().hover((s) => s.text_color(t.foreground))
        .tooltip(face === "terminal" ? "Switch to the terminal (" + back + ")" : "Switch to the chat")
        .on_click((_e, cx) => { cx.stop_propagation(); o.on.face(face); }))
      .child(svg(ICON(glyph)).size(12)).when(!small, (el) => el.child(label));
  };
  return h_flex()
    .id(id("head"))
    .size_full()
    .px(small ? 6 : compact ? 8 : 14)
    .gap(small ? 4 : compact ? 5 : 8)
    .items_center()
    .when(!background, (el) => el.bg(t.background))
    .text_size(12.5)
    .on_hover((hovered, cx) => o.on.hover(hovered, cx))
    .on_click(() => o.on.focus())
    .when(Boolean(pic), (el) => el.child(div().flex_none().opacity(lit || background ? 1 : 0.6).child(pic)))
    .child(div().min_w(0).truncate().max_w(260).font_medium().text_color(lit ? t.foreground : t.muted).child(name))
    .when(p.zoomed, (el) => el.child(h_flex().id(id("zoomed")).flex_none().h(20).px(7).gap(5).items_center().rounded(6)
      .bg(t.accent + "24").text_size(11).font_medium().text_color(t.accent).cursor_pointer()
      .hover((s) => s.bg(t.accent + "38")).tooltip("Show all panes")
      .on_click((_e, cx) => { cx.stop_propagation(); o.on.zoom(); })
      .child(svg("mods/pane/unzoom.svg").size(12))
      .when(!compact, (d) => d.child("Zoomed · " + all.filter((x) => x.tab === p.tab).length + " panes"))))
    .child(div().flex_1().min_w(0).truncate().text_color(t.dim)
      .when(!compact, (el) => el.child(p.branch ? folder(p.cwd) + " · " + p.branch : folder(p.cwd))))
    .when(st === "working", (el) => el.child(svg("mods/workspace-chrome/spinner.svg").size(12).flex_none().text_color(t.working).spin(900)))
    .when(st === "blocked" && compact, (el) => el.child(div().size(7).flex_none().rounded(4).bg(t.blocked)))
    .when(st === "blocked" && !compact, (el) => el.child(div().flex_none().px(6).h(18).flex().items_center().rounded(5).bg(t.blocked + "26").text_size(10.5).font_semibold().text_color(t.blocked).child("Needs you")))
    .when(st === "done", (el) => el.child(div().size(7).flex_none().rounded(4).bg(t.done)))
    .when(o.chat, (el) => el.child(h_flex().flex_none().p(2).gap(2).rounded(7).border_1().border_color(t.dim + "40")
      .child(segment("chat", "chat", "Chat"))
      .child(segment("terminal", "terminal", "Terminal")))
      .when(!compact, (d) => d.child(div().flex_none().w(1).h(14).bg(t.dim + "40"))))
    .child(h_flex().flex_none().gap(2).items_center()
      .when(width >= 200, (el) => el.child(button("r", "split-right", "Split right", () => o.on.split("right")))
        .child(button("d", "split-down", "Split down", () => o.on.split("down"))))
      .child(button("z", p.zoomed ? "unzoom" : "zoom", p.zoomed ? "Show all panes" : "Zoom", () => o.on.zoom()))
      .child(button("x", "close", "Close", () => o.on.close())));
}
