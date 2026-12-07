// The ACP view of an agent pane: a session of the agent its terminal runs, in the same folder,
// over the Agent Client Protocol (yuzora:acp), drawn natively. The pane header (yuzora-shell-pane)
// switches between this view and the terminal in the same slot. Props: { terminal, agent, cwd, name }.
// The session outlives this pane: switching back to the terminal keeps it, so switching here again
// shows it as it was; closing the pane any other way ends it, and the parked terminal too (close).
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, TextareaState, Textarea, ScrollHandle } from "gpui-base";
import { theme, props, nextCommand, panes, terminals, run } from "herdr";
import { t, tokens } from "yuzora:core";
import { Markdown } from "yuzora:files";
import { open, transcript, send, cancel, answer, launcher, close as closeSession } from "yuzora:acp";
import { base, diffLines, draft, kindIcon, moving, progress, rel, rows, shimmer, syntax, thinking, unbreak } from "./model.js";

const icon = (name) => `mods/yuzora-acp/icons/${name}.svg`;
const MONO = "JetBrains Mono";
const WIDTH = 760;
// A tool's text output shows this many lines, a diff this many.
const OUTPUT_LINES = 24;
const DIFF_LINES = 160;

const said = (e) => String(e?.message ?? e);

export default class AcpPane extends View {
  init(_p, cx) {
    const p = props() ?? {};
    this.terminal = p.terminal ?? "";
    this.agent = p.agent ?? "";
    this.cwd = p.cwd ?? "";
    this.label = launcher(this.agent)?.label ?? this.agent;
    this.t = null;
    this.failed = null;
    this.notice = null;
    // Entries shown the other way from their default (open / folded), by key.
    this.flipped = new Set();
    this.tick = 0;
    this.moving = false;
    this.pin = false;
    this.scroll = ScrollHandle.new();
    this.input = TextareaState.new({ placeholder: t("composer.placeholder", { agent: this.label }), rows: 1 });
    this.input.set_auto_grow(1, 8);
    this.input.on("change", (_e, cx) => cx.notify());
    this.input.on("submit", (e, cx) => { if (!e?.shift) this.submit(cx); });
    // pane.go onto this pane (mod.json "focusable").
    cx.spawn(async (cx) => { for (;;) if ((await nextCommand()) === "focus") { this.input.focus(); cx.notify(); } });
    this.start(cx);
  }

  // The pane went (its header's close, Cmd+W, pane.close, its tab or Space closing): its terminal,
  // parked where no pane shows it and nothing adopts it, would run on unseen, so it ends here with the
  // session. Not when a pane shows the terminal (the switch back), or this view is still there (a
  // reload, or the app quitting: the view comes back with the app).
  async close(cx) {
    const id = this.terminal;
    if (!id) return;
    // panes() catches up with the close on the next tick.
    await cx.sleep(1);
    if (panes().some((x) => x.terminal === id || (x.mod === "yuzora-acp" && x.props?.terminal === id))) return;
    closeSession(id);
    if (terminals().some((x) => x.id === id || x.address === id)) run("terminal.kill", { terminal: id });
  }

  // Opens (or reattaches to) the session and follows its transcript until it ends.
  start(cx) {
    this.failed = this.terminal ? null : t("failed.no_terminal");
    if (this.failed) return;
    this.animate(cx);
    cx.spawn(async (cx) => {
      try {
        this.root = await open(this.terminal, this.agent, this.cwd);
      } catch (e) {
        this.failed = said(e);
        cx.notify();
        return;
      }
      let since = -1;
      for (;;) {
        let next;
        try {
          next = await transcript(this.terminal, since);
        } catch {
          return;
        }
        const follow = this.pin || this.atEnd();
        this.pin = false;
        this.t = next;
        since = next.rev;
        if (follow) this.scroll.scroll_to_item(rows(next).length - 1);
        this.animate(cx);
        cx.notify();
        if (next.phase.type === "ended") return;
        // What streams in meanwhile comes in the next answer, a frame or so at a time.
        await cx.sleep(30);
      }
    });
  }

  atEnd() {
    const o = this.scroll.offset(), v = this.scroll.viewport_size(), c = this.scroll.content_size();
    return o.y + v.height >= c.height - 48;
  }

  // Moves the shimmer while something on screen waits.
  animate(cx) {
    if (this.moving || !moving(this.t)) return;
    this.moving = true;
    cx.spawn(async (cx) => {
      while (moving(this.t) && !this.failed) {
        await cx.sleep(70);
        this.tick++;
        cx.notify();
      }
      this.moving = false;
    });
  }

