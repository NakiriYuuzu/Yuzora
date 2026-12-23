// The chat's components, drawn without GPUI (yuzora-chat-fixture.ts).
import { expect, test } from "bun:test";
import { groupRows, segments } from "../defaults/mods/yuzora-chat/groups.js";
import { all, by, cx, element, type El, load, methods, openGate, pass, settle as tick, state, tree, words } from "./yuzora-chat-fixture";

const { palette } = load("./ui.js");
const { mix } = load("./scroll.js");
const { Asks, askActions, askKeys } = load("./ai-question.js");
const { ModelPicker } = load("./ai-model-selector.js");
const { composer } = load("./ai-composer.js");
const { chatRow, jumpPill, replyActions } = load("./ai-chat.js");
const themes = [palette({ background: "#ffffff" }), palette({ background: "#09090b" })];

function setup(over: any = {}) {
  const calls: any[] = [];
  const chat: any = {
    want: "t1", epoch: 1, state: { agent: "claude", model: "Opus", effort: "high", modelRev: 1, terminal: "t1" }, open: new Set(), first: 0, width: 600, paneWidth: 680, paneHeight: 800,
    inputFocused: true, notice: null, acx: cx, input: state(), stopped: 0, sent: 0, filesScroll: { scroll_to_item() {} },
    chatd: { call: (op: string, args: any) => new Promise((resolve) => calls.push({ op, args, resolve })) },
    canSend: () => true, waiting: () => false, stoppingNow: () => false, files: () => [], heldText: () => "", agentName: () => "Claude Code",
    redraw() {}, closeMenu() {}, hint: () => "", bringBack(text: string, why: string) { this.back = [text, why]; }, takeBack() { this.took = (this.took ?? 0) + 1; }, stop() { this.stopped++; }, sendTyped() { this.sent++; }, keys: (keys: string[]) => calls.push({ op: "keys", args: keys }),
    md: (id: string, text: string) => element("md", id).child(text), plain: (_id: string, text: string) => element("plain").child(text), ...over,
  };
  chat.asks = new Asks(chat);
  openGate(chat.asks);
  chat.picker = new ModelPicker(chat, cx);
  const show = (prompt: any) => { chat.state.prompt = prompt; chat.asks.sync(); };
  const draw = () => themes.map((t) => tree(composer(chat, t, true)))[0];
  return { chat, calls, show, draw };
}
const ask = (over = {}) => ({ id: "q1", kind: "question", q: "Which one?", options: [{ label: "Red", desc: "Warm" }, { label: "Blue" }], sel: 0, ...over });

test("the typings are read", () => expect(methods.size).toBeGreaterThan(500));

test("a long question stays a question: in full, above options that keep label and description apart", async () => {
  const { chat, calls, show, draw } = setup();
  const q = Array.from({ length: 60 }, (_, i) => (i + 1) + ". A line that looks like an option").join("\n");
  show(ask({ q, header: "Colour" }));
  const list = draw();
  expect(by(list, "yzc-prompt-q")!.props.max_h).toBeGreaterThan(80);
  expect(words(list)).toEqual(expect.arrayContaining([q, "Colour", "Red", "Warm", "Blue"]));
  expect(list.filter((n) => /^yzc-opt-/.test(n.props.id)).length).toBe(2);
  by(list, "yzc-opt-1")!.on.on_click({}, cx);
  by(list, "yzc-opt-0")!.on.on_click({}, cx);
  await tick();
  expect(calls.map((c) => [c.op, c.args])).toEqual([["answer", { terminal: "t1", prompt: { id: "q1" }, act: { pick: 1 } }]]);
  calls[0].resolve({ error: "The question changed." });
  await tick();
  expect(words(draw())).toContain("The question changed.");
  expect(chat.asks.busy).toBeNull();
});

test("the arrows move at once, Enter answers, and the highlight stays through a cursor move in the CLI", async () => {
  const { chat, calls, show } = setup();
  show(ask());
  chat.asks.move(1);
  chat.asks.move(1);
  show(ask({ sel: 0 }));
  expect(chat.asks.at).toBe(1);
  chat.asks.enter("");
  await tick();
  expect(calls[0].args.act).toEqual({ pick: 1 });
  show(ask({ id: "q2" }));
  expect([chat.asks.at, chat.asks.busy]).toEqual([0, null]);
});

test("a multi-select ticks at once, sends ticks in order and has its own Submit", async () => {
  const { chat, calls, show, draw } = setup();
  show(ask({ multi: true }));
  chat.asks.press(0);
  chat.asks.press(1);
  expect([chat.asks.checked(0), chat.asks.checked(1)]).toEqual([true, true]);
  await tick();
  expect(calls.length).toBe(1);
  calls[0].resolve({ ok: true });
  await tick();
  expect(calls[1].args.act).toEqual({ toggle: 1 });
  calls[1].resolve({ error: "Didn't go through." });
  await tick();
  expect(chat.asks.checked(0)).toBe(false);
  by(draw(), "yzc-ask-submit")!.on.on_click({}, cx);
  await tick();
  expect(calls[2].args.act).toEqual({ submit: true });
  // The CLI's own Submit is the one shown when it has one.
  show(ask({ id: "q3", multi: true, options: [{ label: "A" }, { label: "Submit answers", role: "submit" }] }));
  const list = draw();
  expect(by(list, "yzc-ask-submit")).toBeUndefined();
  expect(words(list)).toContain("Submit answers");
});

