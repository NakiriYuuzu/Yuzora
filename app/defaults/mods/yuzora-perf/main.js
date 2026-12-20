// Resource usage at the bottom of the right dock, with a horizontal
// version for a status bar or a layout that places the monitor itself.
// Owned by lane L8.
// The chip shows this computer's Yuzora (the app, its herdr-core, the tools it starts) as
// "{cpu}% · {memory}MB", with ⚠ while sampling has trouble; a press opens the details above it,
// right edges aligned (also "yuzora-perf.toggle"). yuzora:perf samples on a worker thread; this mod
// polls every 2 s and draws.

import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex, Popover, ToggleGroup, Toggle } from "gpui-base";
import { theme, window, settings, shared, nextCommand, props } from "herdr";
import { t, tokens, motion } from "yuzora:core";
import { state, tick } from "yuzora:perf";
import { rail, uptimeCard } from "./uptime-card.js";

const ICONS = "mods/yuzora-perf";
const CATEGORIES = [
  { id: "app", icon: `${ICONS}/app-window.svg` },
  { id: "core", icon: "mods/workspace-chrome/terminal.svg" },
  { id: "tools", icon: `${ICONS}/wrench.svg` },
];
const MONO = "JetBrains Mono";
// A bar animates only in pixels, so its track's width is known here: the panel's, less its two borders, the list's 12 px
// padding and the row's 4 px, on each side (a test paints it and compares).
const PANEL_W = 420;

const mb = (bytes) => bytes / 1_000_000;
const one = (n) => (Number.isFinite(n) ? n.toFixed(1) : "—");
const processes = (count) => (count === 1 ? t("process_one") : t("process_other", { count }));

export default class Perf extends View {
  init(_props, cx) {
    this.bar = props()?.bar ?? null;
    this.dock = props()?.dock === "bar";
    this.state = state();
    this.open = false;
    this.selection = {};
    this.showNotes = false;
    this.sort = "memory";
    this.poll(cx);
    cx.timer.every(2000, (cx) => this.poll(cx));
    // "yuzora-perf.toggle" (a key in keys.json, or herdr-app do) opens or closes the details.
    cx.spawn(async (cx) => {
      for (;;) {
        if ((await nextCommand()) !== "toggle") continue;
        this.open = !this.open;
        this.selection = {};
        cx.notify();
      }
    });
  }

  // Sampled while the window is in front; otherwise the poll counts as skipped.
  poll(cx) {
    if (this.busy) return;
    this.busy = true;
    const focused = Boolean(window()?.active);
    cx.spawn(async (cx) => {
      try { this.state = await tick(focused); } catch { this.state = state(); }
      this.busy = false;
      cx.notify();
    });
  }

  // What the bar around the chip paints, so the two read as one bar. k scales the chip: win98's taskbar keeps its
  // size in Win98 pixels at any zoom, so zoomed in the chip keeps its size too and never outgrows the taskbar;
  // zoomed out it shrinks with the window and still fits the room the window gives it.
  face(th) {
    if (this.bar === "win98") {
      const u = (shared("win98.scale") === 2 ? 2 : 1) / (Number(settings()?.zoom) || 1);
      return { k: Math.min(1, u), bg: "#c0c0c0", edge: [[u, "#dfdfdf"], [u, "#ffffff"]], size: 11, text: "#000000" };
    }
    // Any other bar: as herdr's own status bar (workspace-status) paints.
    if (this.bar) return { k: 1, bg: th.chrome, edge: [[1, th.border]], size: 11.8, text: th.muted };
    // A block of the layout (yuzora's status bar): as yuzora-statusbar beside it.
    return { k: 1, bg: th.chrome, edge: [[1, th.divider ?? th.border]], size: 11.5, text: th.muted };
  }

