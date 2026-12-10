// defaults/mods/yuzora-chat/draft.js reads what is typed in an agent's input box from rows of its
// terminal's screen and the cursor in them. The chat brings that draft over, and empties the box
// with clearKeys(): the cursor tells whether those keys reach all of it.
import { expect, mock, test } from "bun:test";

// The chat's tests mock herdr alike: bun keeps one module for them all, with the exports of
// the mock it took first.
mock.module("herdr", () => ({ appHome: () => "", hc: () => {}, window: () => null, run: () => {}, terminals: () => [], terminalRows: () => null }));
const { draftIn, clearKeys } = await import("../defaults/mods/yuzora-chat/draft.js");

const wide = (ch: string) => /[ᄀ-ᅟ⺀-꓏가-힣豈-﫿︰-﹏＀-｠￠-￦]/.test(ch);
// A row as the app's view gives it: a cell per character, a wide one once (its spacer isn't listed).
const row = (s: string, wrapped = false) => ({ cells: [...s].map((ch) => ({ text: ch, wide: wide(ch) })), wrapped });
const rows = (...lines: string[]) => lines.map((l) => row(l));
const RULE = "─".repeat(40);

test("Claude Code's box with nothing typed: its hint isn't a draft", () => {
  expect(draftIn(rows(RULE, '❯ Try "fix the failing test"', RULE), { row: 1, col: 2 })).toEqual({ text: "" });
});

test("what is typed, and whether the cursor is at its end", () => {
  const box = rows(RULE, "❯ first line", "  second line", RULE);
  expect(draftIn(box, { row: 2, col: 13 })).toEqual({ text: "first line\nsecond line", atEnd: true });
  // Moved up to fix a word: the keys that empty the box would leave the line under it.
  expect(draftIn(box, { row: 1, col: 5 })).toEqual({ text: "first line\nsecond line", atEnd: false });
  expect(draftIn(box, { row: 2, col: 5 })?.atEnd).toBe(false);
  // A new line started under the text: everything is before the cursor.
  expect(draftIn(rows(RULE, "❯ one", "  ", RULE), { row: 2, col: 2 })).toEqual({ text: "one", atEnd: true });
});

test("Codex's box: a mark, no rules, an empty row under it", () => {
  expect(draftIn(rows("› Ask Codex to do anything", "", "  gpt-5 high"), { row: 0, col: 2 })).toEqual({ text: "" });
  expect(draftIn(rows("› fix it", "", "  gpt-5 high"), { row: 0, col: 8 })).toEqual({ text: "fix it", atEnd: true });
});

test("pi at work labels its rule", () => {
  const box = rows("── ⠦ Working " + RULE, "keep going", RULE);
  expect(draftIn(box, { row: 1, col: 10 })).toEqual({ text: "keep going", atEnd: true });
});

test("a box taller than it shows is read in part", () => {
  const box = rows("─── ↑ 2 more " + RULE, "line three", "line four", RULE);
  expect(draftIn(box, { row: 2, col: 9 })).toEqual({ text: "…\nline three\nline four", partial: true });
});

test("rows the terminal or the agent wrapped join as one line", () => {
  const narrow = "─".repeat(20);
  // The terminal wrapped it: as it is.
  expect(draftIn([row(narrow), row("❯ abcdef", true), row("  ghi"), row(narrow)], { row: 2, col: 5 })?.text).toBe("abcdefghi");
  // The agent wrapped it (the next word wouldn't fit before the box's last two columns): a space.
  expect(draftIn(rows(narrow, "❯ aaaa bbbb cccc", "  dddd", narrow), { row: 2, col: 6 })?.text).toBe("aaaa bbbb cccc dddd");
  // Between wide characters, none.
  expect(draftIn(rows(narrow, "❯ 一二三四五六七", "  八九", narrow), { row: 2, col: 6 })?.text).toBe("一二三四五六七八九");
});

test("wide characters count two columns for the cursor", () => {
  expect(draftIn(rows(RULE, "❯ 你好世界", RULE), { row: 1, col: 10 })).toEqual({ text: "你好世界", atEnd: true });
  expect(draftIn(rows(RULE, "❯ 你好世界", RULE), { row: 1, col: 6 })?.atEnd).toBe(false);
});

test("no input box around the cursor", () => {
  expect(draftIn(rows(RULE, "❯ hi", RULE), { row: 0, col: 3 })).toBeNull();
  expect(draftIn(rows("Select a model", "  1. Opus", "  2. Sonnet"), { row: 1, col: 2 })).toBeNull();
});

test("clearKeys goes to the end of the line, then Backspace over every character and line", () => {
  // 4 characters with the line break, 2 lines, 2 more.
  expect(clearKeys("a\nbc")).toEqual(["ctrl-e", ...Array(4 + 2 + 2).fill("backspace")]);
});
