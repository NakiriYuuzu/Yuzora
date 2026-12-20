// The same measurements in the rail and the popover. Opacity shows usage
// relative to each row's peak. Warm colours are sampling problems, never
// guessed CPU or memory thresholds.
import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { settings } from "herdr";
import { motion, t } from "yuzora:core";
import { compactValue, points, segments, slotAt } from "./history.js";

const MONO = "JetBrains Mono";
const time = (point) => {
  const d = new Date(point.at);
  return [d.getHours(), d.getMinutes(), d.getSeconds()].map((n) => String(n).padStart(2, "0")).join(":");
};

function track(samples, key, width, active, th, tk, compact = false) {
  const gap = compact ? 1 : 2;
  const bars = segments(samples, key, width, active, gap);
  const group = compact ? "" : "perf-" + key + "-" + settings().zoom + "-" + width + "-";
  const ease = compact ? null : motion("fast");
  return h_flex().w(width).h(compact ? 9 : 28).gap(gap).items_center().overflow_hidden()
    .children(bars.map(({ point, width: w, level }, i) => {
      const unavailable = point?.outcome === "empty" || point?.outcome === "failed";
      const color = unavailable ? tk.file_status.deleted : point?.partial ? tk.status.blocked.color :
        level ? tk.status.working.mark : th.border;
      const intensity = level || 1;
      const opacity = active === i ? 1 : active >= 0 ? intensity * 0.58 : intensity;
      return div().flex_none().h_full().w(w).rounded(compact ? 1 : 2).bg(color).opacity(opacity)
        .when(!compact, (el) => el.id(group + i).transition("width", ease));
    }));
}

export function rail(state, warn, th, tk) {
  const samples = points(state.history, 7);
  const reading = (key) => {
    const value = compactValue(key, state.snapshot?.total[key]);
    return v_flex().w_full().items_center().gap(2)
      .child(div().font_medium().text_size(9).line_height("11px").text_color(warn ? tk.status.blocked.color : th.muted)
        .child(t(key === "cpu" ? "cpu" : "mem_short")))
      .child(track(samples, key, 27, -1, th, tk, true))
      .child(div().font_family(MONO).text_size(value.length >= 5 ? 9 : 10).whitespace_nowrap()
        .line_height("13px").text_color(th.foreground).child(value));
  };
  return [reading("cpu"), reading("memory")];
}

export function uptimeCard(state, selection, width, th, tk, close) {
  const samples = points(state.history);
  const latest = samples.at(-1);
  const pinned = selection.pinned == null ? -1 : samples.findIndex((p) => p?.at === selection.pinned);
  const active = selection.hoverIndex ?? pinned;
  const point = samples[active];
  const usage = active < 0 ? state.snapshot?.total : point?.usage;
  const status = !latest ? "waiting" : latest.outcome === "skipped_no_focus" ? "paused" :
    !latest.usage ? "unavailable" : latest.partial ? "partial" : "live";
  const tone = status === "live" ? tk.status.working.color : status === "paused" || status === "waiting"
    ? th.muted : tk.status.blocked.color;
  const stamp = point && (pinned === active ? t("pinned", { time: time(point) }) : time(point));
  const caption = active < 0 ? t("history") : !point ? t("no_sample") :
    stamp + " · " + t(point.partial ? "partial" : "point." + point.outcome);
  const zoom = settings().zoom || 1;
  const first = samples.find(Boolean);
  const slot = (e) => slotAt(e.local_position.x / zoom, width);
  const reading = (key) => {
    const n = usage?.[key];
    const value = !Number.isFinite(n) ? "—" : key === "cpu" ? n.toFixed(1) + "%" : (n / 1e6).toFixed(1) + " MB";
    return v_flex().gap(5).w_full()
      .child(h_flex().w_full().items_center().justify_between()
        .child(h_flex().gap(6).items_center().font_medium()
          .child(svg("mods/yuzora-perf/" + (key === "cpu" ? "cpu" : "memory-stick") + ".svg").size(14).text_color(th.muted))
          .child(t(key)))
        .child(div().font_family(MONO).text_color(th.foreground).child(value)))
      .child(track(samples, key, width, active, th, tk));
  };
  return v_flex().px(16).pt(14).pb(12).gap(5).flex_none()
    .child(h_flex().items_center().gap(9)
      .child(div().flex_1().min_w(0).truncate().text_size(15).font_semibold().child(t("title")))
      .child(h_flex().items_center().gap(5).text_color(tone)
        .child(svg("mods/workspace-chrome/" + (status === "live" ? "circle-check" : "clock") + ".svg").size(14))
        .child(t(status)))
      .child(close))
    .child(div().text_color(th.muted).text_size(12).truncate().child(caption))
    .child(v_flex().id("usage-history").pt(7).gap(11).cursor_pointer().accessibility_label(t("history"))
      .on_mouse_move((e, cx) => {
        const i = slot(e);
        if (selection.hoverIndex !== i) { selection.hoverIndex = i; cx.notify(); }
      })
      .on_hover((hovered, cx) => { if (!hovered) { selection.hoverIndex = null; cx.notify(); } })
      .on_mouse_down("left", (e, cx) => {
        const at = samples[slot(e)]?.at;
        selection.pinned = selection.pinned === at ? null : at;
        cx.notify();
      })
      .child(reading("cpu")).child(reading("memory")))
    .child(h_flex().items_center().justify_between().text_color(th.muted).text_size(11)
      .child(first ? time(first) : "—").child(latest ? time(latest) : "—"));
}
