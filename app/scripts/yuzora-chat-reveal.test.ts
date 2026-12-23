// defaults/mods/yuzora-chat/reveal.js types a new reply out: where it may stop, and how far it
// is at a time. What it shows must already be markdown in its final shape, only shorter.
import { expect, mock, test } from "bun:test";

// The chat's tests mock herdr alike: bun keeps one module for them all, with the exports of
// the mock it took first.
mock.module("herdr", () => ({ appHome: () => "", hc: () => {}, window: () => null, run: () => {}, terminals: () => [], terminalRows: () => null }));
const { unitsAt, stopsOf, revealStops, stopAt, shownAt, MAX_MS } = await import("../defaults/mods/yuzora-chat/reveal.js");

const shown = (md: string) => stopsOf(md).map((s: { o: number; close: string }) => md.slice(0, s.o) + s.close);

test("words one at a time, a line's marker with its first word", () => {
  expect(shown("## Step one\n- two words")).toEqual(["## Step", "## Step one", "## Step one\n- two", "## Step one\n- two words"]);
});

test("never inside code, emphasis or a link", () => {
  const md = "see `a b` and **c d** or [e f](http://x y)";
  expect(shown(md)).toEqual([
    "see", "see `a b`", "see `a b` and", "see `a b` and **c d**", "see `a b` and **c d** or",
    "see `a b` and **c d** or [e f](http://x y)",
  ]);
});

test("a code fence grows a line at a time and is closed at every step", () => {
  expect(shown("```ts\nconst a = 1;\nconst b = 2;\n```\nend")).toEqual([
    "```ts\nconst a = 1;\n```", "```ts\nconst a = 1;\nconst b = 2;\n```", "```ts\nconst a = 1;\nconst b = 2;\n```",
    "```ts\nconst a = 1;\nconst b = 2;\n```\nend",
  ]);
});

test("a table comes with its header and first row, then a row at a time", () => {
  const md = "| a | b |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |";
  expect(shown(md)).toEqual(["| a | b |\n| --- | --- |\n| 1 | 2 |", md]);
});

test("CJK text stops every two characters", () => {
  expect(shown("你好世界。")).toEqual(["你好", "你好世界", "你好世界。"]);
});

test("the last stop is the whole reply", () => {
  for (const md of ["plain", "ends with a newline\n", "```\nopen fence", "| a |\n| - |"]) {
    const s = stopsOf(md);
    expect(md.slice(0, s.at(-1).o) + s.at(-1).close).toBe(md);
  }
});

test("its first second and more at KokonutUI's pace, a long reply within MAX_MS", () => {
  // ~50 words a second, as ai-chat's 2–5 words every 45–95 ms.
  expect(unitsAt(1000)).toBeCloseTo(50, 5);
  // Then it speeds up: 2000 words are out in ~3.2 s instead of 40, before MAX_MS.
  expect(unitsAt(3300)).toBeGreaterThan(2000);
  expect(unitsAt(MAX_MS)).toBeGreaterThan(unitsAt(3200));
});

test("a stop for a time, across pieces", () => {
  const ps = ["one two three"], stops = revealStops(ps);
  expect(shownAt(ps, stops[stopAt(stops, 0)])).toEqual(["one"]);
  expect(shownAt(ps, stops[stopAt(stops, 2)])).toEqual(["one two"]);
  expect(shownAt(ps, stops[stopAt(stops, 99)])).toEqual(["one two three"]);
});
