import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { addFiles, effortCommand, fileContent, messageWithFiles, modelStep, modelWindow, pastedImage, selectorKind } from "../defaults/mods/yuzora-chat/controls.js";

// Pure decisions used by the native components, without loading GPUI in Bun.
function decision(module: string, name: string) {
  const js = readFileSync(new URL("../defaults/mods/yuzora-chat/" + module + ".js", import.meta.url), "utf8");
  return new Function(js.replace(/^import .*;$/gm, "").replaceAll("export function", "function") + "\nreturn " + name + ";")();
}

test("attachment chips only expand text explicitly, quote paths and reject unsafe names", () => {
  const files = addFiles([], ["/a/photo.PNG", "/a/b c.md", "/a/photo.PNG"]);
  expect(files).toHaveLength(2);
  expect(messageWithFiles("go", files, false, "pi")).toBe('/a/photo.PNG\n@"/a/b c.md"\ngo');
  expect(() => messageWithFiles("go", files, true, "pi")).toThrow("Local paths");
  expect(() => addFiles([], ["/tmp/file\n/command"])).toThrow();
  expect(() => addFiles([], ["file.txt"])).toThrow();
  expect(() => addFiles([], Array.from({ length: 9 }, (_, i) => "/file" + i))).toThrow();
  expect(fileContent("a\r\nb")).toBe("a\nb");
  expect(() => fileContent("x\u0000")).toThrow();
  expect(() => fileContent("字".repeat(5500))).toThrow();
  const fence = "\x60".repeat(3);
  const content = [{ name: "snippet", text: fileContent("line\n" + fence) }];
  expect(messageWithFiles("", content, true, "codex")).toBe("File snippet\n" + fence + "\x60\nline\n" + fence + "\n" + fence + "\x60");
});

test("only recognised picker protocols navigate the real agent", () => {
  const targets = ["claude", "agy", "codex", "pi"];
  expect(targets.map(effortCommand)).toEqual(["/effort", "/effort", "/model", "/thinking"]);
  expect(targets.map((a) => pastedImage({ name: "x.png" }, a))).toEqual([true, true, true, false]);
  expect(effortCommand("shell")).toBeNull();
  const p = { q: "Switch model? This uses more tokens.", options: ["Yes", "No"] };
  expect(selectorKind(p)).toBeNull();
  expect(selectorKind({ ...p, selector: "model" })).toBe("Model");
  expect(selectorKind({ ...p, selector: "effort" })).toBe("Reasoning effort");
});

test("a short pane keeps the cursor visible and moving through all pages never wraps", () => {
  for (const height of [290, 420, 840]) {
    const total = 53;
    for (let position = 1; position <= total; position++) {
      const offset = Math.min(Math.max(0, position - 6), total - 10);
      const options = Array.from({ length: 10 }, (_, i) => "Model " + (offset + i + 1));
      const p = { options, position, total, sel: position - offset - 1 };
      const { start, count } = modelWindow(p, height);
      expect(count).toBe(height === 290 ? 1 : height === 420 ? 3 : 7);
      expect(p.options.slice(start, start + count)).toContain("Model " + position);
      expect(position + modelStep(p, count)).toBe(Math.min(total, position + count));
      expect(position + modelStep(p, -count)).toBe(Math.max(1, position - count));
    }
  }
});

test("permissions and ordinary questions stay distinct", () => {
  const approval = decision("ai-tool-approval", "isApproval");
  expect(approval({ q: "Bash command\nDo you want to proceed?", options: ["Yes", "Yes, always", "No"] })).toBe(true);
  expect(approval({ q: "Read file", options: ["Allow once", "Deny"] })).toBe(true);
  expect(approval({ q: "Prefer a dark theme?", options: ["Yes", "No"] })).toBe(false);
});

test("the context meter reports remaining, prefers a live footer and never invents a capacity", () => {
  const left = decision("ai-context-meter", "remaining");
  expect(left({ usage: { ctx: 20 } })).toBeNull();
  expect(left({ usage: { ctx: 130, win: 100 } })).toBe(0);
  expect(left({ usage: { ctx: 30, win: 100 }, screen: { ctxPct: 0 } })).toBe(100);
  expect(left({ usage: { ctx: 337, win: 1000 } })).toBe(66.3);
  expect(left({ screen: { ctxPct: 97.8 } })).toBe(2.2);
  expect(left({ screen: { ctxPct: 0.4 } })).toBe(99.6);
  expect(left({ screen: { remaining: 96.8 } })).toBe(96.8);
  // Claude can reserve space for compaction and use a non-standard window.
  expect(left({ agent: "claude", usage: { ctx: 91400, win: 200000 } })).toBeNull();
  expect(left({ agent: "claude", usage: { ctx: 91400, win: 200000 }, screen: { remaining: 71 } })).toBe(71);
  expect(left({ agent: "claude", usage: { ctx: 90542, win: 200000, limit: 428000 }, screen: { statusLeft: 51 } })).toBe(78.8);
  expect(left({ agent: "claude", screen: { statusLeft: 51 } })).toBe(51);
  expect(left({ agent: "agy", screen: { statusLeft: 0 } })).toBe(0);
  expect(left({ agent: "agy", usage: { ctx: 25000 }, screen: { statusLeft: 95 } })).toBe(95);
  expect(left({ agent: "agy", usage: { ctx: 25000 }, screen: { win: 512000 } })).toBe(95.1);
});
