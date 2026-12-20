import { expect, test } from "bun:test";
import { inlineSize } from "../defaults/mods/yuzora-chat/ui.js";
import { fitScale, imageBox, zoomBy, clampPan } from "../defaults/mods/yuzora-chat-image/geometry.js";

test("each photo uses the same fixed 320 by 200 box in roomy panes", () => {
  for (const width of [420, 514, 1200, 2400]) {
    expect(inlineSize(width, false)).toEqual({ w: 320, h: 200 });
    expect(inlineSize(width, true)).toEqual({ w: 320, h: 200 });
  }
});

test("the box only shrinks for a narrow column and accounts for bubble padding", () => {
  for (const width of [110, 175, 240, 299, 319, 320, 345]) {
    for (const bubble of [true, false]) {
      const box = inlineSize(width, bubble);
      expect(box.w).toBe(Math.min(320, Math.floor(bubble ? width * 0.85 - 30 : width)));
      expect(Math.abs(box.h - box.w * 0.625)).toBeLessThanOrEqual(0.5);
    }
  }
});

test("fit reflows on resize and manual zoom keeps the original aspect", () => {
  const size = { w: 1600, h: 800 };
  const narrow = { w: 400, h: 500 };
  const short = { w: 1050, h: 300 };
  expect(fitScale(size, narrow)).toBe(0.25);
  expect(fitScale(size, short)).toBe(0.375);
  expect(imageBox(size, narrow, null)).toEqual({ w: 400, h: 200 });
  expect(imageBox(size, short, null)).toEqual({ w: 600, h: 300 });
  expect(imageBox(size, narrow, 1)).toEqual(size);
  expect(imageBox(size, short, 1)).toEqual(size);
  expect(imageBox({ w: 240, h: 720 }, narrow, null)).toEqual({ w: 167, h: 500 });
  expect(imageBox({ w: 2, h: 1 }, narrow, null)).toEqual({ w: 400, h: 200 });
});

test("zoom remains bounded even for images smaller or larger than the viewport", () => {
  for (const fit of [0.01, 0.55, 1, 240]) {
    const plus = zoomBy(fit, 1, fit);
    const minus = zoomBy(fit, -1, fit);
    expect(plus).toBeGreaterThan(fit);
    expect(minus).toBeLessThan(fit);
    let scale = fit;
    for (let i = 0; i < 100; i++) scale = zoomBy(scale, 1, fit);
    expect(scale).toBeLessThanOrEqual(Math.max(8, fit * 8));
    for (let i = 0; i < 100; i++) scale = zoomBy(scale, -1, fit);
    expect(scale).toBeGreaterThan(0);
  }
});

test("a fitted axis stays centered and either edge of the enlarged axis is reachable", () => {
  const view = { w: 400, h: 300 };
  const vertical = { w: 220, h: 640 };
  expect(clampPan(vertical, view, 1000, -1000)).toEqual({ x: 0, y: -170 });
  expect(clampPan(vertical, view, -1000, 1000)).toEqual({ x: 0, y: 170 });
  expect(clampPan({ w: 800, h: 100 }, view, -950, 10)).toEqual({ x: -200, y: 0 });
  expect(clampPan(view, view, 200, 400)).toEqual({ x: 0, y: 0 });
});