test("free text goes through its own field, or the message box when that has the keyboard", async () => {
  const { chat, calls, show, draw } = setup();
  show(ask({ options: [{ label: "Red" }, { label: "Type something.", role: "other" }] }));
  chat.asks.press(1);
  expect(chat.asks.field.focused).toBe(1);
  expect(by(draw(), "yzc-ask-field")).toBeDefined();
  chat.asks.field.set_value(" teal ");
  chat.asks.sendField();
  await tick();
  expect(calls[0].args.act).toEqual({ text: "teal" });
  show(ask({ id: "q2", options: [] }));
  expect(chat.asks.write).toBe(true);
  chat.asks.enter("mauve");
  await tick();
  expect(calls[1].args.act).toEqual({ text: "mauve" });
  show(ask({ id: "q3" }));
  chat.input.set_value("draft");
  chat.asks.enter("draft");
  expect(chat.notice).toContain("Choose an answer");
  expect(chat.input.value()).toBe("draft");
});

test("a message being written keeps the keyboard when a question comes", () => {
  const { chat, show } = setup();
  chat.input.set_value("half a sentence");
  show(ask({ options: [] }));
  expect(chat.asks.field.focused).toBe(0);
});

const own = (over = {}) => ask({ multi: true, options: [{ label: "Lint" }, { label: "Type something.", role: "other" }, { label: "Submit", role: "submit" }], ...over });
const acts = (calls: any[]) => calls.map((c) => c.args.act);
const write = (chat: any, text: string) => { chat.asks.press(1); chat.asks.field.set_value(text); chat.asks.field.emit("change"); };

// Bug: Submit, Next and a tab click dropped what was written in the question's own field.
test("what is written in the field goes ahead of Submit or another page, once", async () => {
  const { chat, calls, show } = setup();
  show(own());
  write(chat, "smoke test");
  chat.asks.press(2);
  await tick();
  expect(acts(calls)).toEqual([{ text: "smoke test" }]);
  calls[0].resolve({ ok: true });
  await tick();
  expect(acts(calls)[1]).toEqual({ submit: true });
  // The CLI has it already: Submit alone.
  show(own({ id: "q2", typing: { text: "had" } }));
  chat.asks.press(2);
  await tick();
  expect(acts(calls).slice(2)).toEqual([{ submit: true }]);
  // Another page: what is written stays with its own, and a page the answer turned by itself is one step.
  const page = (at: number) => own({ id: "p" + at, page: { at, total: 4 } });
  show(page(1));
  write(chat, "half");
  show(page(2));
  expect(chat.asks.field.value()).toBe("");
  show(page(1));
  expect([chat.asks.field.value(), chat.asks.write]).toEqual(["half", true]);
  chat.asks.turn(0);
  await tick();
  expect(acts(calls).slice(3)).toEqual([{ page: -1 }]);
});

// Bug: after a written answer Submit did nothing for up to 9 s, and Cancel waited as long.
test("a question that stays takes the next act right after a written answer, and Cancel ahead of it", async () => {
  const { chat, calls, show } = setup();
  show(own());
  chat.asks.send({ text: "one" });
  chat.asks.press(2);
  expect(calls.length).toBe(0);
  await tick();
  calls[0].resolve({ ok: true });
  await tick();
  expect(acts(calls)).toEqual([{ text: "one" }, { submit: true }]);
  // An act the CLI ignored can be tried again after a while.
  calls[1].resolve({ ok: true });
  await pass(3999);
  expect(chat.asks.busy).toEqual({ submit: true });
  await pass(1);
  expect(chat.asks.busy).toBeNull();
  chat.asks.send({ text: "two" });
  await tick();
  chat.asks.press(2);
  chat.asks.cancel();
  await tick();
  expect(acts(calls).slice(2)).toEqual([{ text: "two" }, { cancel: true }]);
  calls[2].resolve({ ok: true });
  await tick();
  expect(calls.length).toBe(4);
  // Bug: Claude Code puts the written answer in its input box then, which kept every message out.
  expect(chat.took).toBeUndefined();
  calls[3].resolve({ ok: true });
  await tick();
  expect(chat.took).toBe(1);
});

test("a written answer the CLI has taken isn't sent again by Enter in its field", async () => {
  const { chat, calls, show } = setup();
  show(own());
  write(chat, "smoke test");
  chat.asks.sendField();
  await tick();
  calls[0].resolve({ ok: true });
  await tick();
  chat.asks.sendField();
  await tick();
  expect(acts(calls)).toEqual([{ text: "smoke test" }]);
});

test("an error drops what waits behind it: no Submit of an incomplete answer", async () => {
  const { chat, calls, show } = setup();
  show(ask({ multi: true }));
  chat.asks.press(0);
  chat.asks.press(1);
  chat.asks.press(2);
  await tick();
  calls[0].resolve({ ok: true });
  await tick();
  calls[1].resolve({ error: "Didn't go through." });
  await pass(5000);
  expect(acts(calls)).toEqual([{ toggle: 0 }, { toggle: 1 }]);
  expect([chat.asks.error, chat.asks.busy, chat.asks.checked(1)]).toEqual(["Didn't go through.", null, false]);
});

test("a tick the CLI doesn't show goes back, and one ticked again meanwhile stays its own time", async () => {
  const { chat, calls, show } = setup();
  show(ask({ multi: true }));
  chat.asks.press(0);
  await tick();
  calls[0].resolve({ ok: true });
  await pass(1000);
  show(ask({ multi: true, options: [{ label: "Red", checked: false }, { label: "Blue", checked: false }] }));
  expect(chat.asks.checked(0)).toBe(true);
  await pass(200);
  expect(chat.asks.checked(0)).toBe(false);
});

