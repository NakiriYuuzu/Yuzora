import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { breaks } from "../defaults/mods/yuzora-chat/mermaid.js";
import { all, cx, by, element, load, openGate, pass, settle, state, tree, words, zoom } from "./yuzora-chat-fixture";
import { actOf, addFiles, answersOf, askLine, brandOf, cardRooms, carryEffort, clip, cutNote, effortCommand, fileContent, filterModels, levelName, mergeTicks, messageWithFiles, modelName, modelStep, modelWindow, numberOf, openQuestions, optionAt, pastedImage, plainMarks, sameQuestion, selectorKind, shareRoom, takesText, trackIndex, unseen } from "../defaults/mods/yuzora-chat/controls.js";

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

test("a dialog's options act by their role, never by their words", () => {
  const p = { kind: "question", multi: true, options: [{ label: "Yes" }, { label: "Type something", role: "other" }, { label: "Submit", role: "submit" }, { label: "Cancel", role: "cancel" }] };
  expect(p.options.map((_o, i) => actOf(p, i))).toEqual([{ toggle: 0 }, { write: true }, { submit: true }, { pick: 3 }]);
  expect(actOf({ ...p, multi: false }, 0)).toEqual({ pick: 0 });
  expect(actOf(p, 9)).toBeNull();
  expect(takesText(p)).toBe(true);
  expect(takesText({ ...p, stuck: "The question is hidden." })).toBe(false);
  expect(takesText({ kind: "question", options: [] })).toBe(true);
  expect(takesText({ kind: "question", options: [{ label: "Yes" }] })).toBe(false);
  expect(takesText({ kind: "question", options: [{ label: "Yes" }], via: "message" })).toBe(true);
  expect(takesText({ kind: "menu", options: [] })).toBe(false);
  expect(takesText(null)).toBe(false);
});

test("a model's id reads as Claude Code's list names it", () => {
  const names = { "claude-haiku-5-5": "Haiku 5.5", "claude-haiku-4-5-20251001": "Haiku 4.5", "claude-opus-5": "Opus 5",
    "claude-opus-5-6[1m]": "Opus 5.6[1m]", "Opus 5.6": "Opus 5.6", "gpt-6 [openai]": "gpt-6", "gpt-5.5": "gpt-5.5" };
  for (const [id, name] of Object.entries(names)) expect(modelName(id)).toBe(name);
  expect(modelName(null)).toBe("");
});

test("a tick shows as the person left it until the CLI shows the same", () => {
  const ticks = new Map([[0, true], [1, false]]);
  expect([...mergeTicks([{ checked: false }, { checked: true }], ticks)]).toEqual([[0, true], [1, false]]);
  expect([...mergeTicks([{ checked: true }, { checked: true }], ticks)]).toEqual([[1, false]]);
});

test("a level is kept across models by name, then by its place", () => {
  const four = ["low", "medium", "high", "max"];
  expect(carryEffort("High", four, ["low", "high"])).toBe("high");
  expect(carryEffort("max", four, ["off", "on"])).toBe("on");
  expect(carryEffort("medium", four, ["a", "b", "c", "d"])).toBe("b");
  expect(carryEffort("unknown", four, ["low"])).toBeNull();
  expect(carryEffort("low", four, undefined)).toBeNull();
  expect([trackIndex(-1, 4), trackIndex(0.49, 4), trackIndex(1, 4)]).toEqual([0, 1, 3]);
  expect([levelName("medium"), levelName("medium", true), levelName("xhigh"), levelName("XHigh", true)]).toEqual(["Medium", "Med", "Extra high", "X-High"]);
});

test("areas that share a card's room take what they hold, and give the rest to the others", () => {
  expect(shareRoom(400, [100, 80], [0.45, 0.55])).toEqual([100, 80]);
  expect(shareRoom(400, [600, 80], [0.45, 0.55])).toEqual([320, 80]);
  expect(shareRoom(400, [60, 900], [0.45, 0.55])).toEqual([60, 340]);
  expect(shareRoom(400, [600, 900], [0.45, 0.55])).toEqual([180, 220]);
  expect(shareRoom(400, [Infinity, 0, Infinity], [0.45, 0.3, 0.55])).toEqual([180, 0, 220]);
  expect(shareRoom(300, [50, 500, 100], [1, 1, 1])).toEqual([50, 150, 100]);
  // A floor comes first, in order, and there is never less than nothing.
  expect(shareRoom(200, [900, 900], [0.1, 0.9], [83, 40])).toEqual([83, 117]);
  expect(shareRoom(100, [900, 900], [0.5, 0.5], [83, 40])).toEqual([83, 17]);
  expect(shareRoom(-50, [900, 900], [0.5, 0.5], [83, 40])).toEqual([0, 0]);
  const areas = [{ want: 900, weight: 1, floor: 83 }, { want: 30, weight: 1, floor: 40 }];
  expect(cardRooms(200, 40, areas)).toEqual([130, 30]);
  expect(cardRooms(150, 40, areas)).toBeNull();
});

test("one line break in a reply stays one, except where Markdown gives it a meaning", () => {
  const same = (s: string) => expect(breaks(s)).toBe(s);
  expect(breaks("one\ntwo\n\nthree")).toBe("one  \ntwo\n\nthree");
  for (const s of ["- a\n- b", "1. a\n2. b", "Title\n===", "Title\n---", "a | b\n--- | ---", "```\na\nb\n```", "> a\n> b", "    a\n    b", "# a\nb", "a  \nb"]) same(s);
  expect(breaks("a\nb\n```js\nx\ny\n```\nc\nd")).toBe("a  \nb\n```js\nx\ny\n```\nc  \nd");
});

