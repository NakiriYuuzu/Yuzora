// The keys, the rows and the text field of a panel the agent opened (panel.js).
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { cx, load, pass, settle, tree, words, by } from "./yuzora-chat-fixture";

const { keysIn, windowOf, edits, enters, PanelField, panelCard } = load("./panel.js");
const { palette } = load("./ui.js");
const t = palette({ background: "#ffffff", selected: "#eeeeee" });

// Hints as the four CLIs draw them.
test("a hint's keys, in every way the agents write them", () => {
  const read = (hint: string) => { const { named, others } = keysIn(hint); return [[...named].join(" "), others.map((o: any) => o.key + "=" + o.label).join(", ")]; };
  expect(read("←/→ tabs · ↑/↓/j/k select · c copy all · u usage settings · esc close")).toEqual(["left right up down esc", "c=copy all, u=usage settings"]);
  expect(read("←→  ↑/↓/j/k  enter copy  c all  u usage  esc")).toEqual(["left right up down enter esc", "c=all, u=usage"]);
  expect(read("n · new   s · from settings   e · edit d · delete   esc · close")).toEqual(["esc", "n=new, s=from settings, e=edit, d=delete"]);
  expect(read("left/right group · / search · enter open · esc clear search/close")).toEqual(["left right enter esc", "/=search"]);
  expect(read("left/right group · enter edit shortcut · * custom · - unbound · esc close")).toEqual(["left right enter esc", "*=custom, -=unbound"]);
  expect(read("Keyboard: ↑/↓ Navigate  ←/→ Switch View  a Add rule  e Edit rule  d/⌫ Delete rule  esc Close")).toEqual(["up down left right esc", "a=Add rule, e=Edit rule, d=Delete rule"]);
  expect(read(" enter resume   ⌃a archive   esc exit   ⌃c exit   tab focus   ←/→ option ⌃o comfy   ⌃t preview")).toEqual(["enter esc tab left right", "ctrl+a=archive, ctrl+o=comfy, ctrl+t=preview"]);
  expect(read("space to preview · enter to resume · ctrl+a to show all projects · esc to close")).toEqual(["space enter esc", "ctrl+a=show all projects"]);
  expect(read("Press enter to confirm or esc to cancel")).toEqual(["enter esc", ""]);
  // An editor would take the terminal away from the chat.
  expect(read("p preview  ctrl+g open in editor  esc Dismiss")).toEqual(["esc", "p=preview"]);
  // Each of these gave a key the next one's name, or lost one.
  expect(read("s · from settings e · edit   d · delete esc · close")).toEqual(["esc", "s=from settings, e=edit, d=delete"]);
  expect(read("esc close · ↑/↓ read · f3 find · ⌃x [ select")).toEqual(["esc up down", "f3=find, ctrl+x [=select"]);
  expect(read("Keyboard: enter Select  f2 Rename  f4 Delete tab Switch Tab  esc Go back / Clear search")).toEqual(["enter tab esc", "f2=Rename, f4=Delete"]);
  expect(read("[/] Prev/Next Shelf esc Exit")).toEqual(["esc", "[=Prev Shelf, ]=Next Shelf"]);
  expect(read("Enter toggle · Ctrl+A all · Option+Up/Option+Down reorder · 3/7 enabled")).toEqual(["enter", "ctrl+a=all, alt+up=reorder, alt+down=reorder"]);
  expect(read("↑↓ select · Enter logs · R rerun · cycle ctrl+o/shift+ctrl+o")).toEqual(["up down enter", "R=rerun, ctrl+o=cycle"]);
  expect(read("Keyboard: ↑/↓ Navigate  enter View output  k")).toEqual(["up down enter", ""]);
  // Not a hint at all.
  for (const no of ["> /tmp/work", "I need one decision. ┏ Pick ━━┓", "⚠ 3 warnings", ""]) expect(read(no)).toEqual(["", ""]);
  expect(read("Type to search")).toEqual(["", ""]);
});