test("an answer whose question is gone comes back with the reason", async () => {
  const { chat, calls, show } = setup();
  show(own());
  chat.asks.enter("a long considered answer");
  await tick();
  show(own({ id: "q2" }));
  calls[0].resolve({ error: "The choices have changed.", back: "a long considered answer" });
  await tick();
  expect(chat.back).toEqual(["a long considered answer", "The choices have changed."]);
  // Still waiting behind another when the question went.
  chat.asks.send({ text: "first" });
  chat.asks.send({ text: "second" });
  await tick();
  show(own({ id: "q3" }));
  calls[1].resolve({ ok: true });
  await tick();
  expect([calls.length, chat.back[0]]).toEqual([2, "second"]);
});

test("a message begun before the question isn't its answer at the first Enter", async () => {
  const { chat, calls, show, draw } = setup();
  chat.input.set_value("also rename the helper");
  show(own());
  chat.asks.enter("also rename the helper");
  expect(chat.notice).toContain("Press Enter again");
  await tick();
  expect([calls.length, chat.input.value()]).toEqual([0, "also rename the helper"]);
  chat.asks.enter("also rename the helper");
  await tick();
  expect(acts(calls)).toEqual([{ text: "also rename the helper" }]);
  // Written on since: still not its answer. The box was empty once: one.
  show(null);
  chat.input.set_value("dra");
  show(own({ id: "q2" }));
  chat.input.set_value("draft");
  chat.asks.enter("draft");
  await tick();
  expect(acts(calls).length).toBe(1);
  show(own({ id: "q3" }));
  chat.input.set_value("");
  draw();
  chat.input.set_value("lint too");
  chat.asks.enter("lint too");
  await tick();
  expect(acts(calls)[1]).toEqual({ text: "lint too" });
});

test("nor is it what is said to an approval or on the next page", async () => {
  const { chat, calls, show } = setup();
  const no = (id: string) => ({ id, kind: "approval", q: "Run ls?", detail: "ls", options: [{ label: "Yes" }, { label: "No", role: "other" }], sel: 0 });
  chat.input.set_value("Then update the chan");
  show(no("a1"));
  chat.asks.enter("Then update the changelog");
  show(own({ id: "p1", page: { at: 1, total: 3 } }));
  chat.asks.enter("Then update the changelog");
  await tick();
  expect([calls, chat.notice]).toEqual([[], "You wrote this before the question came. Press Enter again to answer with it."]);
});

test("a tab further on is reached page by page, and an error stops the way there", async () => {
  const { chat, calls, show, draw } = setup();
  const page = (at: number) => ask({ id: "p" + at, page: { at, total: 4, tabs: ["A", "B", "C", "Submit"].map((label) => ({ label, done: false })) } });
  show(page(0));
  by(draw(), "yzc-ask-tab-2")!.on.on_click({}, cx);
  await tick();
  expect(calls.map((c) => c.args.act)).toEqual([{ page: 1 }]);
  calls[0].resolve({ ok: true });
  await tick();
  show(page(1));
  await tick();
  expect(calls.length).toBe(2);
  calls[1].resolve({ ok: true });
  await tick();
  show(page(2));
  await tick();
  expect(calls.length).toBe(2);
});

test("a question the CLI holds but doesn't draw says so and takes no answer", async () => {
  const { chat, calls, show, draw } = setup();
  show(ask({ stuck: "Claude Code is in its transcript view." }));
  const list = draw();
  expect(words(list)).toEqual(expect.arrayContaining(["Which one?", "Claude Code is in its transcript view.", "Open the terminal"]));
  expect(by(list, "yzc-opt-0")!.on.on_click).toBeUndefined();
  chat.asks.press(0);
  await tick();
  expect(calls).toEqual([]);
  chat.asks.cancel();
  await tick();
  expect(acts(calls)).toEqual([{ cancel: true }]);
});

test("pages that can't be turned are only counted", async () => {
  const { chat, calls, show, draw } = setup();
  show(ask({ page: { at: 1, total: 3, fixed: true } }));
  const list = draw();
  expect(words(list)).toContain("2/3");
  expect(by(list, "yzc-ask-left")).toBeUndefined();
  chat.asks.turn(2);
  await tick();
  expect(calls).toEqual([]);
});

// Bug: the end of a long question and the last options were cut off under free space.
test("a card takes the pane's free height, and each part what the other leaves", () => {
  const { chat, show, draw } = setup({ boxHeight: 150, paneHeight: 764 });
  show(ask());
  const room = (id: string) => by(draw(), id)!.props.max_h;
  const [q, list] = [room("yzc-prompt-q"), room("yzc-ask-list")];
  expect(q + list).toBeGreaterThan(400);
  for (const [key, h] of [["q", 340], [0, 40], [1, 40]] as const) chat.asks.sizes.set(key, h);
  expect([room("yzc-prompt-q"), room("yzc-ask-list")]).toEqual([340, 84]);
  chat.asks.sizes.set("q", 2000);
  expect(room("yzc-ask-list")).toBe(84);
});

