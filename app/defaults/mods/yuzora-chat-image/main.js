// A dialog owns its zoom and scroll. Closing it leaves the pane, draft and
// current position in the conversation untouched.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { theme, props, settings, closeOverlay } from "herdr";
import { ChatImage, imageSize } from "yuzora:chat";
import { fitScale, imageBox, zoomBy, clampPan } from "./geometry.js";

const icon = (name) => svg("mods/yuzora-chat/icons/" + name + ".svg").size(15);

export default class Preview extends View {
  init(_p, cx) {
    const p = props() ?? {};
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.source = p.handle ? { handle: p.handle } : { path: p.path ?? "" };
    this.view = { w: 1, h: 1 };
    this.scale = null;
    this.pan = { x: 0, y: 0 };
    if (!p.handle && !p.path) return;
    cx.spawn(async (cx) => {
      this.size = await imageSize(this.source).catch(() => null);
      cx.notify();
    });
  }

  render() {
    const th = theme();
    const view = this.view;
    const size = this.size ?? view;
    const fit = fitScale(size, view);
    const scale = this.scale ?? fit;
    const box = imageBox(size, view, this.scale);
    const zoom = Number(settings().zoom) || 1;
    const pan = clampPan(box, view, this.pan.x, this.pan.y);
    const movable = box.w > view.w || box.h > view.h;
    const step = (direction) => zoomBy(scale, direction, fit);
    const button = (name, title, content, click, active = false) =>
      h_flex().id("preview-" + name).flex_none().h(29).min_w(30).px(7).gap(4).rounded(8)
        .items_center().justify_center().cursor_pointer().tooltip(title)
        .text_color(active ? th.foreground : th.muted).when(active, (el) => el.bg(th.input))
        .hover((el) => el.bg(th.raised).text_color(th.foreground))
        .on_click((_e, cx) => { click(); cx.notify(); }).child(content);
    const set = (next) => {
      const ratio = (next ?? fit) / scale;
      this.pan = clampPan(imageBox(size, view, next), view, pan.x * ratio, pan.y * ratio);
      this.scale = next;
    };
    const move = (x, y, cx) => {
      const pos = clampPan(box, view, x, y);
      if (this.pan.x === pos.x && this.pan.y === pos.y) return;
      this.pan = pos;
      cx.notify();
    };
    return v_flex().id("image-preview").track_focus(this.handle)
      .on_key_down((e, cx) => {
        if (e.key !== "escape") return;
        cx.stop_propagation();
        closeOverlay(props().overlay);
      })
      .size_full().min_h(0).bg(th.background).text_size(12).text_color(th.foreground)
      .child(h_flex().w_full().flex_none().items_center().h(46).px(10).gap(4).border_b(1).border_color(th.border)
        .child(div().flex_1().min_w(0).pl(5).truncate().text_color(th.muted)
          .child(this.size ? size.w + " × " + size.h : "Image preview"))
        .child(button("fit", "Fit to window", "Fit", () => set(null), this.scale === null))
        .when(Boolean(this.size), (el) => el.child(button("actual", "Actual size", "1:1", () => set(1), this.scale === 1)))
        .child(button("out", "Zoom out", "−", () => set(step(-1))))
        .child(h_flex().w(56).justify_center().text_color(th.muted).child(Math.round(scale * 100) + "%"))
        .child(button("in", "Zoom in", icon("plus"), () => set(step(1))))
        .child(div().w(1).h(15).mx(4).bg(th.border))
        .child(button("close", "Close (Esc)", icon("x"), () => closeOverlay(props().overlay))))
      .child(div().flex_1().min_h(0).w_full().p(12)
        .child(div().id("preview-canvas").size_full().min_h(0).relative().overflow_hidden()
          .on_size_change((s, cx) => {
            const w = Math.max(1, Math.floor(s.width / zoom)), h = Math.max(1, Math.floor(s.height / zoom));
            if (w === this.view.w && h === this.view.h) return;
            this.view = { w, h };
            cx.notify();
          })
          .on_scroll_wheel((e, cx) => {
            cx.stop_propagation();
            move(this.pan.x + e.delta.x / zoom, this.pan.y + e.delta.y / zoom, cx);
          })
          .when(movable, (el) => el.cursor_grab()
            .on_mouse_down("left", (e, cx) => {
              cx.stop_propagation();
              this.drag = { start: e.position, pan };
            })
            .on_window_mouse_move((e, cx) => {
              if (!this.drag) return;
              if (e.pressed_button !== "left") { this.drag = null; return; }
              const { start, pan } = this.drag;
              move(pan.x + (e.position.x - start.x) / zoom, pan.y + (e.position.y - start.y) / zoom, cx);
            })
            .on_window_mouse_up("left", () => { this.drag = null; }))
          .child(div().absolute().left((view.w - box.w) / 2 + pan.x).top((view.h - box.h) / 2 + pan.y).w(box.w).h(box.h)
            .child(ChatImage.new("preview-photo", { ...this.source, aspect: box.w / box.h, preview: true }).size_full()))));
  }
}