  render() {
    const th = theme(), tk = tokens();
    const f = this.face(th), k = f.k;
    const { snapshot: snap, health: h } = this.state;
    const trouble = h.failures + h.empty;
    const warn = trouble > 0 || (snap !== null && snap.core_pid === null);
    const text = snap
      ? t("chip", { cpu: Math.round(snap.total.cpu), memory: Math.round(mb(snap.total.memory)) })
      : t(trouble > 0 ? "chip_unavailable" : "chip_waiting");
    const details = (trigger) => Popover.new("usage").anchor("bottom_right").open(this.open)
      .on_open_change((open, cx) => { this.open = open; this.selection = {}; cx.notify(); })
      .trigger(trigger)
      .when(this.open, (el) => el.content(this.panel(th, tk)));
    if (this.dock) {
      const button = v_flex().id("chip").w(36).h(92).gap(8).rounded(7).items_center().justify_center()
        .accessibility_label(t("title") + " · " + text).cursor_pointer()
        .text_color(this.open ? th.foreground : th.muted)
        .when(this.open, (el) => el.bg(th.selected))
        .when(!this.open, (el) => el.tooltip(this.tip(snap, h)).hover((s) => s.bg(th.hover).text_color(th.foreground)))
        .children(rail(this.state, warn, th, tk));
      return v_flex().id("root").size_full().items_center().bg(th.chrome).border_l(1).border_color(th.border)
        .child(div().w(24).h(1).mb(5).bg(th.border)).child(details(button));
    }
    const chip = h_flex().id("chip").h(20 * k).px(6 * k).gap(5 * k).items_center().rounded(4 * k).cursor_pointer()
      .text_size(f.size * k).text_color(this.open ? th.foreground : f.text)
      .when(this.open, (el) => el.bg(th.selected))
      .hover((s) => s.bg(th.hover).text_color(th.foreground))
      .when(!this.open, (el) => el.tooltip(this.tip(snap, h)))
      .child(svg(`${ICONS}/cpu.svg`).size(12 * k).flex_none())
      .child(div().whitespace_nowrap().child(text))
      .when(warn, (el) => el.child(div().text_color(tk.status.blocked.color).child("⚠")))
      .child(svg(`${ICONS}/chevron-up.svg`).size(10 * k).flex_none());
    return v_flex().id("root").size_full().min_w(0).bg(f.bg).text_size(11.5).text_color(th.muted)
      .children(f.edge.map(([px, color]) => div().flex_none().h(px).w_full().bg(color)))
      .child(h_flex().flex_1().min_h(0).pr(4 * k).justify_end().items_center()
        .child(details(chip)));
  }

  tip(snap, h) {
    const lines = [];
    if (snap) {
      const of = (u) => ({ cpu: Math.round(u.cpu), memory: Math.round(mb(u.memory)), processes: processes(u.count) });
      lines.push(t("tip.total", of(snap.total)), t("tip.app", of(snap.app)));
      lines.push(snap.core_pid === null ? t("tip.core_missing", { error: snap.core_error ?? "—" }) : t("tip.core", of(snap.core)));
      lines.push(t("tip.tools", of(snap.tools)));
    }
    if (h.failures + h.empty > 0) {
      lines.push(t("tip.sampling", { failures: h.failures, empty: h.empty, attempts: h.attempts, skipped: h.skipped, error: h.last_error ?? "—" }));
    }
    lines.push(t("tip.open"));
    return lines.join("\n");
  }