test("a menu follows the CLI's cursor, and a picker opened there keeps its own card", async () => {
  const { chat, calls, show, draw } = setup();
  const menu = (sel: number) => ({ id: "m", kind: "menu", q: "Settings", options: [{ label: "Theme", desc: "dark" }, { label: "More", role: "more" }], sel });
  show(menu(0));
  show(menu(1));
  expect(chat.asks.at).toBe(1);
  expect(by(draw(), "yzc-composer")!.props.key_context).toBe("YzcPanel");
  chat.asks.enter("");
  await tick();
  expect(calls[0].args.act).toEqual({ pick: 1 });
  show({ id: "s", kind: "model", selector: "model", q: "", options: [{ label: "Opus", desc: "Best" }, { label: "Sonnet" }], sel: 0 });
  expect(by(draw(), "yzc-model-list")).toBeDefined();
  show({ id: "e", kind: "effort", selector: "effort", track: true, q: "", options: [{ label: "low" }, { label: "high" }], sel: 0 });
  expect(by(draw(), "yzc-level-1")).toBeDefined();
  // Alone, in a pane too narrow for the scale: a step to either side.
  show({ id: "o", kind: "effort", selector: "effort", track: true, q: "", options: [{ label: "medium" }], sel: 0 });
  const one = draw();
  expect(by(one, "yzc-level-0")).toBeUndefined();
  for (const key of ["left", "right"]) by(one, "yzc-level-" + key)!.on.on_click({}, cx);
  expect(calls.slice(-2).map((c) => c.args)).toEqual([["left"], ["right"]]);
});

const choices = { models: [{ label: "Opus", desc: "Best", current: true, efforts: ["low", "medium", "high"] }, { label: "Haiku", efforts: ["low", "high"] }], efforts: [], current: { model: "Opus", effort: "high" }, fresh: true };

const known = { models: choices.models, efforts: [], current: choices.current, fresh: true };
async function picking(over: any = {}, list: any = known) {
  const rig = setup(over), k = rig.chat.picker;
  k.toggle(true, cx);
  rig.calls.shift().resolve(list);
  await tick();
  const sent = () => rig.calls.filter((c) => c.op === "switch");
  return { ...rig, k, sent, picked: () => [k.chosen().row?.label, k.chosen().effort] };
}
const loading = (list: El[]) => list.filter((n) => n.tag === "svg" && /loader/.test(n.args[0])).length;
const ticked = (list: El[], id: string) => all(by(list, id)).some((n) => n.tag === "svg" && /check\.svg/.test(n.args[0]) && n.props.text_color !== "#00000000");

test("the model list shows what it knows at once, and a choice as in progress until the CLI has it", async () => {
  const { chat, calls, draw } = setup();
  const k = chat.picker;
  k.toggle(true, cx);
  expect(words(draw())).toContain("Reading the models from Claude Code…");
  calls[0].resolve(choices);
  await tick();
  expect(words(draw())).toEqual(expect.arrayContaining(["Haiku", "Effort", "Thinks longer on hard problems. Slower, uses more tokens."]));
  expect([ticked(draw(), "yzc-model-0"), loading(all(by(draw(), "yzc-model")!))]).toEqual([true, 0]);
  k.pick(1);
  expect(k.shown()).toEqual({ model: "Opus", effort: "high" });
  expect(k.switch).toEqual({ model: "Haiku", effort: "high" });
  const list = draw();
  expect([ticked(list, "yzc-model-0"), loading(all(by(list, "yzc-model-1")!)), loading(all(by(list, "yzc-model")!))]).toEqual([true, 1, 1]);
  await tick();
  expect(calls[1]).toMatchObject({ op: "switch", args: { terminal: "t1", model: "Haiku", effort: "high" } });
  calls[1].resolve({ error: "The model list closed." });
  await tick();
  expect([k.shown(), k.switch]).toEqual([{ model: "Opus", effort: "high" }, null]);
  expect(words(draw())).toContain("The model list closed.");
  // Reopened: the last list is there while a new one is read, and an error says so beside it.
  k.close();
  k.toggle(true, cx);
  expect(words(draw())).toContain("Haiku");
  calls[2].resolve({ error: "The list didn't answer." });
  await tick();
  expect(words(draw())).toEqual(expect.arrayContaining(["Haiku", "The list didn't answer."]));
  // Another agent in the same terminal never sees it.
  chat.state = { agent: "codex", terminal: "t1", model: "gpt" };
  expect([k.models(), words(draw()).includes("Haiku")]).toEqual([[], false]);
});

test("a list another session showed is there at once, and this session's own is read behind it, once", async () => {
  const { chat, calls, draw } = setup();
  const k = chat.picker;
  k.toggle(true, cx);
  calls[0].resolve({ ...choices, fresh: false });
  await tick();
  expect([words(draw()).includes("Haiku"), k.loading, calls.map((c) => c.op)]).toEqual([true, true, ["choices", "choices"]]);
  calls[1].resolve({ ...choices, models: [...choices.models, { label: "Nova", efforts: [] }], fresh: false });
  await tick();
  expect([words(draw()).includes("Nova"), k.loading, calls.length]).toEqual([true, false, 2]);
});