  submit(cx) {
    const value = this.input.value(), at = this.input.selected_range().start;
    const text = draft(value, at);
    if (this.t?.phase.type !== "ready" || !text) {
      if (unbreak(value, at) !== value) this.input.set_value(unbreak(value, at));
      return;
    }
    this.input.set_value("");
    this.notice = null;
    this.pin = true;
    cx.spawn(async (cx) => {
      try {
        await send(this.terminal, text);
      } catch (e) {
        this.notice = said(e);
        this.input.set_value(text);
        cx.notify();
      }
    });
    cx.notify();
  }

  restart(cx) {
    this.t = null;
    this.notice = null;
    this.start(cx);
    cx.notify();
  }

  flip(key, cx) {
    if (this.flipped.has(key)) this.flipped.delete(key);
    else this.flipped.add(key);
    cx.notify();
  }

  render() {
    const th = theme(), tk = tokens();
    const tr = this.t;
    return v_flex().id("acp").size_full().min_h(0).bg(th.background).text_color(th.foreground).text_size(13)
      .child(v_flex().id("acp-stream").flex_1().min_h(0).overflow_y_scroll().track_scroll(this.scroll)
        .px(20).pt(16).pb(8).gap(12).items_center()
        .children(rows(tr).map((r) => this.row(th, tk, tr, r))))
      .when(Boolean(tr?.permission), (el) => el.child(this.permission(th, tk, tr.permission)))
      .child(this.footer(th, tk, tr));
  }

  row(th, tk, tr, r) {
    const wrap = (el) => div().w_full().max_w(WIDTH).flex_none().child(el);
    if (r.kind === "end") return div().w_full().h(4).flex_none();
    if (r.kind === "starting") return wrap(this.shine(th, t("starting", { agent: this.label })));
    if (r.kind === "working") return wrap(this.shine(th, t("working")));
    const e = r.entry;
    if (e.type === "user") return wrap(this.user(th, e));
    if (e.type === "agent") return wrap(this.reply(th, e, r.index));
    if (e.type === "thought") return wrap(this.thought(th, tr, e, r.index));
    if (e.type === "tool") return wrap(this.tool(th, tk, tr, e));
    if (e.type === "plan") return wrap(this.plan(th, tk, e));
    return wrap(this.failure(tk, e));
  }

  // Text with a light band sweeping across it (KokonutUI's loading text).
  shine(th, text) {
    return h_flex().text_size(12.5).children(shimmer(text, this.tick, th.dim, th.foreground)
      .map(([s, color]) => div().text_color(color).child(s.replaceAll(" ", "\u00a0"))));
  }

  user(th, e) {
    return h_flex().w_full().justify_end().child(div().max_w("85%").px(14).py(8).rounded(16).rounded_br(5)
      .bg(th.raised ?? th.surface).text_size(13.5).child(e.text));
  }

  reply(th, e, index) {
    return Markdown.new(`acp-${index}`, { text: e.text, syntax: syntax(th),
      colors: { foreground: th.foreground, body: th.foreground, muted: th.muted, link: th.ansi4 ?? th.accent, code: th.raised ?? th.surface, border: th.border } });
  }

  thought(th, tr, e, index) {
    const key = `thought-${index}`, open = this.flipped.has(key);
    const head = h_flex().id(key).h(24).gap(6).items_center().text_size(12.5).text_color(th.dim).cursor_pointer()
      .hover((s) => s.text_color(th.foreground))
      .on_click((_e, cx) => this.flip(key, cx))
      .child(svg(icon("sparkle")).size(13).flex_none())
      .child(thinking(tr, index) ? this.shine(th, t("thinking")) : div().child(t("thought")))
      .child(svg(icon(open ? "chevron-down" : "chevron-right")).size(12).flex_none());
    return v_flex().w_full().gap(4).child(head)
      .when(open, (el) => el.child(div().ml(6).pl(13).border_l(1).border_color(th.border).text_size(12.5).text_color(th.dim).child(e.text)));
  }