test("the model list is searched by every word, and a mark is only given to a known name", () => {
  const models = [{ label: "gpt-5.4 mini", desc: "OpenAI" }, { label: "Claude Opus", desc: "Anthropic" }];
  expect(filterModels(models, " open MINI ")).toEqual([models[0]]);
  expect(filterModels(models, "")).toEqual(models);
  expect(filterModels(models, "opus openai")).toEqual([]);
  expect(["Opus 4.6", "gemini-3-pro", "gpt-5.4", "o3", "qwen3"].map((l) => brandOf(l, "pi"))).toEqual(["claude", "gemini", "codex", "codex", null]);
  expect(brandOf("Default (recommended)", "claude")).toBe("claude");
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

// ---- the cards that wait for the person ----

const { palette } = load("./ui.js");
const { Asks, askActions, askKeys, menuCard, questionCard } = load("./ai-question.js");
const { toolApproval } = load("./ai-tool-approval.js");
const { scrollArea } = load("./scroll.js");
const theme = palette({ background: "#09090b" });

function setup(over: any = {}) {
  const calls: any[] = [], back: any[] = [], held: any[] = [];
  const chat: any = {
    want: "t1", inputFor: "t1", epoch: 1, state: { agent: "claude", terminal: "t1" }, paneWidth: 680, paneHeight: 800, boxHeight: 150, inputFocused: true, notice: null, acx: cx, input: state(),
    chatd: { call: (op: string, args: any) => new Promise((resolve) => calls.push({ op, args, resolve })) },
    canSend: () => true, agentName: () => "Claude Code", redraw() {}, takeBack() {}, putAway(p: any) { this.away = p.id; }, toTerminal() { this.left = true; },
    bringBack: (text: string, why: string) => back.push([text, why]), handBack: (t: string, text: string) => held.push([t, text]), keys: (keys: string[]) => calls.push({ op: "keys", args: keys }),
    md: (id: string, text: string) => element("md", id).child(text), plain: (_id: string, text: string) => element("plain").child(text), ...over,
  };
  chat.asks = new Asks(chat);
  if (!over.gated) openGate(chat.asks);
  const show = (prompt: any) => { chat.state.prompt = prompt; chat.asks.sync(); };
  const draw = () => {
    const p = chat.asks.shown();
    return tree((p.kind === "approval" ? toolApproval : p.kind === "menu" ? menuCard : questionCard)(chat, p, theme));
  };
  const acts = () => calls.filter((c) => c.op === "answer").map((c) => c.args.act);
  const type = (text: string) => { chat.asks.field.set_value(text); chat.asks.field.emit("change"); };
  // As the app would tell them, by part of the card.
  const sizes = (o: Record<string, number>) => { for (const [k, h] of Object.entries(o)) chat.asks.sizes.set(/^-?\d+$/.test(k) ? Number(k) : k, h); };
  return { chat, calls, back, held, show, draw, acts, type, sizes };
}
const ask = (over = {}) => ({ id: "q1", kind: "question", q: "Which one?", options: [{ label: "Red", desc: "Warm" }, { label: "Blue" }], sel: 0, ...over });
const OTHER = { label: "Type something.", role: "other" };
const YES = [{ label: "Yes", n: 1 }, { label: "Yes, and don't ask again for npm commands in this project", n: 2 }, { label: "No", n: 3 }];
const approve = (over = {}) => ({ id: "a1", kind: "approval", header: "Bash command", q: "Do you want to proceed?", detail: "npm test", options: YES, sel: 0, ...over });
const press = (list: any[], id: string) => by(list as any, id)!.on.on_click?.({}, cx);
const roomOf = (list: any[], id: string) => by(list as any, id)?.props.max_h;

test("the sentence that asks is found in a long question, and marks of code and bold go", () => {
  expect(askLine("Some context.\n\n1. one\n2. two\n\nWhich one should I take?")).toBe("Which one should I take?");
  expect(askLine("Should I go on? There is little time left.")).toBe("Should I go on?");
  expect(askLine("先說明背景。要採用哪一種做法？")).toBe("要採用哪一種做法？");
  expect(askLine("A line that\nwraps, does it?")).toBe("A line that wraps, does it?");
  expect(askLine("Pick one")).toBe("Pick one");
  expect(askLine("")).toBe("");
  expect(plainMarks("run `cargo test` in **app**")).toBe("run cargo test in app");
  expect(plainMarks("src/**/*.ts and lib/**")).toBe("src/**/*.ts and lib/**");
});

test("a digit takes the option with that number, or the one in that place when none has one", () => {
  const numbered = [{ label: "a", n: 4 }, { label: "b", n: 5 }, { label: "c", n: null }];
  expect([0, 1, 2].map((i) => numberOf(numbered, i))).toEqual([4, 5, null]);
  expect([4, 1, 3].map((d) => optionAt(numbered, d))).toEqual([0, -1, -1]);
  expect(optionAt([{ label: "a" }, { label: "b" }], 2)).toBe(1);
});

test("a request that shows only in part can be refused and not allowed, whichever way it is answered", async () => {
  const over = [{ cut: { above: 67, below: 3 } }, { cut: true }, { detail: "", q: "" }];
  for (const o of over) {
    const { chat, show, draw, acts } = setup();
    show(approve(o));
    const list = draw();
    expect(by(list, "yzc-ask-terminal")).toBeDefined();
    press(list, "yzc-ask-terminal");
    expect(chat.left).toBe(true);
    for (const i of [0, 1]) expect(by(list, "yzc-opt-" + i)!.on.on_click).toBeUndefined();
    chat.asks.press(0);
    chat.asks.press(1);
    chat.asks.at = 0;
    chat.asks.enter("");
    expect(chat.notice).toBe(cutNote(approve(o)));
    chat.asks.send({ pick: 1 });
    await settle();
    expect(acts()).toEqual([]);
    press(draw(), "yzc-opt-2");
    await settle();
    expect(acts()).toEqual([{ pick: 2 }]);
  }
  expect(cutNote(approve(over[0]))).toBe("The terminal has 67 more lines above and 3 below. Read all of it there before you allow it.");
  // Pills too, and Cancel still goes.
  const { chat, show, draw, acts } = setup();
  show(approve({ cut: true, options: [{ label: "Yes" }, { label: "No" }] }));
  expect(by(draw(), "yzc-opt-0")!.on.on_click).toBeUndefined();
  expect(by(draw(), "yzc-opt-0")!.props.tooltip).toBeDefined();
  chat.asks.cancel();
  await settle();
  expect(acts()).toEqual([{ cancel: true }]);
});

test("what isn't plainly a no counts as a yes, and a whole request is not held back", () => {
  const p = (label: string, role?: string) => approve({ cut: true, options: [{ label, role }] });
  for (const l of ["Yes", "Always allow", "Switch to auto mode", "Nothing to see", "Proceed"]) expect(unseen(p(l), { pick: 0 })).toBe(true);
  for (const l of ["No", "No, and tell Claude what to do differently", "Deny", "Don't run it", "Cancel"]) expect(unseen(p(l), { pick: 0 })).toBe(false);
  expect(unseen(p("Yes, and tell it how", "other"), { text: "x" })).toBe(true);
  expect(unseen(p("Tell it what to change", "other"), { text: "x" })).toBe(false);
  expect(unseen(approve(), { pick: 0 })).toBe(false);
  expect(unseen(ask({ cut: true }), { pick: 0 })).toBe(false);
  expect(cutNote(ask({ cut: { above: 1, below: 0 } }))).toBe("The terminal has 1 more line above.");
});

test("an approval shows the request first, and its options in the CLI's order, words and numbers", () => {
  const { chat, show, draw, sizes } = setup();
  const detail = Array.from({ length: 90 }, (_, i) => i + 1 + " +  row " + i).join("\n");
  show(approve({ header: "Create file", detail }));
  sizes({ detail: 1910, q: 19, 0: 38, 1: 58, 2: 38 });
  for (const [width, height, least] of [[960, 760, 200], [480, 764, 150], [480, 380, 60]]) {
    Object.assign(chat, { paneWidth: width, paneHeight: height, boxHeight: height < 480 ? 118 : 158 });
    const list = draw();
    expect(roomOf(list, "yzc-prompt-detail")).toBeGreaterThanOrEqual(least);
    expect(list.filter((n) => /^yzc-opt-\d+$/.test(n.props.id)).map((n) => words(all(n)).join("|"))).toEqual(YES.map((o) => o.n + "|" + o.label));
    expect(words(list)).toContain("90 +  row 89");
  }
});

test("a card with no room for its parts scrolls as a whole, and never outgrows the pane", () => {
  const { chat, show, draw, sizes } = setup({ paneWidth: 480, paneHeight: 380, boxHeight: 118 });
  const parts = { q: 270, ask: 52, detail: 314, notes: 76, foot: 40, 0: 94, 1: 76 };
  const free = 380 - 33 - 118;
  show(approve({ cut: true }));
  sizes({ ...parts, 2: 38 });
  let list = draw();
  expect(roomOf(list, "yzc-approval-body")).toBeGreaterThan(60);
  expect(roomOf(list, "yzc-approval-body")).toBeLessThan(free);
  expect(by(list, "yzc-prompt-detail")).toBeUndefined();
  show(ask({ multi: true, q: "Context.\n\nWhich?", page: { at: 0, total: 1 } }));
  sizes({ ...parts, notes: 0 });
  chat.asks.error = "It didn't go through.";
  sizes({ notes: 100 });
  list = draw();
  expect(roomOf(list, "yzc-ask-body")).toBeLessThan(free);
  expect(words(list)).toEqual(expect.arrayContaining(["Red", "Blue", "Submit", "It didn't go through."]));
  expect(by(list, "yzc-prompt-cancel")).toBeDefined();
});

test("a long question reads from its start with the line that asks pinned, and one that fits has no pin", () => {
  const { show, draw, sizes, chat } = setup({ paneWidth: 480, paneHeight: 764, boxHeight: 158 });
  const q = Array.from({ length: 30 }, (_, i) => "Line " + i + ".").join("\n\n") + "\n\nWhich `path` do you want?";
  show(ask({ q }));
  sizes({ q: 900, ask: 30, 0: 58, 1: 38 });
  const list = draw();
  expect(words(list)).toEqual(expect.arrayContaining([q, "Which path do you want?"]));
  expect(by(list, "yzc-ask-line")).toBeDefined();
  sizes({ q: 120 });
  expect(by(draw(), "yzc-ask-line")).toBeUndefined();
  // The question alone, too long: it is its own line, and a second copy would say nothing more.
  show(ask({ id: "q2", q: "Which one?" }));
  expect(chat.asks.sizes.size).toBe(0);
  sizes({ q: 900 });
  expect(by(draw(), "yzc-ask-line")).toBeUndefined();
});

// Bug: the host tells a height once per id, so a second dialog with rows as high as the first one's never got any.
test("each dialog's parts tell their heights under names of their own, and options fill the free room", () => {
  const { show, draw, sizes } = setup();
  const options = Array.from({ length: 14 }, (_, i) => ({ label: "Option " + i }));
  const named = () => draw().map((n) => n.props.id).filter((id) => /^yzc-size-/.test(id));
  show(ask({ options }));
  const first = named();
  expect(first.length).toBeGreaterThan(14);
  show(ask({ id: "q2", options }));
  expect(named().filter((id) => first.includes(id))).toEqual([]);
  sizes({ q: 30, foot: 22, ...Object.fromEntries(options.map((_o, i) => [i, 38])) });
  const list = draw(), room = roomOf(list, "yzc-ask-list");
  expect(room).toBeGreaterThan(400);
  expect(words(list).find((w) => / more, scroll/.test(w))).toMatch(new RegExp("^" + (14 - Math.floor((room - 20) / 40)) + " more"));
});

test("a scroll area keeps clear of its bar and fades only when something is out of view", () => {
  const area = (need?: number, color?: string) => tree(scrollArea("x", 100, element("v"), { need, color }));
  expect(by(area(100, "#000000"), "x")!.props.pr).toBeUndefined();
  expect(by(area(101, "#000000"), "x")!.props.pr).toBe(10);
  expect(area(101, "#000000").length - area(101).length).toBe(6);
  expect(by(area(Infinity, "#000000"), "x")!.props.pr).toBeUndefined();
});

test("a pill is solid where Enter goes, and has a ring only once the arrows were used", () => {
  const { chat, show, draw } = setup();
  show(approve({ options: [{ label: "Yes" }, { label: "No" }] }));
  const ringed = () => draw().filter((n) => "border_2" in n.props && n.props.border_color === theme.strong).length;
  const solid = () => ["yzc-opt-0", "yzc-opt-1"].map((id) => by(draw(), id)!.props.bg === theme.solid);
  expect([solid(), ringed()]).toEqual([[true, false], 0]);
  chat.asks.move(1);
  expect([solid(), ringed()]).toEqual([[false, true], 1]);
});

test("options out of the CLI's view are counted, and a click walks its cursor to them", () => {
  const { chat, calls, show, draw } = setup();
  show(ask({ options: [{ label: "Four", n: 4 }, { label: "Five", n: 5 }], sel: 1, more: { above: 3, below: true } }));
  const list = draw();
  expect(words(list)).toEqual(expect.arrayContaining(["3 more above", "More below", "4", "5"]));
  press(list, "yzc-ask-more-up");
  press(list, "yzc-ask-more-down");
  expect(calls.map((c) => c.args)).toEqual([["up", "up"], ["down"]]);
  press(list, "yzc-ask-more-terminal1");
  expect(chat.left).toBe(true);
});

test("a tick the CLI hides is drawn as unknown, and a tick made here stays until the CLI shows one", () => {
  const { chat, show, draw } = setup();
  const p = (checked: any) => ask({ multi: true, options: [{ label: "Lint", checked }, { label: "Tests", checked: false }] });
  show(p(null));
  expect(chat.asks.checked(0)).toBeNull();
  expect(by(draw(), "yzc-tick-0")!.props.tooltip).toContain("doesn't show");
  chat.asks.press(0);
  expect(chat.asks.checked(0)).toBe(true);
  show(p(null));
  expect(chat.asks.checked(0)).toBe(true);
  show(p(true));
  expect(chat.asks.ticks.size).toBe(0);
});

// Bug: the kit's Enter wrote a line break over the selection before the field heard of it.
test("Enter in the field is an action of its card, and sends the text as it reads", async () => {
  const { chat, show, acts, type } = setup();
  show(ask({ options: [] }));
  type("one\ntwo");
  expect(askKeys.filter((k: any) => k.context === "YzcAsk > Input" && /enter$/.test(k.keystroke)).map((k: any) => [k.keystroke, k.action]))
    .toEqual(["enter", "cmd-enter", "ctrl-enter"].map((k) => [k, "yzc_ask_send"]));
  tree(askActions(element("v"), chat))[0].on["action:yzc_ask_send"]({}, cx);
  await settle();
  expect(acts()).toEqual([{ text: "one\ntwo" }]);
});

test("the arrows leave a field of one line, and move within one of several", () => {
  const { show, draw, type } = setup();
  const context = () => by(draw(), "yzc-questions")!.props.key_context.split(" ");
  show(ask({ options: [] }));
  type("one");
  expect(context()).toContain("YzcAskLine");
  type("one\ntwo");
  expect(context()).toEqual(["YzcAsk"]);
  expect(askKeys.filter((k: any) => k.keystroke === "up").map((k: any) => k.context)).toContain("YzcAskLine > Input");
});

// Decision: changing tabs isn't sending.
test("another tab sends no text: it waits as a draft on its own tab, and comes back when the call ends", async () => {
  const { chat, back, show, draw, acts, type } = setup();
  const tabs = [{ label: "One" }, { label: "Two" }];
  const page = (at: number) => ask({ id: "p" + at, options: [{ label: "A" }, OTHER], page: { at, total: 2, tabs } });
  show(page(0));
  chat.asks.press(1);
  type("half an answer");
  press(draw(), "yzc-ask-tab-1");
  await settle();
  expect(acts()).toEqual([{ page: 1 }]);
  show(page(1));
  expect(chat.asks.field.value()).toBe("");
  expect(back).toEqual([]);
  show(page(0));
  expect([chat.asks.write, chat.asks.field.value()]).toEqual([true, "half an answer"]);
  show(null);
  expect(back).toEqual([["half an answer", "The question closed before you sent this."]]);
});

test("Submit sends what is in the field first, and Esc gives it up", async () => {
  const { chat, calls, back, show, acts, type } = setup();
  const p = ask({ multi: true, options: [{ label: "Lint" }, OTHER, { label: "Submit", role: "submit" }] });
  show(p);
  chat.asks.press(1);
  type("smoke");
  chat.asks.press(2);
  await settle();
  calls[0].resolve({ ok: true });
  await settle();
  expect(acts()).toEqual([{ text: "smoke" }, { submit: true }]);
  show({ ...p, id: "q2" });
  chat.asks.press(1);
  type("no");
  chat.asks.leave();
  show(null);
  expect(back).toEqual([]);
});

test("an emptied field takes the CLI's own row back in a multi-select, and Codex's row goes without a note", async () => {
  const { chat, show, acts, type } = setup();
  show(ask({ multi: true, options: [{ label: "Lint" }, { ...OTHER, checked: true, desc: "smoke" }] }));
  chat.asks.press(1);
  expect(chat.asks.field.value()).toBe("smoke");
  type("");
  chat.asks.sendField();
  await settle();
  expect(acts().at(-1)).toEqual({ text: "" });
  const codex = setup({ state: { agent: "codex", terminal: "t1" } });
  codex.show(ask({ options: [{ label: "Red" }, { label: "None of the above", role: "other" }] }));
  codex.chat.asks.press(1);
  codex.chat.asks.sendField();
  await settle();
  expect(codex.acts()).toEqual([{ pick: 1 }]);
});

test("what the CLI has in its own row opens in the field, and isn't given back once it is written over", async () => {
  const { chat, calls, show, acts, type, held } = setup({ state: { agent: "codex", terminal: "t1" } });
  const note = [{ label: "Red" }, { label: "None of the above", role: "other", desc: "an old note" }];
  show(ask({ options: note }));
  chat.asks.press(1);
  expect(chat.asks.field.value()).toBe("an old note");
  type("a new one");
  chat.asks.sendField();
  await settle();
  calls[0].resolve({ ok: true, back: "an old note" });
  await settle();
  expect([acts(), held]).toEqual([[{ text: "a new one" }], []]);
  // Never opened here: the person hasn't seen that it goes.
  show(ask({ id: "q2", options: note }));
  chat.asks.enter("typed below");
  await settle();
  calls[1].resolve({ ok: true, back: "an old note" });
  await settle();
  expect(held).toEqual([["t1", "an old note"]]);
  // Its box isn't ticked: Submit takes it along all the same.
  const several = setup();
  several.show(ask({ multi: true, options: [{ label: "Lint" }, { ...OTHER, checked: false, desc: "smoke" }, { label: "Submit", role: "submit" }] }));
  several.chat.asks.press(1);
  several.chat.asks.press(2);
  await settle();
  expect(several.acts()[0]).toEqual({ text: "smoke" });
});

test("text a cancel or another question overtook is given back, to the terminal it was for", async () => {
  const { chat, calls, back, held, show, acts, type } = setup();
  const multi = ask({ multi: true, options: [{ label: "Lint" }, OTHER] });
  show(multi);
  chat.asks.press(0);
  await settle();
  chat.asks.press(1);
  type("mine");
  chat.asks.sendField();
  chat.asks.cancel();
  await settle();
  expect(acts()).toEqual([{ toggle: 0 }, { cancel: true }]);
  calls[0].resolve({ ok: true });
  await settle();
  expect(back).toEqual([["mine", "The question changed before your answer got there."]]);
  // Refused after the person went to another terminal.
  show(ask({ id: "q2", options: [] }));
  type("late");
  chat.asks.sendField();
  await settle();
  chat.asks.reset();
  Object.assign(chat, { want: "t2", inputFor: "t2", epoch: 2, state: { agent: "pi", terminal: "t2", prompt: null } });
  calls.at(-1).resolve({ error: "Didn't go through.", back: "late" });
  await settle();
  expect(held).toEqual([["t1", "late"]]);
  expect(back.length).toBe(1);
});

test("a draft belongs to the terminal it was written in", () => {
  const { chat, back, held, show, type } = setup();
  show(ask({ options: [] }));
  type("for t1");
  chat.asks.reset();
  Object.assign(chat, { want: "t2", inputFor: "t2", epoch: 2 });
  show(ask({ options: [] }));
  expect(chat.asks.field.value()).toBe("");
  chat.asks.reset();
  Object.assign(chat, { want: "t1", inputFor: "t1", epoch: 3 });
  show(ask({ options: [] }));
  expect(chat.asks.field.value()).toBe("for t1");
  expect([back, held]).toEqual([[], []]);
});

test("a refusal frees the card and leaves the text in its field", async () => {
  const { chat, calls, back, show, draw, type } = setup();
  show(ask({ options: [] }));
  type("mauve");
  chat.asks.sendField();
  await settle();
  calls[0].resolve({ error: "The screen didn't change.", back: "mauve" });
  await settle();
  expect(chat.asks.busy).toBeNull();
  expect(chat.asks.field.value()).toBe("mauve");
  expect(words(draw())).toContain("The screen didn't change.");
  show(null);
  expect(back.map((b) => b[0])).toEqual(["mauve"]);
});

test("a second call of the same question can be answered: again() starts it over", async () => {
  const { chat, calls, show, acts } = setup();
  show(ask());
  chat.asks.press(0);
  await settle();
  calls[0].resolve({ ok: true });
  await settle();
  chat.asks.press(1);
  await settle();
  expect(acts().length).toBe(1);
  chat.asks.again();
  chat.asks.press(1);
  await settle();
  expect(acts()).toEqual([{ pick: 0 }, { pick: 1 }]);
  // While the first answer is still on its way, the start waits for it.
  calls[1].resolve({ ok: true });
  await pass(5000);
  chat.asks.press(0);
  chat.asks.again();
  expect(chat.asks.busy).toEqual({ pick: 0 });
  await settle();
  calls[2].resolve({ ok: true });
  await settle();
  expect(chat.asks.busy).toBeNull();
});

test("the field stands under a chosen option that has its notes open, else in place of the own-answer row", () => {
  const { chat, show, draw } = setup();
  const options = [{ label: "Red" }, { label: "Green" }, { label: "None of the above", role: "other" }];
  const place = () => draw().map((n) => n.props.id).filter((id) => /^yzc-(opt-\d|ask-field)$/.test(id));
  show(ask({ options, sel: 1, typing: { text: "" } }));
  expect(place()).toEqual(["yzc-opt-0", "yzc-opt-1", "yzc-ask-field", "yzc-opt-2"]);
  show(ask({ id: "q2", options }));
  chat.asks.press(2);
  expect(place()).toEqual(["yzc-opt-0", "yzc-opt-1", "yzc-ask-field"]);
});

test("a stuck question has no field, no keys and a way to the terminal, and can still be left", async () => {
  const { chat, show, draw, acts } = setup();
  show(ask({ options: [OTHER, { label: "Submit", role: "submit" }], multi: true, typing: { text: "a\nb" }, stuck: "Edit this in the terminal." }));
  const list = draw();
  for (const id of ["yzc-ask-field", "yzc-ask-submit", "yzc-opt-1"]) expect(by(list, id)).toBeUndefined();
  expect(by(list, "yzc-opt-0")!.on.on_click).toBeUndefined();
  expect(words(list)).toEqual(expect.arrayContaining(["Edit this in the terminal.", "Open the terminal"]));
  chat.asks.press(0);
  chat.asks.enter("text");
  press(list, "yzc-prompt-cancel");
  await settle();
  expect(acts()).toEqual([{ cancel: true }]);
});

test("a review with open questions names them and its Submit waits", async () => {
  const { chat, show, draw, acts } = setup();
  const p = ask({ q: "Ready to submit?", detail: "Colour: Red\nUnanswered: Size, Shape", options: [{ label: "Submit", role: "submit" }, { label: "Cancel", role: "cancel" }], page: { at: 2, total: 3, review: true, tabs: [] } });
  expect(openQuestions(p)).toBe("Answer Size and Shape first.");
  show(p);
  expect(by(draw(), "yzc-opt-0")!.on.on_click).toBeUndefined();
  chat.asks.enter("");
  await settle();
  expect([chat.notice, acts()]).toEqual(["Answer Size and Shape first.", []]);
  expect(openQuestions({ ...p, detail: "Colour: Red" })).toBeNull();
});

test("several questions in one message are answered page by page and go as one message", async () => {
  const { chat, calls, show, draw, acts, type } = setup({ state: { agent: "codex", terminal: "t1" } });
  const p = { id: "m1", kind: "question", via: "message", q: "All of them", options: [], questions: [
    { q: "Which colour?", header: "Colour", options: [{ label: "Red" }, { label: "Blue" }] },
    { q: "Which checks?", header: "Checks", multi: true, options: [{ label: "Lint" }, { label: "Tests" }] },
    { q: "What name?", options: [] }] };
  show(p);
  expect(words(draw())).toEqual(expect.arrayContaining(["Colour", "1/3", "Red", "Type your own answer", "Next"]));
  press(draw(), "yzc-opt-1");
  expect(words(draw())).toContain("2/3");
  press(draw(), "yzc-opt-1");
  press(draw(), "yzc-opt-0");
  press(draw(), "yzc-ask-submit");
  expect(words(draw())).toEqual(expect.arrayContaining(["3/3", "Send answers"]));
  type("Yuzora");
  expect(acts()).toEqual([]);
  press(draw(), "yzc-ask-submit");
  await settle();
  expect(calls[0].args).toEqual({ terminal: "t1", prompt: { id: "m1" }, act: { text: "Colour: Blue\nChecks: Lint, Tests\nWhat name?: Yuzora" } });
  expect(answersOf(p, []).open).toEqual([0, 1, 2]);
});

test("the hints say what the keys do on this card, and a narrow pane drops the number column", () => {
  const { chat, show, draw } = setup();
  const hint = () => words(draw()).find((w) => /↵|↑↓|as a message/.test(w)) ?? "";
  show(ask());
  expect(hint()).toBe("↑↓ move · ↵ choose");
  show(ask({ id: "q2", multi: true, options: [{ label: "A" }, { label: "Next", role: "next" }] }));
  expect(hint()).toBe("↑↓ move · space select · Next sends");
  show(ask({ id: "q3", options: [] }));
  expect(hint()).toBe("↵ send");
  show(ask({ id: "q4", via: "message" }));
  expect(hint()).toBe("Your answer goes to Claude Code as a message");
  show(ask({ id: "q5" }));
  expect(words(draw())).toContain("2");
  chat.paneWidth = 170;
  expect(words(draw())).not.toContain("2");
});

test("leaving one page of agy's call says that it skips the rest", () => {
  const { chat, show, draw } = setup();
  const tip = () => by(draw(), "yzc-prompt-cancel")!.props.tooltip;
  show(ask({ page: { at: 0, total: 3 } }));
  expect(tip()).toBe("Cancel (Esc)");
  chat.state.agent = "agy";
  expect(tip()).toBe("Skip the rest (Esc)");
});

test("a menu shows its own cursor, what stands over it and every description", async () => {
  const { chat, calls, show, draw, acts } = setup();
  show({ id: "m", kind: "menu", header: "Resume", q: "Pick a session", options: [{ label: "One", desc: "first" }, { label: "Two", desc: "second", checked: true }], sel: 1, more: { above: 0, below: 4 } });
  for (const width of [680, 400]) {
    chat.paneWidth = width;
    expect(words(draw())).toEqual(expect.arrayContaining(["Resume", "Pick a session", "One", "first", "Two", "second"]));
  }
  expect(by(draw(), "yzc-opt-1")!.props.bg).toBe(theme.raised);
  press(draw(), "yzc-menu-key-down");
  press(draw(), "yzc-opt-0");
  await settle();
  expect(calls[0].args).toEqual(["down"]);
  expect(acts()).toEqual([{ pick: 0 }]);
});

// ---- what a card takes, and when ----

const kinds = {
  approval: (over = {}) => approve({ options: [{ label: "Yes", n: 1 }, { label: "Always", n: 2 }, { label: "No", n: 3 }], ...over }),
  question: (over = {}) => ask(over),
  menu: (over = {}) => ({ id: "m", kind: "menu", q: "Theme", options: [{ label: "Dark", n: 1 }, { label: "Light", n: 2 }], sel: 0, ...over }),
};

// Bug: an empty Enter took the first choice that showed ("always allow") when the CLI's cursor row was out of view.
test("an empty Enter grants nothing the person didn't move to, and takes nothing that isn't highlighted", async () => {
  for (const [kind, make] of Object.entries(kinds)) {
    const { chat, show, draw, acts, calls } = setup();
    show(make({ sel: null, more: { above: 1, below: 0 } }));
    const lit = () => draw().filter((n) => /^yzc-opt-\d$/.test(n.props.id) && ![undefined, "#00000000", theme.hover].includes(n.props.bg)).length;
    expect([kind, chat.asks.at, lit()]).toEqual([kind, null, 0]);
    chat.asks.enter("");
    await settle();
    expect([kind, acts(), /Click an answer/.test(chat.notice ?? "")]).toEqual([kind, [], kind === "approval"]);
    if (kind === "menu") continue;
    // The first arrow goes to the CLI, and the card follows what shows then.
    chat.asks.move(-1);
    expect(calls.at(-1)).toEqual({ op: "keys", args: ["up"] });
    show(make({ sel: 0 }));
    expect([kind, chat.asks.at, chat.asks.moved]).toEqual([kind, 0, true]);
    chat.asks.enter("");
    await settle();
    expect([kind, acts()]).toEqual([kind, [{ pick: 0 }]]);
  }
  const { chat, show, acts } = setup();
  show(kinds.approval());
  chat.asks.enter("");
  // Moved in the terminal: the mark follows, and the person here still chose nothing.
  show(kinds.approval({ sel: 1 }));
  expect(chat.asks.at).toBe(1);
  chat.asks.enter("");
  await settle();
  expect(acts()).toEqual([]);
  chat.asks.move(1);
  chat.asks.enter("");
  await settle();
  expect(acts()).toEqual([{ pick: 2 }]);
  // Another request starts over.
  show(kinds.approval({ id: "a2", detail: "rm -r build" }));
  chat.asks.enter("");
  await settle();
  expect(acts().length).toBe(1);
});

test("other rows of the same request, brought in by an arrow, keep that the person moved", () => {
  const { chat, calls, show } = setup();
  show(kinds.approval({ sel: 2, more: { above: 0, below: 1 } }));
  chat.asks.move(1);
  expect(calls).toEqual([{ op: "keys", args: ["down"] }]);
  show(kinds.approval({ id: "a1b", options: [{ label: "No", n: 3 }, { label: "Never", n: 4 }], sel: 1 }));
  expect([chat.asks.at, chat.asks.moved]).toEqual([1, true]);
  chat.asks.move(-1);
  chat.asks.step(-1);
  show(kinds.approval({ id: "a2", detail: "rm -r build" }));
  expect(chat.asks.moved).toBe(false);
});

test("a highlighted row out of the card's view is shown by Enter, not picked", async () => {
  const { chat, show, acts, sizes } = setup();
  show(ask({ options: Array.from({ length: 12 }, (_, i) => ({ label: "Option " + i })), sel: 0 }));
  sizes(Object.fromEntries(Array.from({ length: 12 }, (_, i) => [i, 38])));
  const seen = (y: number) => Object.assign(chat.asks.scroll, { offset: () => ({ x: 0, y }), viewport_size: () => ({ width: 1, height: 200 }), content_size: () => ({ width: 1, height: 482 }) });
  seen(200);
  chat.asks.enter("");
  await settle();
  expect([acts(), chat.asks.scroll.to]).toEqual([[], 1]);
  seen(0);
  // Bug: at another zoom rows out of view counted as shown: the list says its sizes in the script's own units.
  const p = chat.asks.shown();
  for (const at of [0.5, 1, 2]) {
    zoom.now = at;
    expect([0, 4, 7, 11].map((i) => chat.asks.inView(p, i))).toEqual([true, true, false, false]);
  }
  zoom.now = 1;
  chat.asks.enter("");
  await settle();
  expect(acts()).toEqual([{ pick: 0 }]);
});

const real = (over: any = {}) => {
  const rig = setup({ gated: true, ...over });
  // A press and a release of the mouse, each on what is drawn then.
  const down = () => rig.draw().find((n) => "on_mouse_down" in n.on)!.on.on_mouse_down({}, cx);
  const up = (id: string) => press(rig.draw(), id);
  return { ...rig, down, up, click: (id: string) => { down(); up(id); } };
};

// Bug: the second click of a double click approved the next command, unread.
test("a card takes input once it was up for half a second, and a click only when it began on it", async () => {
  for (const gap of [0, 60, 200, 350, 480]) {
    const { show, acts, click } = real();
    show(kinds.approval());
    click("yzc-opt-0");
    await pass(0);
    expect(acts()).toEqual([]);
    await pass(500);
    click("yzc-opt-0");
    await settle();
    expect(acts()).toEqual([{ pick: 0 }]);
    show(kinds.approval({ id: "a2", detail: "rm -r build" }));
    click("yzc-opt-0");
    await pass(gap);
    click("yzc-opt-0");
    await settle();
    expect([gap, acts().length]).toEqual([gap, 1]);
    await pass(600 - gap);
    click("yzc-opt-0");
    await settle();
    expect([gap, acts().length]).toEqual([gap, 2]);
  }
  // Pressed on one card, let go on the next.
  const { show, draw, acts, down, up } = real();
  show(kinds.approval());
  draw();
  await pass(500);
  down();
  show(kinds.approval({ id: "a2" }));
  draw();
  await pass(600);
  up("yzc-opt-0");
  await settle();
  expect(acts()).toEqual([]);
});

test("keys, pages and the field ask the same, Cancel doesn't", async () => {
  const { chat, show, draw, acts, click, type } = real();
  const page = (at: number) => ask({ id: "p" + at, options: [{ label: "A" }, OTHER], page: { at, total: 3, tabs: [{ label: "x" }, { label: "y" }, { label: "z" }] } });
  show(page(0));
  draw();
  const all = async () => {
    chat.asks.press(0);
    chat.asks.enter("");
    chat.asks.enter("typed");
    chat.asks.turn(1);
    for (const id of ["yzc-opt-0", "yzc-ask-right", "yzc-ask-tab-1"]) click(id);
    await settle();
  };
  await all();
  expect([acts(), chat.asks.busy]).toEqual([[], null]);
  chat.asks.cancel();
  await settle();
  expect(acts()).toEqual([{ cancel: true }]);
  show(page(1));
  draw();
  await pass(500);
  chat.asks.press(1);
  type("mine");
  // The field grew and moved the card: what is typed goes all the same, a click doesn't.
  chat.asks.sizes.set("card", 400);
  click("yzc-ask-tab-0");
  chat.asks.sendField();
  await settle();
  expect(acts()).toEqual([{ cancel: true }, { text: "mine" }]);
});

test("covered or moved, a card's half second starts over, and its keys are lighter while it is new", async () => {
  const { chat, show, draw, acts, click } = real({ picker: { open: false } });
  const light = () => by(draw(), "yzc-opt-0")!.props.opacity !== undefined;
  show(ask());
  expect(light()).toBe(true);
  await pass(500);
  expect(light()).toBe(false);
  for (const move of [() => { chat.boxHeight = 180; }, () => { chat.notice = "Something else"; }, () => { chat.asks.sizes.set("card", 300); }]) {
    move();
    click("yzc-opt-0");
    await pass(480);
    click("yzc-opt-0");
    await settle();
    expect([acts(), light()]).toEqual([[], false]);
    await pass(20);
  }
  chat.picker.open = true;
  draw();
  await pass(5000);
  click("yzc-opt-0");
  chat.picker.open = false;
  click("yzc-opt-0");
  await pass(499);
  click("yzc-opt-0");
  await settle();
  expect(acts()).toEqual([]);
  await pass(1);
  click("yzc-opt-0");
  await settle();
  expect(acts()).toEqual([{ pick: 0 }]);
});

// Bug: Enter right after Esc in the answer field did nothing, because the card had just moved.
test("keys need the card up for half a second, not still, and a refused press leaves no mark", async () => {
  const { chat, show, draw, acts, click, type } = real({ picker: { open: false } });
  const options = [{ label: "A" }, { label: "B" }, OTHER];
  const marks = () => draw().filter((n) => /^yzc-opt-/.test(n.props.id ?? "")).map((n) => [n.props.bg, n.props.border_color, n.props.opacity]);
  show(ask({ options }));
  const before = marks();
  await pass(499);
  chat.asks.move(1);
  chat.asks.press(1);
  click("yzc-opt-1");
  await settle();
  expect([marks(), chat.asks.at, chat.asks.moved, chat.asks.busy, chat.notice, acts()]).toEqual([before, 0, false, null, null, []]);
  await pass(1);
  // Written, given up with Esc, covered and uncovered: each moves the card, none starts a wait for the keys.
  chat.asks.press(2);
  type("mine");
  chat.asks.sizes.set("card", 400);
  draw();
  chat.asks.leave();
  chat.asks.sizes.set("card", 300);
  chat.picker.open = true;
  draw();
  chat.picker.open = false;
  draw();
  click("yzc-opt-0");
  await settle();
  expect([acts(), chat.asks.at]).toEqual([[], 2]);
  chat.asks.move(-1);
  chat.asks.enter("");
  await settle();
  expect(acts()).toEqual([{ pick: 1 }]);
  // The next card has its own half second.
  show(ask({ id: "q2", options }));
  draw();
  chat.asks.enter("");
  await settle();
  expect(acts().length).toBe(1);
});

test("a question that came under the open model list doesn't take the second of two Enters", async () => {
  const { chat, show, draw, acts } = real({ picker: { open: true } });
  show(ask());
  draw();
  await pass(5000);
  // The first Enter picks a model, which closes the list.
  chat.picker.open = false;
  chat.asks.enter("");
  draw();
  chat.asks.enter("");
  await pass(499);
  chat.asks.enter("");
  await settle();
  expect(acts()).toEqual([]);
  await pass(1);
  chat.asks.enter("");
  await settle();
  expect(acts()).toEqual([{ pick: 0 }]);
});

const several = (over = {}) => ({ id: "m1", kind: "question", via: "message", q: "All", options: [], questions: [
  { q: "Which sea?", header: "Sea", options: [{ label: "Baltic" }, { label: "North" }] },
  { q: "How deep?", header: "Depth", options: [{ label: "10 m" }, { label: "20 m" }] },
  { q: "When?", header: "Day", options: [{ label: "Now" }, { label: "Later" }] }], ...over });

// Bug: an approval in between threw away what was answered already.
test("the answers to a question of the conversation wait while something shows over it", async () => {
  for (const over of ["approval", "panel"]) {
    const { chat, back, show, type } = setup({ state: { agent: "codex", terminal: "t1" } });
    show(several());
    chat.asks.press(0);
    chat.asks.press(1);
    chat.asks.press(2);
    type("tomorrow, maybe");
    const cover = (on: boolean) => { chat.state.panel = on && over === "panel" ? { id: "p", lines: [] } : null; show(on && over === "approval" ? approve() : null); };
    cover(true);
    await pass(5000);
    cover(false);
    await pass(600);
    show(several());
    expect([over, chat.asks.shown().page.at, chat.asks.composed().open, chat.asks.field.value(), back]).toEqual([over, 2, [2], "tomorrow, maybe", []]);
    // Answered in the terminal meanwhile: what was written comes back, once.
    cover(true);
    cover(false);
    await pass(1000);
    await pass(5000);
    expect([over, back]).toEqual([over, [["tomorrow, maybe", "The question closed before you sent this."]]]);
  }
  const { chat, back, show, type } = setup({ state: { agent: "codex", terminal: "t1" } });
  show(several());
  chat.asks.press(2);
  type("Adriatic");
  show(several({ id: "m2" }));
  expect([back.map((b) => b[0]), chat.asks.composed().open]).toEqual([["Adriatic"], [0, 1, 2]]);
});

// Bugs: "Send answers" twice in a row went twice, and own words came back though they had gone.
test("a set of answers goes once, and its texts belong to the message from then on", async () => {
  const rig = () => {
    const s = setup({ state: { agent: "codex", terminal: "t1" } });
    s.show(several());
    s.chat.asks.press(2);
    s.type("Adriatic");
    s.chat.asks.sendField();
    s.chat.asks.press(0);
    s.chat.asks.press(1);
    return s;
  };
  const text = "Sea: Adriatic\nDepth: 10 m\nDay: Later";
  const { chat, calls, back, held, show, draw, acts } = rig();
  chat.asks.press(3);
  chat.asks.press(3);
  chat.asks.enter("more");
  await settle();
  expect(acts()).toEqual([{ text }]);
  show(null);
  await pass(2000);
  calls[0].resolve({ ok: true });
  await pass(9000);
  expect([back, held, chat.notice]).toEqual([[], [], null]);
  // Refused: all of it is there to be sent again. Not known yet: it isn't.
  const again = rig();
  again.chat.asks.press(3);
  await settle();
  again.calls[0].resolve({ error: "Close the panel first.", back: text });
  await settle();
  expect([again.chat.asks.composed().open, again.back]).toEqual([[], []]);
  let settled: any;
  again.chat.outcome = () => new Promise((r) => { settled = r; });
  again.chat.asks.press(3);
  await settle();
  again.calls[1].resolve({ unknown: 7 });
  await pass(9000);
  again.chat.asks.press(3);
  await settle();
  expect(again.acts().length).toBe(2);
  again.show(null);
  await pass(2000);
  settled({ sent: false, back: text });
  await settle();
  expect(again.back).toEqual([[text, "Your answer wasn't sent."]]);
});

test("an answer whose end isn't known keeps its card busy until it is", async () => {
  const { chat, calls, back, show, acts, type } = setup();
  let settled: any;
  chat.outcome = () => new Promise((r) => { settled = r; });
  show(ask({ options: [] }));
  type("mauve");
  chat.asks.sendField();
  await settle();
  calls[0].resolve({ unknown: 1 });
  await pass(9000);
  chat.asks.sendField();
  await settle();
  expect([chat.asks.busy, acts().length, back]).toEqual([{ text: "mauve" }, 1, []]);
  settled({ sent: false, back: "mauve" });
  await settle();
  expect([chat.asks.busy, chat.asks.error, chat.asks.field.value()]).toEqual([null, "Your answer wasn't sent.", "mauve"]);
  chat.asks.sendField();
  await settle();
  calls[1].resolve({ unknown: 2 });
  await settle();
  show(null);
  settled({ sent: true });
  await settle();
  expect([acts().length, back]).toEqual([2, []]);
});

const NONE = { label: "None of the above", role: "other" };

// Bug: only another dialog was read anew, so a note opened in the terminal never showed.
test("what is moved to or opened in the terminal shows on the card, unless the person was at it here", async () => {
  const { chat, show, acts, type } = setup({ state: { agent: "codex", terminal: "t1" } });
  const options = [{ label: "Local" }, { label: "Shared drive" }, NONE];
  show(ask({ options }));
  show(ask({ options, sel: 1, typing: { text: "" } }));
  show(ask({ options, sel: 1, typing: { text: "only for tests" } }));
  expect([chat.asks.at, chat.asks.write, chat.asks.under, chat.asks.field.value()]).toEqual([1, true, 1, "only for tests"]);
  // Enter takes the option with its note.
  chat.asks.enter("");
  await settle();
  expect(acts()).toEqual([{ text: "only for tests" }]);
  const mine = setup({ state: { agent: "codex", terminal: "t1" } });
  mine.show(ask({ options }));
  mine.chat.asks.press(2);
  mine.type("a bucket");
  mine.show(ask({ options, sel: 1, typing: { text: "x" } }));
  expect([mine.chat.asks.at, mine.chat.asks.field.value(), mine.chat.notice]).toEqual([2, "a bucket", "The terminal has text in this answer too. Sending yours replaces it."]);
  mine.chat.asks.sendField();
  await settle();
  expect(mine.acts()).toEqual([{ text: "a bucket", on: 2 }]);
});

test("a note stands under its own option, in the field too, and goes with it", async () => {
  const { chat, show, draw, acts } = setup({ state: { agent: "codex", terminal: "t1" } });
  show(ask({ options: [{ label: "Local" }, { label: "Shared drive", note: "only for tests" }, NONE], sel: 1 }));
  const ids = draw().map((n) => n.props.id).filter((id) => /^yzc-(opt-\d|ask-field)$/.test(id));
  expect([ids, chat.asks.field.value()]).toEqual([["yzc-opt-0", "yzc-opt-1", "yzc-ask-field", "yzc-opt-2"], "only for tests"]);
  chat.asks.leave();
  expect(words(draw())).toContain("Your note: only for tests");
  chat.asks.press(2);
  expect([chat.asks.under, chat.asks.field.value()]).toEqual([2, ""]);
  show(ask({ id: "q2", options: [{ label: "Local", note: "n" }, NONE] }));
  chat.asks.press(0);
  await settle();
  expect(acts()).toEqual([{ text: "n", on: 0 }]);
});

test("every icon the chat names has its file", () => {
  const dir = new URL("../defaults/mods/yuzora-chat/", import.meta.url).pathname;
  const js = [...new Bun.Glob("*.js").scanSync(dir)].map((f) => readFileSync(dir + f, "utf8")).join("\n");
  // Names compared with, ("dir", "skill"), are none.
  const names = new Set([...js.matchAll(/(?:icon|ICON|glyph)\(([^)]*")/g)].flatMap((m) => [...m[1].matchAll(/(=== )?"([a-z][\w-]*\w)"/g)].filter((x) => !x[1]).map((x) => x[2])));
  expect(names.size).toBeGreaterThan(15);
  expect([...names].filter((n) => !readdirSync(dir + "icons").includes(n + ".svg"))).toEqual([]);
});

test("in a low pane the field has its room first while it is written in, with its key and one line that asks", () => {
  const { chat, show, draw, sizes, type } = setup({ paneWidth: 479, paneHeight: 381, boxHeight: 118 }), grows: number[] = [];
  const q = Array.from({ length: 20 }, (_, i) => "Line " + i + ".").join("\n\n") + "\n\nWhich base should it be?";
  show(ask({ q, options: [{ label: "SQLite" }, { label: "Postgres" }, OTHER] }));
  sizes({ q: 900, ask: 30, 0: 38, 1: 38, 2: 38 });
  chat.asks.press(2);
  chat.asks.focused = true;
  chat.asks.field.set_auto_grow = (_min: number, max: number) => { grows.push(max); };
  for (const [lines, high] of [[1, 40], [3, 80], [10, 104]]) {
    type(Array(lines).fill("because").join("\n"));
    sizes({ field: high });
    const list = draw();
    expect([lines, by(list, "yzc-ask-field"), by(list, "yzc-ask-send"), by(list, "yzc-ask-body")].map((x) => Boolean(x))).toEqual([true, true, true, false]);
    expect(words(list).filter((w) => w.includes("Which base should it be?"))).toEqual(["Which base should it be?"]);
  }
  // Lower still: the title says the question, and the field keeps to the lines there are.
  for (const [paneHeight, lines, title] of [[291, 2, true], [231, 1, false]] as const) {
    chat.paneHeight = paneHeight;
    type("because\nof\nthat");
    sizes({ field: 20 + 20 * lines });
    const list = draw(), used = 20 + 20 * lines + (title ? 12 + 34 : 4);
    expect([grows.at(-1), used <= paneHeight - 33 - 118 - 28]).toEqual([lines, true]);
    expect(words(list).includes("Which base should it be?")).toBe(title);
    expect(by(list, "yzc-ask-send")).toBeDefined();
  }
  // Not written in: the options scroll under a title that asks.
  chat.paneHeight = 291;
  chat.asks.leave();
  expect(words(draw())).toContain("Which base should it be?");
});

test("a sentence that asks and has no room ends in an ellipsis", () => {
  const { show, draw, sizes } = setup({ paneWidth: 480, paneHeight: 480, boxHeight: 158 });
  const long = "Which of them should " + "it be when the tide is low and the wind is strong and ".repeat(9) + "nobody looks?";
  const cut = () => words(draw()).find((w) => w.startsWith("Which of them") && w.endsWith("…"));
  show(ask({ q: "Context.\n\n" + long }));
  sizes({ q: 900, 0: 58, 1: 38 });
  expect(cut()!.length).toBeLessThan(230);
  expect(clip("Which one?", 10)).toBe("Which one?");
  expect(clip("要採用哪一種做法", 9)).toBe("要採用…");
});

test("the same question read in another part takes field and text along, without a word", () => {
  const { chat, back, show, draw, type } = setup();
  const options = [{ label: "SQLite", n: 1 }, { label: "Type something.", role: "other", n: 2 }];
  const q = "There are three of them. The first is small. Which one?";
  show(ask({ q: q.slice(25), cut: { above: 14, below: 0 }, options }));
  chat.asks.press(1);
  type("MariaDB, because");
  show(ask({ id: "q1b", q, options }));
  expect([chat.asks.id, chat.asks.write, chat.asks.field.value(), back]).toEqual(["q1b", true, "MariaDB, because", []]);
  expect(by(draw(), "yzc-ask-field")).toBeDefined();
  // Another question, or a request, is never the same.
  show(ask({ id: "q2", q: "Which cache?", cut: true, options }));
  expect(back.map((b) => b[0])).toEqual(["MariaDB, because"]);
  const run = (over: any) => kinds.approval({ cut: true, ...over });
  expect([sameQuestion(run({}), run({ id: "a2" })), sameQuestion(ask(), ask())]).toEqual([false, false]);
});

test("an answer from the message box leaves what is half written in the field", async () => {
  const { chat, calls, back, show, type } = setup();
  const options = [{ label: "SQLite" }, OTHER];
  show(ask({ options }));
  chat.asks.press(1);
  type("MariaDB, because");
  chat.asks.enter("use what we have");
  await settle();
  calls[0].resolve({ ok: true });
  await settle();
  show(ask({ id: "q2", q: "Which cache?", options }));
  expect(back.map((b) => b[0])).toEqual(["MariaDB, because"]);
});

// Bug: agy's Enter in its own line submits; the Submit behind it found another dialog and said so.
test("agy: a Submit with own words is those words", async () => {
  const { chat, calls, show, acts, type } = setup({ state: { agent: "agy", terminal: "t1" } });
  show(ask({ multi: true, options: [{ label: "Lint" }, OTHER] }));
  chat.asks.press(1);
  type("smoke");
  chat.asks.press(2);
  await settle();
  calls[0].resolve({ ok: true });
  await settle();
  expect(acts()).toEqual([{ text: "smoke" }]);
});

test("a page with options has no open field until its own-answer row is chosen", async () => {
  const { chat, show, draw } = setup({ state: { agent: "codex", terminal: "t1" } });
  show(several({ typing: { text: "" } }));
  expect([chat.asks.write, by(draw(), "yzc-ask-field")]).toEqual([false, undefined]);
  chat.asks.press(1);
  expect([chat.asks.shown().page.at, by(draw(), "yzc-ask-field")]).toEqual([1, undefined]);
  chat.asks.press(2);
  expect(by(draw(), "yzc-ask-field")).toBeDefined();
});

test("a menu has the CLI's numbers, where it has any", () => {
  const { show, draw } = setup();
  show(kinds.menu());
  expect(words(draw())).toEqual(expect.arrayContaining(["1", "Dark", "2", "Light"]));
  show(kinds.menu({ id: "m2", options: [{ label: "Dark" }, { label: "Light" }] }));
  expect(words(draw())).not.toContain("1");
});

test("the card leaves the message box its place in any pane, also with a notice", () => {
  for (const paneHeight of [231, 291, 381, 480, 800]) for (const noticeHeight of [0, 46]) for (const p of [approve(), ask({ q: "Line.\n\n".repeat(30) + "Which?" }), kinds.menu()]) {
    const boxHeight = paneHeight < 460 ? 118 : 158;
    const { chat, show, draw, sizes } = setup({ paneWidth: 480, paneHeight, boxHeight, noticeHeight, notice: noticeHeight ? "Something" : null });
    show(p);
    sizes({ q: 700, detail: 300, ask: 30, 0: 38, 1: 58, 2: 38, foot: 22, notes: 0 });
    const free = paneHeight - 33 - boxHeight - 28 - (noticeHeight ? noticeHeight + 8 : 0);
    const list = draw(), areas = ["yzc-ask-body", "yzc-approval-body", "yzc-menu-list"].map((id) => roomOf(list, id)).filter((h) => h !== undefined);
    // A row at least; else never more than there is.
    for (const h of areas) expect([paneHeight, noticeHeight, p.kind, h <= Math.max(38, free)]).toEqual([paneHeight, noticeHeight, p.kind, true]);
    if (free < 110 && p.kind !== "menu") expect(areas.length).toBe(1);
  }
});