// Bug: only the last of two changes was kept, so the first model stayed ticked and couldn't be picked again.
test("a model and then an effort in one go are both kept, and the first model can be picked again", async () => {
  const { chat, k, sent, picked } = await picking();
  k.pick(1);
  k.step(-1);
  await tick();
  expect(picked()).toEqual(["Haiku", "low"]);
  sent()[0].resolve({ ok: true, model: "haiku", effort: "high", rev: 2 });
  await pass(200);
  expect(k.shown()).toEqual({ model: "Haiku", effort: "high" });
  expect(picked()).toEqual(["Haiku", "low"]);
  sent()[1].resolve({ ok: true, model: "haiku", effort: "low", rev: 3 });
  await tick();
  expect(k.shown()).toEqual({ model: "Haiku", effort: "low" });
  Object.assign(chat.state, { model: "claude-haiku-4-5-20251001", effort: "low", modelRev: 4 });
  expect(k.shown()).toEqual({ model: "claude-haiku-4-5-20251001", effort: "low" });
  expect(k.levels()).toEqual(["low", "high"]);
  k.pick(0);
  await tick();
  expect(sent()[2].args).toMatchObject({ model: "Opus" });
});

// Bug: an error dropped everything chosen after the switch it was for.
test("a switch that fails takes only its own choice back: a newer one still goes, and says nothing of the old", async () => {
  const { k, sent, picked } = await picking({}, { ...known, models: [...known.models, { label: "Sonnet", efforts: ["low", "medium", "high"] }] });
  k.pick(1);
  for (const i of [2, 1, 2]) k.pick(i);
  await tick();
  sent()[0].resolve({ error: "The agent's list didn't answer." });
  await tick();
  expect(sent()[1].args).toMatchObject({ model: "Sonnet" });
  expect([k.error, picked()[0], k.busy]).toEqual([null, "Sonnet", true]);
  sent()[1].resolve({ ok: true, model: "Sonnet", effort: "high", rev: 2 });
  await tick();
  expect([k.shown().model, k.busy, k.error]).toEqual(["Sonnet", false, null]);
  // A level chosen for the model that was refused, and that the one it stays on hasn't got, goes with it.
  k.pick(1);
  k.setLevel(0);
  await tick();
  k.lists.get(k.key).models[2].efforts = ["medium", "high"];
  sent()[2].resolve({ error: "No." });
  await pass(300);
  expect([sent().length, k.error, k.busy, k.switch]).toEqual([3, "No.", false, null]);
});

// Bugs: a model picked in the CLI's own list wasn't shown for 5 s; and back on the first model the
// list still ticked the second, where a click did nothing.
test("what the CLI names wins over the switch before it, and a click is measured against it", async () => {
  const { chat, k, sent } = await picking();
  k.pick(1);
  await tick();
  sent()[0].resolve({ ok: true, model: "Haiku", effort: "high", rev: 2 });
  await tick();
  // Still the reading before it here: the answer stands meanwhile.
  expect(k.shown().model).toBe("Haiku");
  Object.assign(chat.state, { screen: { model: "Haiku", effort: "high" }, modelRev: 2 });
  expect(k.shown().model).toBe("Haiku");
  Object.assign(chat.state, { screen: { model: "Opus", effort: "medium" }, modelRev: 3 });
  expect([k.shown(), k.confirmed().row.label]).toEqual([{ model: "Opus", effort: "medium" }, "Opus"]);
  k.pick(1);
  await tick();
  expect(sent()[1].args).toMatchObject({ model: "Haiku" });
  k.reset();
  k.pick(0);
  await tick();
  expect(sent().length).toBe(2);
});

test("the row of the model the agent names: by its version, and of two for one model the chosen one", async () => {
  const models = [{ label: "Default (recommended)", desc: "Opus 5.6 · For complex work" }, { label: "Opus", desc: "Opus 5.6 · For complex work" }, { label: "Opus 5" }, { label: "gpt-6 [openai]" }, { label: "gpt-6 [mock]" }];
  const { chat, k } = await picking({}, { models, efforts: [], current: {} });
  const row = (model: any) => { chat.state.model = model; return k.confirmed().row?.label; };
  expect(["claude-opus-5-6", "Opus 5", "gpt-6", "o9", null].map(row)).toEqual(["Opus", "Opus 5", "gpt-6 [mock]", undefined, undefined]);
  k.lists.get(k.key).current = { model: "Default (recommended)" };
  expect(row("Opus 5.6 (1M context)")).toBe("Default (recommended)");
  // Two models of one name are told apart by their provider, under the name.
  expect(words(all(by(tree(composer(chat, themes[0], true)), "yzc-model-3")!))).toEqual(["gpt-6", "openai"]);
});

test("the model button takes what the list knows where the status line is silent, and no level for a model without", async () => {
  const { chat, k } = await picking({}, { ...known, models: [...known.models, { label: "Orchestrator", efforts: [] }] });
  chat.state.effort = chat.state.model = null;
  expect(k.shown()).toEqual({ model: "Opus", effort: "high" });
  chat.state = { ...chat.state, model: "Orchestrator", effort: "xhigh" };
  expect([k.shown(), k.levels()]).toEqual([{ model: "Orchestrator", effort: "" }, []]);
});

// Bug: the highlight was an index, so a list read anew put it on another model.
test("the highlight stays on its model when the list changes, and follows the current one until it is moved", async () => {
  const { chat, calls, k, sent } = await picking();
  const again = async (models: any[]) => {
    k.close();
    k.toggle(true, cx);
    const move = calls.at(-1);
    return async () => { move.resolve({ ...known, models }); await tick(); };
  };
  const [opus, haiku] = known.models, nova = { label: "Nova" };
  await (await again([nova, opus, haiku]))();
  expect(k.at).toBe(1);
  const read = await again([haiku, nova, opus]);
  k.follow(k.at + 1);
  expect(k.models()[k.at].label).toBe("Haiku");
  await read();
  expect(k.models()[k.at].label).toBe("Haiku");
  k.pick(k.at);
  await tick();
  expect(sent()[0].args).toMatchObject({ model: "Haiku" });
  expect(chat.notice).toBeNull();
});

