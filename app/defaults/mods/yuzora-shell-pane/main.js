// A pane's header, for the yuzora layout's pane frames. Owned by lane L1.
//   { "tab": "active", "pane": { "header": { "content": { "mod": "yuzora-shell-pane" } } } }
// 28px: the Space's badge, the program's icon, its name, "folder · branch", the agent's
// state (shape and word), the view switch (below), then split / zoom on hover and close. A pane whose agent needs a
// reply gets an amber header (the frame's `blocked` border goes with it). Tool panes
// (mod panes) show the name and icon their mod.json gives the new-pane menu. A pane someone
// named (pane.rename) shows that name.
// Props from the app: { pane, terminal }. Click: focus the pane.
// An agent's terminal pane (an agent yuzora:acp can start, in a local Space) switches to its ACP
// view (the yuzora-acp mod) in the same slot, and back: the other one keeps running, parked.

import { View, div, svg, image } from "gpui-kit";
import { h_flex } from "gpui-base";
import { panes, spaces, terminals, props, run, theme, shared, setShared, nextCommand } from "herdr";
import { t, tokens, panes as toolPanes } from "yuzora:core";
import { spaceBadges } from "yuzora:shell";
import { launcher, status as acpStatus, close as acpClose } from "yuzora:acp";

const STATUS = "mods/yuzora-sidebar-workspace/status";

// Spaces' badges (initial and kept color). The colors live in shared state; a Space seen the
// first time gets one and it's written back, so every mod and every restart agree.
const COLORS = "yuzora.space.colors";
function badgesOf(list) {
  const r = spaceBadges(list.map((s) => ({ id: s.id, name: s.name })), shared(COLORS));
  if (r.changed) setShared(COLORS, r.kept);
  return r.badges;
}

const base = (path) => (path ?? "").replace(/[/\\]+$/, "").split(/[/\\]/).pop() || path;

// The ACP view's session in the status words and shapes agents use.
const ACP_LOOK = { starting: "working", ready: "idle", working: "working", asking: "blocked", ended: "unknown" };

// What the header says about a pane: name, icon and where it is. `acp`: for an ACP view, its
// agent's name and the program its terminal runs (null once that terminal is gone).
export function describe(p, tools, acp) {
  if (p.mod === "yuzora-acp" && acp) {
    const prog = acp.program;
    return { name: p.props?.name || prog?.name || acp.label, icon: prog?.icon ?? null, tint: Boolean(prog?.tint), where: base(p.props?.cwd) };
  }
  if (p.mod) {
    const tool = tools.find((x) => x.mod === p.mod);
    return { name: p.name || (tool?.label ?? p.title ?? p.mod), icon: tool?.icon ?? null, tint: true, where: "" };
  }
  const prog = p.program;
  const name = p.name || ((prog?.agent || prog?.shell) && prog.name) || p.title || prog?.name || "";
  const where = [base(p.cwd), p.branch].filter(Boolean).join(" · ");
  return { name, icon: prog?.icon ?? null, tint: Boolean(prog?.tint), where };
}

// The terminal `id` names, while it runs (parked or not).
const running = (id) => terminals().find((x) => x.id === id || x.address === id) ?? null;

// The view a pane switches to: "acp" (an agent's terminal pane, an agent yuzora:acp can start, in
// a Space on this computer), "terminal" (an ACP view whose terminal runs), "gone" (one whose
// terminal has exited), or null.
function otherView(p, space) {
  if (p.mod === "yuzora-acp") return p.props?.terminal ? (running(p.props.terminal) ? "terminal" : "gone") : null;
  if (p.mod || !p.terminal || !p.program?.agent || !launcher(p.program.key)) return null;
  return space && space.machine == null ? "acp" : null;
}

// Waits for `find` to give something (panes() is live), 3 s at most; null if it never does.
async function until(cx, find) {
  for (let i = 0; i < 100; i++) {
    const found = find();
    if (found) return found;
    await cx.sleep(30);
  }
  return null;
}

// Terminal to ACP view: the view takes the pane's place, the terminal keeps running, parked.
async function toAcp(p, cx) {
  const terminal = p.terminal;
  run("pane.split", { direction: "right", pane: p.pane, mod: "yuzora-acp", props: { terminal, agent: p.program.key, cwd: p.cwd, name: p.name } });
  const view = await until(cx, () => panes().find((x) => x.mod === "yuzora-acp" && x.props?.terminal === terminal));
  if (view) run("pane.focus", { pane: view.pane });
  run("terminal.park", { terminal });
}

// ACP view to terminal: the terminal comes back in the view's place (with its name); the ACP
// session keeps running for the next switch.
async function toTerminal(p, cx) {
  const terminal = p.props.terminal;
  run("pane.focus", { pane: p.pane });
  run("terminal.keep", { terminal, place: "right" });
  const back = await until(cx, () => panes().find((x) => x.terminal === terminal));
  if (!back) return;
  if (p.props.name) run("pane.rename", { pane: back.pane, name: p.props.name });
  run("pane.close", { pane: p.pane });
  run("pane.focus", { pane: back.pane });
}

export default class PaneHeader extends View {
  init(_p, cx) {
    this.hovered = false;
    // "yuzora-shell-pane.toggle_view" (a key in keys.json, or herdr-app do): the focused pane switches view.
    cx.spawn(async (cx) => {
      for (;;) {
        if ((await nextCommand()) !== "toggle_view") continue;
        const p = panes().find((x) => x.pane === props()?.pane);
        if (!p?.focused) continue;
        const view = otherView(p, spaces().find((s) => s.tabs.some((c) => c.id === p.tab)));
        if (view === "acp") await toAcp(p, cx);
        else if (view === "terminal") await toTerminal(p, cx);
      }
    });
  }