  panel(th, tk) {
    const { snapshot: snap, health: h, cost } = this.state;
    const amber = tk.status.blocked.color;
    const key = this.sort;
    const rows = snap ? CATEGORIES.map((c) => ({ ...c, ...snap[c.id] })).sort((a, b) => b[key] - a[key]) : [];
    const total = snap ? snap.total[key] : 0;
    const muted = (el) => el.text_size(12).text_color(th.muted);
    const viewport = globalThis.window.viewport_size();
    const zoom = Number(settings().zoom) || 1;
    const width = Math.min(PANEL_W, Math.max(200, viewport.width / zoom - 16));
    const height = Math.max(160, viewport.height / zoom - (this.dock ? 128 : 64));
    const trackWidth = width - 2 - 2 * 12 - 2 * 4;
    const sortBy = (id) => Toggle.new(`sort-${id}`).pressed(key === id).accessibility_label(t(id))
      .on_change((pressed, cx) => { if (pressed) { this.sort = id; cx.notify(); } })
      .h(24).px(9).rounded(6).flex().items_center().cursor_pointer().text_size(12)
      .text_color(key === id ? th.foreground : th.muted)
      .when(key === id, (el) => el.bg(th.selected))
      .hover((s) => s.text_color(th.foreground))
      .child(t(id));
    const row = (r) => {
      const share = total > 0 ? (r[key] / total) * 100 : null;
      const missing = r.id === "core" && snap.core_pid === null;
      return v_flex().id(`row-${r.id}`).px(4).pt(9).pb(10).gap(6).border_b(1).border_color(th.divider)
        .child(h_flex().gap(9).items_start()
          .child(svg(r.icon).size(16).flex_none().mt(2).text_color(th.muted))
          .child(v_flex().flex_1().min_w(0).gap(3)
            .child(div().text_size(13).font_medium().child(t(`category.${r.id}`)))
            .child(muted(div()).child(`${processes(r.count)} · ${t(`detail.${r.id}`)}`)))
          .child(v_flex().flex_none().items_end().gap(3)
            .child(div().font_family(MONO).text_size(13).font_medium().text_color(missing ? amber : th.foreground)
              .child(key === "memory" ? `${one(mb(r.memory))} MB` : `${one(r.cpu)} %`))
            .child(muted(div()).child(share === null ? t("no_share") : t("share", { value: one(share) })))))
        .child(div().h(3).w_full().rounded(2).bg(th.divider).overflow_hidden()
          // Keyed by category: the rows sort by memory, so a bar changes places as its share changes. And by the
          // zoom: a new zoom is a new bar, which starts at its width instead of sliding there.
          .child(div().id(`share-${r.id}-${settings().zoom}`).h_full().rounded(2).bg(th.dim).w(trackWidth * Math.min(100, Math.max(0, share ?? 0)) / 100)
            .transition("width", motion("base"))));
    };
    const close = h_flex().id("close").size(22).flex_none().rounded(5).items_center().justify_center().cursor_pointer()
      .text_color(th.muted).hover((s) => s.bg(th.hover).text_color(th.foreground))
      .accessibility_label(t("close")).tooltip(t("close"))
      .on_click((_event, cx) => { this.open = false; this.selection = {}; cx.notify(); })
      .child(svg("mods/workspace-chrome/x.svg").size(14));
    const notes = [t("scope"), t("measurement"), t("cadence")];
    if (snap?.core_pid != null) notes.push(t("core_pid", { pid: snap.core_pid }));
    if (h.attempts > 0) notes.push(t("sampling", { attempts: h.attempts, failures: h.failures, empty: h.empty, skipped: h.skipped }));
    if (cost) notes.push(t("cost", { median: one(cost.median_ms), p95: one(cost.p95_ms), samples: cost.samples }));
    const alerts = [];
    if (snap && snap.core_pid === null) alerts.push(t("core_missing", { error: snap.core_error ?? "—" }));
    if (h.failures > 0 && h.last_error) alerts.push(t("last_error", { error: h.last_error }));

    // The bottom padding is the gap above the status bar (Popover has no offset).
    return div().pb(6).child(v_flex().id("panel").w(width).max_h(height).bg(th.popover).border(1).border_color(th.border).rounded(16)
      .shadow_lg().overflow_y_scroll().text_size(12.5).text_color(th.foreground)
      .child(uptimeCard(this.state, this.selection, width - 34, th, tk, close))
      .child(h_flex().id("summary").flex_none().px(16).py(10).gap(12).bg(th.raised).border_t(1).border_b(1).border_color(th.divider)
        .accessibility_label(t("summary_label"))
        .children(CATEGORIES.map((c) => v_flex().flex_1().min_w(0).gap(3)
          .child(muted(div().truncate()).child(t(`category.${c.id}`)))
          .child(div().font_family(MONO).text_size(13).font_medium()
            .child(snap ? `${one(mb(snap[c.id].memory))} MB` : "—")))))
      .child(h_flex().pl(16).pr(12).flex_none().pt(10).pb(6).items_center().justify_between()
        .child(muted(div()).child(t("largest_first")))
        .child(ToggleGroup.new("sort").axis("horizontal").accessibility_label(t("sort_label"))
          .flex().gap(2).p(2).border(1).border_color(th.divider).rounded(8)
          .child(sortBy("memory")).child(sortBy("cpu"))))
      .child(v_flex().id("list").flex_none().px(12).accessibility_label(t("list_label"))
        .when(!snap, (el) => el.child(muted(div().px(4).py(10)).child(t("no_sample"))))
        .children(rows.map(row)))
      .child(v_flex().id("notes").flex_none().px(16).py(10).gap(4)
        .child(h_flex().id("sampling-details").items_center().justify_between().cursor_pointer().text_color(th.muted)
          .hover((el) => el.text_color(th.foreground))
          .on_click((_event, cx) => { this.showNotes = !this.showNotes; cx.notify(); })
          .child(t("details")).child(div().text_size(14).child(this.showNotes ? "−" : "+")))
        .children(alerts.map((n) => div().text_size(12).text_color(amber).child(n)))
        .when(this.showNotes, (el) => el.children(notes.map((n) => muted(div()).child(n))))));
  }
}