test("quick steps along the track become one switch, and one in flight takes only the newest", async () => {
  const { calls, k, picked } = await picking();
  k.step(-1);
  k.step(-1);
  expect([picked()[1], k.shown().effort]).toEqual(["low", "high"]);
  await pass(179);
  expect(calls.length).toBe(0);
  await pass(1);
  expect(calls.map((c) => c.args)).toEqual([{ terminal: "t1", effort: "low" }]);
  k.setLevel(1);
  k.setLevel(2);
  await tick();
  expect(calls.length).toBe(1);
  calls[0].resolve({ ok: true, model: "Opus", effort: "low" });
  await pass(180);
  expect(calls[1].args).toEqual({ terminal: "t1", effort: "high" });
  // Another terminal meanwhile: nothing of this shows there.
  k.reset();
  calls[1].resolve({ ok: true, effort: "high" });
  await tick();
  expect([k.busy, k.switch, k.told]).toEqual([false, null, null]);
});

test("a message can wait for the last choice: it goes at once, and a refusal is told", async () => {
  const { k, sent } = await picking();
  expect(await k.settled()).toBeUndefined();
  k.step(-1);
  let done: any = "waiting";
  k.settled().then((r: any) => { done = r; });
  await tick();
  expect([sent().length, done]).toEqual([1, "waiting"]);
  sent()[0].resolve({ ok: true, effort: "medium" });
  await tick();
  expect(done).toBeUndefined();
  k.step(-1);
  k.settled().then((r: any) => { done = r; });
  await tick();
  sent()[1].resolve({ error: "Something is typed in the terminal." });
  await tick();
  expect(done).toEqual({ error: "Something is typed in the terminal." });
});

test("a question of the CLI's own ends a switch, and says what wasn't sent", async () => {
  const { chat, k, sent } = await picking();
  k.pick(1);
  await tick();
  k.setLevel(0);
  sent()[0].resolve({ confirm: ask() });
  await tick();
  expect([k.open, k.busy, k.switch, sent().length]).toEqual([false, false, null, 1]);
  expect(chat.notice).toBe("Answer this first, then choose Low again.");
});

test("the picker stays shut while the agent works or asks, and says so only that long", async () => {
  const { chat, calls, show, draw } = setup({ waiting: () => true });
  chat.picker.toggle(true, cx);
  expect([chat.picker.open, calls.length]).toEqual([false, 0]);
  draw();
  expect(chat.notice).toContain("Wait for the current turn");
  chat.waiting = () => false;
  draw();
  expect(chat.notice).toBeNull();
  show(ask());
  chat.picker.toggle(true, cx);
  expect(chat.picker.open).toBe(false);
  show(null);
  chat.notice = "Another matter";
  draw();
  expect(chat.notice).toBe("Another matter");
  // The same in the open list.
  chat.picker.toggle(true, cx);
  calls[0].resolve(known);
  await tick();
  chat.waiting = () => true;
  chat.picker.pick(1);
  expect(words(draw())).toContain("Wait for the current turn to finish before changing models.");
  chat.waiting = () => false;
  expect(words(draw())).not.toContain("Wait for the current turn to finish before changing models.");
});

test("the CLI's own list ticks the model it has, not the row the cursor is on, and shows the effort a click takes along", () => {
  const { show, draw } = setup();
  show({ id: "m", kind: "model", selector: "model", q: "", options: [{ label: "Helium", checked: true }, { label: "Neon" }], sel: 1, effort: "medium", efforts: ["low", "medium", "high"] });
  const list = draw();
  expect([ticked(list, "yzc-opt-0"), ticked(list, "yzc-opt-1")]).toEqual([true, false]);
  expect([words(all(by(list, "yzc-opt-0")!)), words(all(by(list, "yzc-opt-1")!))]).toEqual([["Helium"], ["Neon", "Medium"]]);
});

// Bugs: both panels ran over the pane beside a narrow one, and the name went before the effort.
test("in a narrow pane the panels stay inside it, and the button keeps the name longest", async () => {
  const { chat, k, draw } = await picking();
  const button = (paneWidth: number) => { chat.paneWidth = paneWidth; return words(all(by(draw(), "yzc-model")!)); };
  expect([680, 480, 330, 240].map(button)).toEqual([["O", "Opus", "High"], ["O", "Opus"], ["O", "Opus"], ["O"]].map((w) => w.filter((x) => x !== "O")));
  chat.paneWidth = 329;
  // Inset 9, the box's 5, its padding 4, two keys of 28.
  expect(by(draw(), "yzc-picker")!.props.w).toBeLessThanOrEqual(329 - 9 - 9 - 56 - 9);
  k.close();
  chat.meterOpen = true;
  expect(by(draw(), "yzc-context-panel")!.props.w).toBeLessThanOrEqual(329 - 18 - 34 - 9);
  chat.paneWidth = 170;
  expect(by(draw(), "yzc-context")).toBeUndefined();
});

