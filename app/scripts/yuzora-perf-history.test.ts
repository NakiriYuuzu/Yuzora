import { expect, test } from "bun:test";
import { compactValue, points, segments, slotAt } from "../defaults/mods/yuzora-perf/history.js";

const good = (cpu: number) => ({ at: 1000 * cpu, outcome: "ok", usage: { cpu, memory: 1_250_000_000 } });

test("history ends at the latest poll and does not fill gaps with the last reading", () => {
  const gap = { at: 2000, outcome: "skipped_no_focus", usage: null };
  const input = [good(1), gap, good(3)];
  expect(points(input, 5)).toEqual([null, null, ...input]);
  expect(points(input, 2)).toEqual([gap, good(3)]);
  expect(points(undefined, 3)).toEqual([null, null, null]);
  const bars = segments(points(input, 5), "cpu", 52, -1);
  expect(bars[0].level).toBe(0);
  expect(bars[2].level).toBeGreaterThan(0);
  expect(bars[3].level).toBe(0);
  expect(bars[4].level).toBeGreaterThan(bars[2].level);
  expect(segments(points([good(0)], 1), "cpu", 26, -1)[0].level).toBeGreaterThan(0);
});

test("the hovered CPU and memory samples grow together without overflowing a narrow popover", () => {
  const history = points(Array.from({ length: 34 }, (_, i) => good(i * 10)), 30);
  for (const width of [186, 386]) {
    for (const slot of [-1, 0, 1, 10, 28, 29]) {
      const a = segments(history, "cpu", width, slot);
      const b = segments(history, "memory", width, slot);
      expect(a.map(p => p.width)).toEqual(b.map(p => p.width));
      expect(a.reduce((w, p) => w + p.width, 2 * 29)).toBeCloseTo(width);
      expect(a.every(p => p.width > 0 && p.level <= 1)).toBe(true);
      if (slot !== -1) expect(a[slot].width).toBeGreaterThan(a[(slot + 1) % 30].width);
    }
  }
  expect(slotAt(-1, 386)).toBe(0);
  expect(slotAt(193, 386)).toBe(15);
  expect(slotAt(386, 386)).toBe(29);
});

test("the rail labels preserve actual per-core CPU and decimal memory units", () => {
  expect(compactValue("cpu", null)).toBe("—");
  expect(compactValue("cpu", 0)).toBe("0%");
  expect(compactValue("cpu", 428.6)).toBe("429%");
  expect(compactValue("memory", 861_000_000)).toBe("861M");
  expect(compactValue("memory", 1_250_000_000)).toBe("1.3G");
  expect(compactValue("memory", 12_400_000_000)).toBe("12G");
});