const chat = (over: any = {}) => {
  const sent: string[][] = [];
  const c: any = { paneWidth: 700, paneHeight: 600, boxHeight: 100, want: "A", state: {}, inputFocused: false, went: true,
    input: { focused: 0, value: () => "", focus() { this.focused++; } }, acx: { notify() {} }, canSend: () => true,
    plain: (id: string, text: string) => load("gpui-kit").div().id(id).child(text), alarms: {} as any,
    alarm(name: string, _at: number, f: any) { this.alarms[name] = f; },
    keys(keys: string[]) { sent.push(keys); return Promise.resolve(c.went); }, closePanel() {}, ...over };
  c.asks = { gate: { drawn() {}, down() {}, up: () => true, open: () => true, click: () => true } };
  c.field = new PanelField(c);
  return { c, sent };
};
const draw = (c: any, panel: any) => { c.state.panel = panel; return tree(panelCard(c, panel, t)); };
const press = (list: any[], id: string) => by(list, "yzc-pk-" + id)!.on.on_click({}, { notify() {} });

test("a panel draws a button for each key it names, and none for those that would close it", () => {
  const { c, sent } = chat();
  const presets = draw(c, { lines: ["No presets yet"], hint: "n · new   s · from settings   esc · close" });
  for (const no of ["up", "down", "enter", "left"]) expect(by(presets, "yzc-pk-" + no)).toBeUndefined();
  press(presets, "n");
  expect(sent).toEqual([["n"]]);
  const list = draw(c, { lines: ["❯ One", "  Two"], hint: "←/→ tabs · ctrl+a all · esc close" });
  for (const k of ["up", "down", "enter", "left", "right", "ctrl+a", "esc"]) expect(by(list, "yzc-pk-" + k)).toBeDefined();
  // A panel that says nothing of keys has the usual ones.
  expect(by(draw(c, { lines: ["x"], hint: "" }), "yzc-pk-down")).toBeDefined();
});

test("a key that is no letter goes as it is", () => {
  const { c, sent } = chat();
  press(draw(c, { lines: ["→ a"], hint: "* custom · - unbound" }), "*");
  press(draw(c, { lines: ["→ a"], hint: "* custom · - unbound" }), "-");
  expect(sent).toEqual([["*"], ["-"]]);
});

test("the selected row keeps the lines that belong to it, in the smallest pane too", () => {
  const lines = ["Settings", "", "  Theme", "    The colors", "", "❯ Editor mode", "    How the message box", "    takes keys", "", "  Verbose"];
  const { from, to } = windowOf(lines, 5, 4);
  expect(lines.slice(from, to).filter(Boolean)).toEqual(expect.arrayContaining(["❯ Editor mode", "    How the message box", "    takes keys"]));
  expect(windowOf(lines, 9, 4)).toMatchObject({ from: 6, to: 10 });
  const { c } = chat({ paneWidth: 300, paneHeight: 260 });
  const list = draw(c, { lines, hint: "↑/↓ move · esc close" });
  expect(list.filter((n) => n.props.h === 20).length).toBeGreaterThanOrEqual(4);
  expect(words(list)).toContain("▸ Editor mode");
});

test("text typed for a panel: what changes at its end", () => {
  expect(edits("", "ab")).toEqual({ back: 0, add: "ab" });
  expect(edits("abc", "abd")).toEqual({ back: 1, add: "d" });
  expect(edits("abc", "")).toEqual({ back: 3, add: "" });
  expect(edits("a🔎", "a中")).toEqual({ back: 1, add: "中" });
  const { field } = chat().c;
  expect(field.typing({ lines: ["Type to search"], hint: "" })).toEqual({ text: null });
  expect(field.typing({ lines: [], typing: { text: "x" } })).toEqual({ text: "x" });
  expect(field.typing({ lines: ["One"], hint: "esc close" })).toBeNull();
});

test("the panel's field types what is written there, in order, and only while the panel shows", async () => {
  const { c, sent } = chat({ inputFocused: true });
  const { field } = c.field;
  c.state.panel = { lines: ["❯ a"], typing: { text: "" } };
  c.field.sync();
  expect(field.focused).toBe(1);
  const write = (s: string) => { field.set_value(s); field.emit("change"); };
  write("R");
  write("Re");
  write("Rex");
  await settle();
  write("Re v");
  field.emit("submit");
  await settle();
  expect(sent).toEqual([["R"], ["e", "x"], ["backspace", " ", "v"], ["enter"]]);
  // All of it goes one way: what no keyboard has a key for too, or what follows would overtake it.
  sent.length = 0;
  write("Re v中?");
  await settle();
  write("Re v中?a");
  await c.field.press("down");
  await settle();
  write("Re v中?a\tb");
  await settle();
  expect(sent).toEqual([["中", "?"], ["a"], ["down"], [" ", "b"]]);
  sent.length = 0;
  c.field.focused = true;
  c.state.panel = null;
  c.field.sync();
  expect(c.input.focused).toBe(1);
  write("late");
  await settle();
  expect(sent).toEqual([]);
});

