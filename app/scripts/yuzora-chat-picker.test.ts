// The model button and its list (ai-model-selector.js), drawn without GPUI (yuzora-chat-fixture.ts).
import { expect, test } from "bun:test";
import { all, by, cx, load, settle as tick, state, tree, words } from "./yuzora-chat-fixture";

const { palette } = load("./ui.js");
const { ModelPicker, modelButton, liveSelector } = load("./ai-model-selector.js");
const t = palette({ background: "#09090b" });

const models = [{ label: "Opus", desc: "Best", efforts: ["low", "medium", "high"] }, { label: "Haiku", efforts: ["low", "high"] }, { label: "Plain", efforts: [] }];
async function setup(list: any = { models, efforts: [], current: { model: "Opus", effort: "high" }, fresh: true }) {
  const calls: any[] = [];
  const chat: any = {
    want: "t1", state: { agent: "codex", model: "Opus", effort: "high", modelRev: 1, terminal: "t1" }, paneWidth: 680, paneHeight: 800, notice: null, acx: cx, input: state(),
    chatd: { call: (op: string, args: any) => new Promise((resolve) => calls.push({ op, args, resolve })) },
    canSend: () => true, waiting: () => false, agentName: () => "Codex", closeMenu() {}, redraw() {},
  };
  const k = chat.picker = new ModelPicker(chat, cx);
  k.toggle(true, cx);
  calls.shift().resolve(list);
  await tick();
  const button = () => tree(modelButton(chat, t, false, 600)), said = () => { k.open = false; const w = words(all(by(button(), "yzc-model")!)); k.open = true; return w; };
  const pick = async (label: string, reply: any) => {
    k.pick(models.findIndex((m) => m.label === label));
    await tick();
    calls.pop().resolve({ ok: true, model: label, ...reply });
    await tick();
  };
  return { chat, k, calls, button, said, pick };
}
// What stands over the panel's lower edge without the list, in pixels: where the rows are.
const under = (list: any[]) => { const at = by(list, "yzc-picker")!.kids.findIndex((n: any) => by(all(n), "yzc-picker-list")); return by(list, "yzc-picker")!.kids.slice(at + 1).map((n: any) => n.props.h); };

// Bug: going back to the value from before a switch looked like no change, and the button kept the switch's for 5 s.
test("the CLI's next word ends a switch's answer, also when it is the value from before", async () => {
  const { chat, said, pick } = await setup();
  await pick("Haiku", { effort: "high", efforts: ["low", "high"], rev: 2 });
  expect(said()).toEqual(["Haiku", "High"]);
  chat.state.modelRev = 2;
  expect(said()).toEqual(["Haiku", "High"]);
  chat.state.modelRev = 3;
  expect(said()).toEqual(["Opus", "High"]);
});

test("once the CLI has moved on to something it doesn't name, the button says only the agent", async () => {
  const { chat, said } = await setup();
  Object.assign(chat.state, { model: null, effort: null });
  expect(said()).toEqual(["Opus", "High"]);
  chat.state.modelRev = 2;
  expect(said()).toEqual(["Codex"]);
});

// Bug: a model without levels kept those of the one before, and one after it had no track.
test("a switch's answer brings the model's own levels, none included", async () => {
  const { k, said, button, pick } = await setup({ models: models.map(({ efforts, ...m }) => m), efforts: ["low", "medium", "high"], current: { model: "Opus", effort: "high" }, fresh: true });
  await pick("Plain", { effort: null, efforts: [], rev: 2 });
  expect([said(), k.levels(), by(button(), "yzc-effort-track")]).toEqual([["Plain"], [], undefined]);
  await pick("Haiku", { effort: "low", efforts: ["low", "high"], rev: 3 });
  expect([said(), k.levels()]).toEqual([["Haiku", "Low"], ["low", "high"]]);
  expect(by(button(), "yzc-effort-track")).toBeDefined();
});

test("a default the CLI saved is told in the panel and as the notice", async () => {
  const { chat, button, pick } = await setup();
  await pick("Haiku", { effort: "low", saved: true, rev: 2 });
  expect(words(button())).toContain("Codex saved this as your default model.");
  expect(chat.notice).toBe("Codex saved this as your default model.");
});

// Bug: the panel hangs from its lower edge, so an error line or a model without levels moved the rows under the pointer.
test("the rows stay where they are when an error comes or the levels go", async () => {
  const { k, button, pick } = await setup();
  const before = under(button());
  expect(before.every((h: any) => h > 0)).toBe(true);
  k.error = "The agent's list didn't answer. Check the terminal.";
  expect(words(button())).toContain(k.error);
  expect(under(button())).toEqual(before);
  k.error = null;
  await pick("Plain", { effort: null, efforts: [], rev: 2 });
  expect(words(button())).toContain("This model has no effort levels to choose from.");
  expect(under(button())).toEqual(before);
});

// Bug: a second click answered the list that came in the first one's place.
test("a row of the CLI's own list answers only when the gate takes the click on this list", () => {
  const answers: number[] = [];
  let takes: string | null = null;
  const gate = { drawn() {}, down() {}, click: (id: string) => id === takes };
  const chat: any = { paneWidth: 680, paneHeight: 800, state: { agent: "codex" }, asks: { gate, id: "x", sizes: new Map() }, answer: (i: number) => answers.push(i), keys() {}, moveModel() {} };
  for (const [p, row] of [
    [{ id: "m", kind: "model", selector: "model", q: "", options: [{ label: "A" }, { label: "B" }], sel: 0 }, "yzc-opt-1"],
    [{ id: "e", kind: "effort", selector: "effort", track: true, q: "", options: [{ label: "low" }, { label: "high" }], sel: 0 }, "yzc-level-1"],
  ] as [any, string][]) {
    const click = () => by(tree(liveSelector(chat, p, "Choose", t)), row)!.on.on_click({}, cx);
    takes = "the list before";
    click();
    expect(answers).toEqual([]);
    takes = p.id;
    click();
    expect(answers.splice(0)).toEqual([1]);
  }
});

// Bug: with the list open the button kept its width, and the send key was cut off.
test("the button takes no more than the keys beside it leave", async () => {
  const { chat, k } = await setup();
  k.open = false;
  expect(by(tree(modelButton(chat, t, false, 600, 140)), "yzc-model")!.props.max_w).toBe(140);
});