test("one key sends, stops or breaks the line", () => {
  const { chat, draw } = setup();
  const face = () => { const n = by(draw(), "yzc-send-1")!; return [words(all(n)).join(" "), Boolean(n.on.on_click)]; };
  expect(face()).toEqual(["Send ↵", false]);
  chat.input.set_value("hi");
  expect(face()).toEqual(["Send ↵", true]);
  chat.shiftHeld = true;
  expect(face()).toEqual(["New line ⇧↵", true]);
  // Bug: it sent the message.
  const typed: string[] = [], { sendTyped } = chat;
  Object.assign(chat.input, { replace: (s: string) => typed.push(s) });
  chat.sendTyped = () => typed.push("sent");
  by(draw(), "yzc-send-1")!.on.on_click({}, cx);
  chat.sendTyped = sendTyped;
  expect(typed).toEqual(["\n"]);
  chat.shiftHeld = false;
  chat.input.set_value("");
  chat.state.working = true;
  expect(face()).toEqual(["Stop esc", true]);
  by(draw(), "yzc-send-1")!.on.on_click({}, cx);
  expect(chat.stopped).toBe(1);
  chat.state.prompt = ask();
  chat.asks.sync();
  chat.input.set_value("an answer it can't take");
  expect(face()[1]).toBe(false);
});

test("the message box says which keys it takes, and nothing while the picker has them", () => {
  const { chat, show, draw } = setup();
  const context = () => by(draw(), "yzc-composer")!.props.key_context;
  expect(context()).toBe("YzcHist");
  show(ask({ multi: true, page: { at: 0, total: 2 } }));
  expect(context()).toBe("YzcPrompt YzcMulti YzcPaged Yzc1 Yzc2");
  // Nothing to choose: a digit is text.
  show(ask({ id: "n", q: "How many retries?", options: [] }));
  expect(context()).toBe("YzcPrompt");
  chat.input.set_value("x");
  expect(context()).toBe("YzcComposer");
  chat.picker.open = true;
  expect(context()).toBe("YzcPicking");
  // On the view's root (main.js), which the message box and the card are both in.
  const handled = new Set(Object.keys(tree(askActions(element("v"), chat))[0].on));
  for (const k of askKeys) expect(handled).toContain("action:" + k.action);
});

test("every kind of row draws in both passes, without a handler, at the same size", () => {
  const { chat } = setup();
  chat.errorCard = () => element("div");
  chat.waiting = () => true;
  const entries = [
    { i: 0, k: "user", t: "go" }, { i: 1, k: "thinking", t: "hm", t0: 1, t1: 4000 }, { i: 2, k: "tools", tools: [{ name: "Read", kind: "read", run: "Reading", done: "Read", detail: "a.rs", s: "ok" }] },
    { i: 3, k: "thinking", t: "so" }, { i: 4, k: "assistant", t: "ok" }, { i: 5, k: "checkpoint", t: "sum" }, { i: 6, k: "error", t: "no" },
    { i: 7, k: "tools", tools: [{ name: "Bash", kind: "run", run: "Running", done: "Ran", detail: "ls", s: "err" }, { name: "Edit", kind: "edit", run: "Editing", done: "Edited", detail: "b.rs", s: "run", t0: 1 }] },
  ];
  const { rows } = groupRows(segments(entries), { open: new Set(["e1", "e2-tool-0", "e7-tool-0"]), seen: new Map(), working: true, now: 9000, width: 600,
    entry: (e: any) => ({ key: "e" + e.i, kind: e.k, e }), body: (key: string) => key === "e7-tool-0" ? { d: "ls", o: "gone" } : undefined });
  rows.push({ key: "foot", kind: "foot" }, { key: "hello", kind: "hello" }, { key: "earlier", kind: "earlier" }, { key: "p1", kind: "pending", p: { text: "next" } });
  for (const t of themes) for (const r of rows) {
    const [drawn, measured] = ["", "m"].map((tag) => tree(chatRow(chat, r, t, tag)));
    for (const n of drawn) expect(Object.keys(n.on)).toEqual([]);
    const size = (list: El[]) => list.map((n) => [n.tag, n.props.h, n.props.w, n.props.pt, n.props.pb, n.props.size, n.props.gap]);
    expect(size(measured)).toEqual(size(drawn));
    const ids = new Set(drawn.map((n) => n.props.id).filter(Boolean));
    for (const n of measured) if (n.props.id) expect(ids.has(n.props.id)).toBe(false);
  }
  const text = (key: string) => words(tree(chatRow(chat, rows.find((r: any) => r.key === key), themes[0], "")));
  expect(text("e1")).toEqual(["Thought", "· 1 lookup"]);
  expect(text("e7")).toEqual(["Working"]);
  expect(text("e7-tool-0")).toEqual(["Ran", "ls", "Failed", "ls", "gone"]);
  expect(text("e2-tool-0")).toEqual(["Read", "a.rs", "Loading…"]);
});

test("the copy key says Copied, and the jump pill only names a new reply", () => {
  expect(words(tree(replyActions(themes[0], null, () => {}, true)))).toEqual(["Copied"]);
  expect(words(tree(replyActions(themes[1], "up", () => {})))).toEqual([]);
  expect(words(tree(jumpPill(themes[0], true, () => {})))).toEqual(["New reply"]);
  expect(words(tree(jumpPill(themes[0], false, () => {})))).toEqual([]);
  // A moving dot has the window drawn all the time: only while a reply is written.
  expect([false, true].map((live) => tree(jumpPill(themes[0], true, () => {}, live)).some((n) => n.tag === "Pulse"))).toEqual([false, true]);
});

// Bug: a Popover that was mounted while closed had each step of a spinner build the whole chat again.
test("only an open panel is a Popover", () => {
  const { chat, draw } = setup();
  const popovers = () => draw().filter((n: any) => n.tag === "Popover").length;
  expect(popovers()).toBe(0);
  chat.meterOpen = true;
  expect(popovers()).toBe(1);
});

