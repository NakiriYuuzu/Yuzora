// A null scale follows both dimensions of the window. A manual zoom is
// relative to the original size so 1:1 survives a window resize.
export function fitScale(size, view) {
  return Math.min(view.w / size.w, view.h / size.h);
}

export function imageBox(size, view, scale) {
  const factor = scale ?? fitScale(size, view);
  return { w: Math.max(1, Math.round(size.w * factor)), h: Math.max(1, Math.round(size.h * factor)) };
}

export function zoomBy(scale, direction, fit) {
  return Math.min(Math.max(8, fit * 8), Math.max(Math.min(0.1, fit / 4), scale * (direction > 0 ? 1.25 : 0.8)));
}

export function clampPan(box, view, x, y) {
  const limit = (d, extra) => extra > 0 ? Math.min(extra / 2, Math.max(-extra / 2, d)) : 0;
  return { x: limit(x, box.w - view.w), y: limit(y, box.h - view.h) };
}