  tool(th, tk, tr, c) {
    const key = `tool-${c.id}`, has = c.parts.length > 0;
    // The file it works on, when its title doesn't name it already.
    const file = c.paths.length && !(c.title ?? "").includes(base(c.paths[0])) ? base(c.paths[0]) : "";
    // A change to look at before answering shows open.
    const shown = c.parts.some((p) => p.type === "diff") && (c.status === "pending" || tr?.permission?.tool === c.id);
    const open = has && shown !== this.flipped.has(key);
    const mark = c.status === "completed" ? svg(icon("check")).size(13).text_color(th.muted)
      : c.status === "failed" ? svg(icon("x")).size(13).text_color(tk.diff.removed)
      : svg(icon("dot")).size(10).text_color(c.status === "in_progress" ? tk.status.working.mark : th.dim);
    const head = h_flex().id(key).h(28).px(6).gap(8).items_center().rounded(6).text_size(12.5)
      .when(has, (el) => el.cursor_pointer().hover((s) => s.bg(th.hover)).on_click((_e, cx) => this.flip(key, cx)))
      .child(div().size(16).flex_none().flex().items_center().justify_center().child(mark))
      .child(svg(icon(kindIcon(c.kind))).size(13).flex_none().text_color(th.muted))
      .child(div().flex_none().max_w("60%").truncate().child(c.title || t("tool.untitled")))
      .child(div().flex_1().min_w(0).truncate().font_family(MONO).text_size(11.5).text_color(th.dim).child(file))
      .when(has, (el) => el.child(svg(icon(open ? "chevron-down" : "chevron-right")).size(12).flex_none().text_color(th.dim)));
    return v_flex().w_full().child(head)
      .when(open, (el) => el.child(v_flex().ml(13).pl(16).pt(2).pb(4).gap(8).border_l(1).border_color(th.border)
        .children(c.parts.map((p) => (p.type === "diff" ? this.diff(th, tk, p) : this.output(th, p.text))))));
  }

  output(th, text) {
    const all = text.split("\n");
    return v_flex().w_full().font_family(MONO).text_size(11.5).text_color(th.dim)
      .children(all.slice(0, OUTPUT_LINES).map((l) => div().child(l || " ")))
      .when(all.length > OUTPUT_LINES, (el) => el.child(div().text_color(th.muted).child(t("tool.more", { count: all.length - OUTPUT_LINES }))));
  }

  diff(th, tk, p) {
    return v_flex().w_full().rounded(8).border(1).border_color(th.border).overflow_hidden()
      .child(h_flex().h(26).px(8).gap(6).items_center().bg(th.surface).text_size(11.5).text_color(th.muted)
        .child(svg(icon("file")).size(12).flex_none())
        .child(div().flex_1().min_w(0).overflow_hidden().whitespace_nowrap().text_ellipsis_start().font_family(MONO).child(rel(p.path, this.root ?? this.cwd))))
      .child(v_flex().w_full().py(4).font_family(MONO).text_size(11.5)
        .children(diffLines(p.old, p.new).slice(0, DIFF_LINES).map((l) => this.diffLine(th, tk, l))));
  }

  diffLine(th, tk, l) {
    if (l.kind === "gap") return div().px(8).text_color(th.dim).child(t("diff.gap", { count: l.count }));
    const [bg, color, sign] = l.kind === "add" ? [tk.diff.added_bg, tk.diff.added, "+"]
      : l.kind === "del" ? [tk.diff.removed_bg, tk.diff.removed, "-"] : [null, th.dim, " "];
    return h_flex().w_full().px(8).gap(8).text_color(color).when(Boolean(bg), (el) => el.bg(bg))
      .child(div().w(8).flex_none().child(sign)).child(div().flex_1().min_w(0).child(l.text || " "));
  }

  plan(th, tk, e) {
    const { done, all } = progress(e.items);
    return v_flex().w_full().rounded(12).border(1).border_color(th.border).bg(th.surface).px(14).py(10).gap(6)
      .child(h_flex().gap(6).items_center().text_size(11.5).text_color(th.muted)
        .child(svg(icon("plan")).size(12).flex_none()).child(div().flex_1().font_medium().child(t("plan.title")))
        .child(div().font_family(MONO).child(`${done}/${all}`)))
      .children(e.items.map((item) => this.step(th, tk, item)));
  }

  step(th, tk, item) {
    const done = item.status === "completed";
    const mark = done ? svg(icon("check-circle")).size(14).text_color(tk.status.working.mark)
      : item.status === "in_progress" ? svg(icon("dot")).size(14).text_color(tk.status.working.mark)
      : svg(icon("circle")).size(14).text_color(th.dim);
    return h_flex().gap(8).items_center().text_size(12.5)
      .child(div().flex_none().child(mark))
      .child(div().flex_1().min_w(0).text_color(done ? th.dim : th.foreground).when(done, (el) => el.line_through()).child(item.text));
  }