test("where / starts a search the field comes with it, and letters are keys before and after", async () => {
  const { c, sent } = chat();
  const panel = { lines: ["Skills", "❯ pdf"], hint: "t to sort · / to search · esc to close", typing: { text: "" } };
  const field = () => draw(c, panel).some((n) => n.tag === "Input");
  c.field.sync();
  expect(field()).toBe(false);
  press(draw(c, panel), "/");
  expect([field(), c.field.field.focused, sent]).toEqual([true, 1, [["/"]]]);
  c.field.field.set_value("pd");
  c.field.field.emit("change");
  c.field.field.emit("submit");
  await settle();
  expect([field(), sent.slice(1)]).toEqual([false, [["p", "d"], ["enter"]]]);
});

test("a key that didn't go leaves the field to say so again, and text typed in the terminal comes here", async () => {
  const { c, sent } = chat();
  const { field } = c.field;
  c.state.panel = { lines: [], typing: { text: "" } };
  c.field.sync();
  c.went = false;
  field.set_value("a");
  field.emit("change");
  await settle();
  c.went = true;
  field.set_value("ab");
  field.emit("change");
  await settle();
  expect(sent).toEqual([["a"], ["a", "b"]]);
  c.state.panel = { lines: [], typing: { text: "typed there" } };
  c.field.sync();
  c.alarms.field();
  expect(field.value()).toBe("typed there");
  await pass(0);
  expect(sent).toHaveLength(2);
});

test("no button's label holds another key's name, over every hint of the captures", () => {
  const all = JSON.parse(readFileSync(new URL("../crates/yuzora-chat/tests/screens/expected.json", import.meta.url), "utf8"));
  const hints = new Set<string>();
  const walk = (v: any) => {
    if (v && typeof v === "object") for (const [k, x] of Object.entries(v)) k === "hint" && typeof x === "string" ? hints.add(x) : walk(x);
  };
  walk(all);
  for (const hint of hints) for (const { label } of keysIn(hint).others) expect([hint, label]).toEqual([hint, expect.not.stringMatching(/(?:^|\s)(?:esc|enter|ctrl\+\w|[⌃↑↓←→]\S*)(?:\s|$)/)]);
});

test("the marked row is the reader's: none out of view, and never a mark that always shows", () => {
  const lines = ["Memory", "❯ Auto-memory on", "  Project", "❯ User"];
  const { c } = chat();
  const on = (p: any) => words(draw(c, p)).filter((w) => w.includes("▸"));
  expect(on({ lines, hint: "" })).toEqual(["▸ User"]);
  expect(on({ lines, hint: "", sel: 1 })).toEqual(["▸ Auto-memory on"]);
  const none = draw(c, { lines, hint: "enter to open", sel: null });
  expect(words(none).join()).toContain("The marked row is out of view. Make the pane taller.");
  expect([words(none).join().includes("▸"), by(none, "yzc-pk-enter")!.on.on_click, enters({ lines, sel: null }), enters({ lines, sel: 3 })]).toEqual([false, undefined, false, true]);
});

test("a screen nobody reads has all its keys, a field that types at Enter, and the way to the terminal", async () => {
  let went = 0;
  const { c, sent } = chat({ inputFocused: true, toTerminal() { went++; } });
  const panel = { id: "vim", raw: true, lines: ["~", '"keybindings.json" 12L'], hint: "" };
  c.state.panel = panel;
  c.field.sync();
  // Letters are commands there: the message box keeps the keyboard.
  expect(c.field.field.focused).toBe(0);
  const list = draw(c, panel);
  for (const k of ["up", "down", "left", "right", "enter", "escape", "esc", "terminal"]) expect(by(list, "yzc-pk-" + k)!.on.on_click).toBeFunction();
  c.field.field.set_value(":q!");
  c.field.field.emit("change");
  await settle();
  expect(sent).toEqual([]);
  c.field.field.emit("submit");
  await settle();
  expect([sent, c.field.field.value()]).toEqual([[[":", "q", "!"], ["enter"]], ""]);
  press(list, "terminal");
  expect([went, enters(panel)]).toEqual([1, false]);
});

