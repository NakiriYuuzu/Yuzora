// The ACP view's pure parts (defaults/mods/yuzora-acp/model.js). Run from app/: bun test scripts/yuzora-acp.test.ts
import { expect, test } from "bun:test";
import { base, diffLines, draft, moving, progress, rel, rows, shimmer, thinking } from "../defaults/mods/yuzora-acp/model.js";

const t = (phase: string, entries: any[] = [], permission: any = null) => ({ rev: 1, phase: { type: phase }, entries, permission });

test("Enter sends the text without the line break it just made, wherever the cursor was", () => {
  expect(draft("fix the tests\n", 14)).toBe("fix the tests");
  expect(draft("fix\n the tests", 4)).toBe("fix the tests");
  expect(draft("line one\nline two\n", 18)).toBe("line one\nline two");
  expect(draft("  \n", 3)).toBe("");
  expect(draft("no break", 3)).toBe("no break");
});

test("the stream ends with what the session is doing, then the row it scrolls to", () => {
  expect(rows(null).map((r) => r.kind)).toEqual(["starting", "end"]);
  expect(rows(t("ready", [{ type: "user", text: "hi" }])).map((r) => r.kind)).toEqual(["entry", "end"]);
  const tool = { type: "tool", id: "x", status: "pending" };
  expect(rows(t("working", [{ type: "user", text: "hi" }, tool])).map((r) => r.kind)).toEqual(["entry", "entry", "working", "end"]);
  // Streaming text, or a question waiting, says enough on its own.
  expect(rows(t("working", [{ type: "agent", text: "a" }])).map((r) => r.kind)).toEqual(["entry", "end"]);
  expect(rows(t("working", [tool], { tool: "x", title: "Edit", options: [] })).map((r) => r.kind)).toEqual(["entry", "end"]);
});

test("only a streaming thought or a waiting session moves", () => {
  expect(moving(null)).toBe(true);
  expect(moving(t("working", [{ type: "thought", text: "…" }]))).toBe(true);
  expect(moving(t("working", [{ type: "agent", text: "…" }]))).toBe(false);
  expect(moving(t("working", [], { tool: "x", title: "", options: [] }))).toBe(false);
  expect(moving(t("ready", [{ type: "thought", text: "…" }]))).toBe(false);
  expect(thinking(t("working", [{ type: "user" }, { type: "thought" }]), 1)).toBe(true);
  expect(thinking(t("ready", [{ type: "thought" }]), 0)).toBe(false);
});

test("the shimmer is the text, in runs of color, with the band moving", () => {
  const a = shimmer("Thinking", 6, "#000000", "#ffffff");
  expect(a.map(([s]) => s).join("")).toBe("Thinking");
  expect(a.some(([, c]) => c === "#ffffff")).toBe(true);
  expect(shimmer("Thinking", 7, "#000000", "#ffffff")).not.toEqual(a);
  expect(shimmer("Thinking", 0, "#000000", "#ffffff")).toEqual([["Thinking", "#000000"]]);
});

test("a diff shows what changed with a little around it", () => {
  expect(diffLines("hello\n", "hello, ACP\n")).toEqual([{ kind: "del", text: "hello" }, { kind: "add", text: "hello, ACP" }]);
  expect(diffLines(null, "a\nb\n")).toEqual([{ kind: "add", text: "a" }, { kind: "add", text: "b" }]);
  const old = Array.from({ length: 20 }, (_, i) => `l${i}`).join("\n") + "\n";
  const next = old.replace("l10\n", "L10\n");
  expect(diffLines(old, next, 1)).toEqual([
    { kind: "gap", count: 9 }, { kind: "same", text: "l9" }, { kind: "del", text: "l10" }, { kind: "add", text: "L10" },
    { kind: "same", text: "l11" }, { kind: "gap", count: 8 },
  ]);
  expect(diffLines("a\n".repeat(3), "b\n".repeat(3), 3, 2).map((l) => l.kind)).toEqual(["del", "del", "del", "add", "add", "add"]);
});

test("small words", () => {
  expect(base("/w/src/main.rs")).toBe("main.rs");
  expect(base("C:\\w\\a.txt")).toBe("a.txt");
  expect(rel("/w/src/main.rs", "/w/")).toBe("src/main.rs");
  expect(rel("/elsewhere/a.txt", "/w")).toBe("/elsewhere/a.txt");
  expect(progress([{ status: "completed" }, { status: "pending" }])).toEqual({ done: 1, all: 2 });
});