  failure(tk, e) {
    return h_flex().gap(8).items_start().text_size(12.5).text_color(tk.diff.removed)
      .child(svg(icon("alert")).size(14).flex_none().mt(1)).child(div().flex_1().min_w(0).child(e.text));
  }

  permission(th, tk, ask) {
    const blocked = tk.status.blocked;
    return div().w_full().px(20).pb(8).flex().justify_center().child(
      v_flex().w_full().max_w(WIDTH).rounded(14).border(1).border_color(blocked.pane_border ?? th.border).bg(blocked.header_bg ?? th.surface).p(12).gap(10)
        .child(h_flex().gap(8).items_center().text_size(12.5)
          .child(svg(icon("alert")).size(14).flex_none().text_color(blocked.mark))
          .child(div().flex_1().min_w(0).child(t("permission.ask", { agent: this.label, tool: ask.title || t("tool.untitled") }))))
        .child(h_flex().gap(6).flex_wrap().children(ask.options.map((o) => this.option(th, ask, o)))));
  }

  // An answer names the question its card is for: a late click never answers the next one.
  option(th, ask, o) {
    const primary = o.kind === "allow_once" || o.kind === "allow_always";
    return div().id(`acp-opt-${o.id}`).h(28).px(12).flex().items_center().rounded(14).text_size(12.5).cursor_pointer()
      .when(primary, (el) => el.bg(th.foreground).text_color(th.background))
      .when(!primary, (el) => el.border(1).border_color(th.border).hover((s) => s.bg(th.hover)))
      .on_click((_e, cx) => {
        try {
          answer(this.terminal, ask.id, o.id);
        } catch (e) {
          this.notice = said(e);
        }
        cx.notify();
      })
      .child(o.name);
  }

  footer(th, tk, tr) {
    const frame = (el) => div().w_full().px(20).pt(4).pb(14).flex().justify_center().child(div().w_full().max_w(WIDTH).child(el));
    if (this.failed) return frame(this.ended(th, t("failed.title"), this.failed));
    if (tr?.phase.type === "ended") return frame(this.ended(th, t("ended.title"), tr.phase.reason));
    return frame(this.composer(th, tk, tr));
  }

  composer(th, tk, tr) {
    const working = tr?.phase.type === "working";
    const ready = tr?.phase.type === "ready" && this.input.value().trim() !== "";
    const button = working
      ? div().id("acp-stop").size(28).flex_none().rounded(14).flex().items_center().justify_center().cursor_pointer()
        .bg(th.foreground).text_color(th.background).tooltip(t("composer.stop"))
        .on_click((_e, cx) => { cancel(this.terminal); cx.notify(); })
        .child(svg(icon("stop")).size(12))
      : div().id("acp-send").size(28).flex_none().rounded(14).flex().items_center().justify_center().tooltip(t("composer.send"))
        .bg(ready ? th.foreground : th.hover).text_color(ready ? th.background : th.dim)
        .when(ready, (el) => el.cursor_pointer().on_click((_e, cx) => this.submit(cx)))
        .child(svg(icon("send")).size(14));
    return v_flex().w_full().rounded(18).bg(th.surface).p(4)
      .child(v_flex().w_full().rounded(14).bg(th.background).border(1).border_color(th.border)
        .child(div().w_full().px(4).pt(4).child(Textarea.new(this.input).w_full()))
        .child(h_flex().h(36).px(10).gap(8).items_center()
          .child(div().flex_1().min_w(0).truncate().text_size(11.5).text_color(th.dim).child(`${this.label} · ${base(this.cwd)}`))
          .when(Boolean(this.notice), (el) => el.child(div().max_w(260).truncate().text_size(11.5).text_color(tk.diff.removed).child(this.notice)))
          .child(button)));
  }

  ended(th, title, reason) {
    return v_flex().w_full().rounded(14).border(1).border_color(th.border).bg(th.surface).p(12).gap(8)
      .child(h_flex().gap(8).items_center().text_size(12.5)
        .child(svg(icon("alert")).size(14).flex_none().text_color(th.muted)).child(div().flex_1().min_w(0).font_medium().child(title))
        .child(div().id("acp-restart").h(28).px(12).flex().items_center().gap(6).rounded(14).cursor_pointer()
          .bg(th.foreground).text_color(th.background).on_click((_e, cx) => this.restart(cx))
          .child(svg(icon("restart")).size(12)).child(t("ended.restart"))))
      .when(Boolean(reason), (el) => el.child(div().font_family(MONO).text_size(11.5).text_color(th.dim).child(reason)));
  }
}
