import { div } from "gpui-kit";
import { Scrollbar, v_flex } from "gpui-base";

const GUTTER = 10, FADE = 20;

// One of our see-through shades over an opaque color, as the opaque color it makes.
export function mix(under, over) {
  const at = (c, i) => parseInt(c.slice(i, i + 2) || "ff", 16), a = at(over, 7) / 255;
  return "#" + [1, 3, 5].map((i) => Math.round(at(over, i) * a + at(under, i) * (1 - a)).toString(16).padStart(2, "0")).join("");
}

// The end of a scroll area fades into the color under it. A gradient is not one of the backgrounds a mod has.
export const fade = (color, steps = 5) => v_flex().absolute().bottom(0).left(0).right(0).h(FADE)
  .children(Array.from({ length: steps }, (_, i) => div().w_full().flex_1().bg(color.slice(0, 7) + Math.round((i + 1) / (steps + 1) * 255).toString(16).padStart(2, "0"))));

// As tall as what it holds, up to `room`, then it scrolls. `overflow_y_scrollbar` with a max_h never does:
// the bar's own wrapper takes the limit, and the content is only clipped. The bar always shows while
// something is out of view: a question cut between two lines reads as whole.
// `need`: the height of what it holds. Taller than the room, it keeps clear of the bar and fades into `color`, if any.
export function scrollArea(id, room, area, { need, color } = {}) {
  const over = need < Infinity && need > room;
  return div().relative().w_full().flex_none()
    .child(area.id(id).w_full().max_h(room).overflow_y_scroll().when(over, (el) => el.pr(GUTTER).pb(FADE - 4)))
    .when(over && Boolean(color), (el) => el.child(fade(color)))
    .child(Scrollbar.vertical(id).mode("always").absolute().inset_0());
}