test("a request that can't be read takes no Enter, no text and no other key that could grant it", () => {
  for (const raw of [true, false]) {
    const { c } = chat({ toTerminal() {} });
    const list = draw(c, { id: "gate", raw, asks: true, lines: ["Dangerous command", "→ Yes", "[1] Yes [2] No"], hint: "enter select · y yes" });
    expect([by(list, "yzc-pk-enter")!.on.on_click, by(list, "yzc-pk-enter")!.props.tooltip]).toEqual([undefined, "This may be a request. Read it and answer it in the terminal."]);
    expect(list.filter((n) => n.tag === "Input" || ["yzc-pk-y", "yzc-pk-1", "yzc-pk-space"].includes(n.props.id))).toEqual([]);
    for (const k of ["up", "escape", "esc", "terminal"]) expect(by(list, "yzc-pk-" + k)!.on.on_click).toBeFunction();
  }
});

test("after any key of the card but / letters are keys again", async () => {
  const { c } = chat();
  const panel = { lines: ["Skills", "❯ pdf"], hint: "t to sort · / to search · esc to close", typing: { text: "" } };
  press(draw(c, panel), "/");
  expect(draw(c, panel).some((n) => n.tag === "Input")).toBe(true);
  press(draw(c, panel), "down");
  await settle();
  expect(draw(c, panel).some((n) => n.tag === "Input")).toBe(false);
});

test("a pane with no hint has all the plain keys, also a narrow one", () => {
  const { c } = chat({ paneWidth: 380 });
  for (const k of ["left", "right", "tab", "space"]) expect(by(draw(c, { lines: ["Plugins  Installed"], hint: "" }), "yzc-pk-" + k)).toBeDefined();
});

test("a card just drawn takes no click, and its buttons move only when others stand there", () => {
  const { c, sent } = chat();
  const drawn: any[] = [];
  c.asks.gate = { drawn: (...a: any[]) => drawn.push(a), down() {}, click: () => false, up: () => false, open: () => false };
  const panel = { id: "p1", lines: ["❯ a", "  b"], hint: "enter open · esc close" };
  press(draw(c, panel), "enter");
  c.field.field.emit("submit");
  by(draw(c, panel), "yzc-panel-card")!.on["action:yzc_field_down"]({}, cx);
  draw(c, { ...panel, lines: ["❯ b"] });
  draw(c, { ...panel, hint: "d delete · esc close" });
  expect(sent).toEqual([]);
  expect([drawn[0][0], drawn[0][1] === drawn[2][1], drawn[2][1] === drawn[3][1]]).toEqual(["panel:p1", true, false]);
});

test("a long list keeps its whole heading, title and tabs, over the rows around the marked one", () => {
  const { c } = chat({ paneHeight: 420 });
  const items = Array.from({ length: 40 }, (_, i) => "  item " + i), at = 30;
  items[at] = "❯ item " + at;
  for (const [head, kept] of [[["Theme", "Choose the text style"], 2], [["Title", "Tabs one", "Tabs two"], 3], [["Title", "a", "b", "c", "d"], 3], [["Title"], 1]] as const) {
    const lines = [...head, "", ...items], shown = words(draw(c, { lines, hint: "", sel: head.length + 1 + at }));
    expect(shown.slice(0, kept)).toEqual(head.slice(0, kept));
    expect(shown).toContain("▸ item 30");
  }
  // A mark in the heading is the only one there.
  expect(words(draw(c, { lines: ["Title", "❯ Tab", "", ...items], hint: "", sel: 1 })).filter((w) => w.includes("▸"))).toEqual(["▸ Tab"]);
});

test("a panel whose line has no keyboard shows no field, whatever its rows say", () => {
  const { c } = chat(), lines = ["Skills", "❯ pdf", "type to search"];
  const fields = (p: any) => { c.state.panel = p; return draw(c, p).filter((n) => n.tag === "Input").length; };
  expect([fields({ lines, hint: "" }), fields({ lines, hint: "", typing: null }), fields({ lines, hint: "", typing: { text: "x" } })]).toEqual([1, 0, 1]);
});