test("the context panel shows only what the harness said", () => {
  const { chat, draw } = setup();
  chat.meterOpen = true;
  expect(words(draw()).join("|")).toContain("hasn't said how much is left");
  chat.state.usage = { ctx: 50000, limit: 200000 };
  const list = words(draw());
  expect(list).toEqual(expect.arrayContaining(["75% left", "50k of 200k", "Used", "50k", "25%", "150k", "75%", "Compact now"]));
  // A dialog covers the footer the share comes from.
  chat.state.session = "s";
  draw();
  delete chat.state.usage;
  chat.state.blocked = true;
  expect(words(draw())).toContain("75% left");
  // Nothing covers it and no share is named, as right after a compaction: the old one is over.
  Object.assign(chat.state, { blocked: false, screen: { win: 100000 } });
  expect(words(draw())).toEqual(expect.arrayContaining(["Context", "100k window"]));
  chat.state.blocked = true;
  expect(words(draw())).not.toContain("75% left");
  chat.state.screen = null;
  // No guess at the share of a window nobody named.
  Object.assign(chat.state, { blocked: false, usage: { ctx: 83600, win: 200000 } });
  expect(words(draw())).toContain("84k");
  chat.state.agent = "agy";
  expect(words(draw())).not.toContain("Compact now");
});

test("an open @ list draws the rows around the selected one", () => {
  const { chat, draw } = setup();
  chat.menu = { kind: "at", sel: 9, items: Array.from({ length: 20 }, (_, i) => ({ label: "file" + i })) };
  const list = draw();
  expect(list.filter((n) => /^yzc-menu-\d/.test(n.props.id)).map((n) => n.props.id)).toEqual([6, 7, 8, 9, 10, 11, 12].map((i) => "yzc-menu-" + i));
  expect(words(list)).toEqual(expect.arrayContaining(["Add context", "10/20"]));
  // Over the thread, not in the layout; and no Popover, which would take the keyboard.
  const pop = by(all(list.find((n) => n.tag === "Popup")!), "yzc-context-menu");
  expect(pop).toBeDefined();
  expect(list.filter((n) => n.props.id === "yzc-context-menu").length).toBe(1);
  expect(list.some((n) => n.tag === "Popover")).toBe(false);
  chat.paneHeight = 330;
  expect(draw().filter((n) => /^yzc-menu-\d/.test(n.props.id)).length).toBe(2);
});

test("a menu's row tells a folder from a file and shows what was typed of its name", () => {
  const { chat, draw } = setup();
  chat.input.set_value("see @src");
  chat.menu = { kind: "at", start: 4, end: 8, sel: 0, items: [{ label: "app/src/", kind: "dir" }, { label: "app/src/main.rs", kind: "file" }] };
  const list = draw(), icons = (id: string) => all(by(list, id)!).filter((n) => n.tag === "svg").map((n) => n.args[0].split("/").pop());
  expect([icons("yzc-menu-0"), icons("yzc-menu-1")]).toEqual([["folder.svg"], ["file.svg"]]);
  const row = all(by(list, "yzc-menu-1")!);
  expect(words(row).slice(0, 3)).toEqual(["app/", "src", "/main.rs"]);
  expect(row.filter((n) => n.kids[0] === "src" && n.props.text_color === themes[0].strong).length).toBe(1);
});

test("files are one row, whatever their number, and a copy's note moves nothing", () => {
  const { chat, draw } = setup({ files: () => Array.from({ length: 6 }, (_, i) => ({ name: i + ".png", path: "/x/" + i + ".png" })) });
  chat.toast = { text: "Copied to the clipboard" };
  const list = draw(), row = by(list, "yzc-files")!;
  expect([row.kids.length, "overflow_x_scroll" in row.props, "flex_wrap" in row.props]).toEqual([6, true, false]);
  expect(list.find((n) => n.tag === "ChatImage")!.args[1]).toMatchObject({ fit: "cover", aspect: 1 });
  const note = list.find((n) => "bottom_full" in n.props)!;
  expect([words(all(note)), "absolute" in note.props]).toEqual([["Copied to the clipboard"], true]);
});

test("a turn's time shows only when it is known", () => {
  const { chat, draw } = setup();
  expect(words(draw()).join("|")).not.toMatch(/Working|Done in/);
  chat.turn = { from: 1000, to: 1400 };
  expect(words(draw()).join("|")).not.toMatch(/Done in/);
  chat.turn = { from: 1000, to: 13000 };
  expect(words(draw())).toContain("Done in 12s");
});

// Numbers, hints and descriptions are read, not looked at.
test("what is read stands out from what is under it, in both themes and on the app's own page", () => {
  const light = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
    .reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
  const contrast = (a: string, b: string) => { const [x, y] = [light(a), light(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
  for (const t of [...themes, palette({ background: "#17191d" })]) {
    for (const under of [t.surface, mix(t.background, t.shell)]) for (const name of ["dim", "muted", "danger", "warning", "emerald", "near", "full"]) {
      expect([name, under, contrast(t[name], under) > 4.4]).toEqual([name, under, true]);
    }
    if (t.dark) expect(contrast(t.surface, t.background)).toBeGreaterThan(1.08);
  }
  expect([themes[1].surface, themes[1].raised]).toEqual(["#18181b", "#27272a"]);
});