  // A button that runs `act(cx)` in a task; none (dimmed, a tooltip) when `act` is null.
  toggle(th, id, icon, tip, act) {
    return div().id(id).size(20).flex_none().flex().items_center().justify_center().rounded(4).text_color(th.dim).tooltip(tip)
      .when(Boolean(act), (el) => el.hover((s) => s.bg(th.hover).text_color(th.foreground))
        .on_click((_e, cx) => { cx.stop_propagation(); cx.spawn(async (cx) => act(cx)); }))
      .when(!act, (el) => el.opacity(0.4))
      .child(svg(icon).size(13));
  }

  // `terminal`: an agent's ACP session there, if one was opened, ends with the pane.
  button(th, id, icon, tip, command, args, terminal) {
    return div().id(id).size(20).flex_none().flex().items_center().justify_center().rounded(4).text_color(th.dim)
      .hover((s) => s.bg(th.hover).text_color(th.foreground)).tooltip(tip)
      .on_click((_e, cx) => { cx.stop_propagation(); if (terminal) acpClose(terminal); run(command, args); })
      .child(svg(icon).size(13));
  }

  render() {
    const th = theme(), tk = tokens();
    const p = panes().find((x) => x.pane === props()?.pane);
    if (!p) return div();
    const sp = spaces();
    const space = sp.find((s) => s.tabs.some((c) => c.id === p.tab));
    const badge = space ? badgesOf(sp)[space.id] : null;
    // An ACP view: its agent, its terminal (parked, or gone), and its session's status.
    const view = otherView(p, space);
    const isAcp = view === "terminal" || view === "gone";
    const parked = isAcp ? running(p.props.terminal) : null;
    const acp = isAcp ? { label: launcher(p.props.agent)?.label ?? p.props.agent, program: parked?.program ?? null } : null;
    const session = isAcp ? acpStatus(p.props.terminal) : null;
    const d = describe(p, p.mod ? toolPanes() : [], acp);
    const st = p.mod ? (session ? ACP_LOOK[session] : null) : p.status;
    const blocked = st === "blocked";
    const look = st ? tk.status[st] ?? tk.status.unknown : null;
    const word = session ? t(`acp.${session}`) : t(`status.${tk.status[st] ? st : "unknown"}`);
    const pane = p.pane;
    return h_flex().id(`pane-head-${pane}`).size_full().min_w(0).pl(8).pr(6).gap(7).items_center()
      .bg(blocked ? tk.status.blocked.header_bg : th.background).border_b(1).border_color(th.divider ?? th.border)
      .text_size(12).text_color(th.foreground)
      .on_hover((hovered, cx) => { this.hovered = hovered; cx.notify(); })
      .on_click(() => run("pane.focus", { pane }))
      .when(Boolean(badge), (el) => el.child(div().size(16).flex_none().rounded(4).bg(badge.color).flex().items_center().justify_center()
        .text_size(9.5).font_bold().text_color(tk.text.on_badge).child(badge.initial)))
      .when(Boolean(d.icon), (el) => el.child(d.tint ? svg(d.icon).size(14).flex_none().text_color(th.muted) : image(d.icon).size(14).flex_none()))
      .child(div().flex_none().max_w(220).truncate().font_semibold().child(d.name || t("shell")))
      .child(div().flex_1().min_w(0).truncate().text_color(th.dim).child(d.where))
      .when(Boolean(look), (el) => el.child(h_flex().flex_none().gap(5).items_center().text_size(11.5).text_color(look.color)
        .child(svg(`${STATUS}/${tk.status[st] ? st : "unknown"}.svg`).size(8).text_color(look.mark))
        .child(word)))
      // The view switch shows always, like close: it says which view this is.
      .when(view === "acp", (el) => el.child(this.toggle(th, `ph-a-${pane}`, "mods/yuzora-shell-pane/acp-view.svg", t("acp.view"), (cx) => toAcp(p, cx))))
      .when(isAcp, (el) => el.child(view === "terminal"
        ? this.toggle(th, `ph-t-${pane}`, "mods/yuzora-shell-pane/terminal-view.svg", t("acp.terminal_view"), (cx) => toTerminal(p, cx))
        : this.toggle(th, `ph-t-${pane}`, "mods/yuzora-shell-pane/terminal-view.svg", t("acp.terminal_gone"), null)))
      .when(this.hovered, (el) => el
        .child(this.button(th, `ph-r-${pane}`, "mods/pane/split-right.svg", t("split_right"), "pane.split", { direction: "right", pane }))
        .child(this.button(th, `ph-d-${pane}`, "mods/pane/split-down.svg", t("split_down"), "pane.split", { direction: "down", pane }))
        .child(this.button(th, `ph-z-${pane}`, `mods/pane/${p.zoomed ? "unzoom" : "zoom"}.svg`, t(p.zoomed ? "unzoom" : "zoom"), "pane.zoom", { pane })))
      .child(isAcp ? this.toggle(th, `ph-x-${pane}`, "mods/pane/close.svg", t("acp.close"), () => this.closeAcp(p))
        : this.button(th, `ph-x-${pane}`, "mods/pane/close.svg", t("close"), "pane.close", { pane }, p.terminal));
  }

  // One pane, two views: closing the ACP view ends its session and its terminal too.
  closeAcp(p) {
    acpClose(p.props.terminal);
    if (running(p.props.terminal)) run("terminal.kill", { terminal: p.props.terminal });
    run("pane.close", { pane: p.pane });
  }
}
