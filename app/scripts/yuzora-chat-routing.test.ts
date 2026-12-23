// Drive the shipped Chat methods with a delayed transport. Each view gets its own
// input and connection as it does in herdr-shell, without starting an agent.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import * as controls from "../defaults/mods/yuzora-chat/controls.js";
import * as groups from "../defaults/mods/yuzora-chat/groups.js";
import * as mermaid from "../defaults/mods/yuzora-chat/mermaid.js";
import * as reveal from "../defaults/mods/yuzora-chat/reveal.js";
import * as thread from "../defaults/mods/yuzora-chat/thread.js";
import { cx as clocked, load, openGate, pass, methods, rowsOf, tree, words } from "./yuzora-chat-fixture";
const { addFiles } = controls;

const source = readFileSync(new URL("../defaults/mods/yuzora-chat/main.js", import.meta.url), "utf8")
  .replace(/^import .*;$/gm, "").replace("export default class", "class");
const noop = () => {};
const cx = { new: noop, notify: noop, bind_keys: noop, spawn: noop, focus_handle: () => ({ focus: noop }), timer: { after: noop } };
const settle = async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); };
const snapshot = (terminal: string) => ({ terminal, agent: "codex", entries: [], session: terminal + "-1" });
const anything: any = new Proxy({}, { get: () => () => anything });
const setup = (pane?: string, immediate = false) => {
  let text = "";
  let cursor = 0, end = 0;
  const input = { on: noop, set_auto_grow: noop, focus: noop,
    set_selected_range: (r: { start: number; end?: number }) => { cursor = r.start; end = r.end ?? cursor; },
    selected_range: () => ({ start: cursor, end }),
    replace: (s: string) => { text = text.slice(0, cursor) + s + text.slice(end); cursor = end = cursor + s.length; },
    value: () => text, set_value: (s: string) => { text = s; cursor = end = s.length; } };
  const calls: any[] = [];
  const panes = ["A", "B"].map((t) => ({ terminal: t, pane: "p" + t, tab: "one", program: { key: "codex" }, focused: t === "A" }));
  const props = pane ? { pane: "p" + pane, terminal: pane, chatPane: true } : {};
  const faces = new Set(["A", "B"]);
  const stubs = {
    ...controls, ...groups, ...thread, ...mermaid, ...reveal, ...load("./ai-question.js"), ...load("./ai-model-selector.js"), ...load("./panel.js"), ...load("./ai-composer.js"), ...load("./ai-chat.js"), ...load("gpui-kit"), ...load("gpui-base"), ...load("./scroll.js"), ...load("./ui.js"), ICON: String, settings: () => ({}), hash: String,
    View: class {}, Chatd: class {}, TextareaState: { new: () => input }, VirtualListScrollHandle: { new: noop },
    panes: () => panes, focused: () => panes.find((p) => p.focused), props: () => props,
    shared: () => "A", chattable: () => true, chatFaces: () => [...faces], chatShown: () => true,
    setChatFace: (t: string, show: boolean) => show ? faces.add(t) : faces.delete(t),
    sleep: (owner: any, ms: number) => immediate ? Promise.resolve() : load("./chatd.js").sleep(owner, ms), run: (name: string, args: any) => calls.push([name, args]),
    checking: () => false, theme: () => ({}),
    v_virtual_list: () => anything,
    readDraft: async () => ({ text: calls.length > 1 ? "[Image #1] describe" : "[Image #1]" }),
    attachments: () => 1,
  };
  const Chat = new Function(...Object.keys(stubs), source + "\nreturn Chat;")(...Object.values(stubs));
  const c = new Chat();
  c.init(props, cx);
  openGate(c.asks);
  c.conn = "ready";
  c.chatd.alive = true;
  const requests: any[] = [];
  c.chatd.call = (op: string, args: any) => new Promise((resolve) => requests.push({ op, args, resolve }));
  const bind = async (t: string) => {
    c.swap(t);
    const done = c.sync(cx);
    const watch = requests.shift();
    expect(watch.op).toBe("watch");
    watch.resolve({ state: snapshot(t) });
    await Promise.resolve();
    const commands = requests.shift();
    expect(commands.op).toBe("commands");
    return { commands, done };
  };
  return { c, input, requests, calls, panes, bind, faces };
};

test("the shipped layout delegates each terminal's own frame to Chat", () => {
  const root = JSON.parse(readFileSync(new URL("../defaults/layouts/yuzora-chat.json", import.meta.url), "utf8"));
  const nodes = (n: any): any[] => [n, ...(n.children ?? []).flatMap(nodes)];
  const blocks = nodes(root);
  expect(blocks.some((n) => n.id === "view" || n.id === "chat")).toBe(false);
  const main = blocks.find((n) => n.id === "main");
  expect(main.content.tab).toBe("active");
  expect(main.content.pane.header.content).toEqual({ mod: "yuzora-chat", props: { chatPane: true } });
});

test("Codex $ lists skills, follows typing and inserts only the mention at the UTF-16 cursor", async () => {
  const { c, input, bind, requests, calls } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [{ name: "status", kind: "command" }] });
  await b.done;
  input.set_value("請用 🔎 $");
  c.updateMenu();
  expect(requests[0]?.op).toBe("skills");
  input.set_value("請用 🔎 $rev 再繼續");
  input.set_selected_range({ start: "請用 🔎 $rev".length });
  c.updateMenu();
  expect(requests).toHaveLength(1);
  requests.shift().resolve({ items: [
    { name: "imagegen" }, { name: "pi-review" }, { name: "review" }, { name: "pr", desc: "Review PR" },
  ] });
  await Promise.resolve();
  expect(c.menu.items.map((i: any) => i.label)).toEqual(["$review", "$pi-review", "$pr"]);
  c.menuMove(1);
  c.pick(c.menu.items[c.menu.sel]);
  expect(input.value()).toBe("請用 🔎 $pi-review 再繼續");
  expect(input.selected_range().start).toBe("請用 🔎 $pi-review ".length);
  expect(c.menu).toBeNull();
  expect(calls).toHaveLength(0);
  expect(requests).toHaveLength(0);
  input.set_value("/");
  c.updateMenu();
  expect(c.menu.items.map((i: any) => i.label)).toEqual(["/status"]);
});

test("the Codex skill picker rejects stale panes, shell syntax and non-Codex harnesses", async () => {
  const { c, input, bind, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  for (const text of ["x$abc", "$5", "$(", "$" + "{HOME}", "\\$abc"]) {
    input.set_value(text);
    c.updateMenu();
    expect(c.menu).toBeNull();
  }
  c.state.agent = "claude";
  input.set_value("$");
  c.updateMenu();
  expect(requests).toHaveLength(0);
  c.state.agent = "codex";
  c.updateMenu();
  const old = requests.shift();
  c.swap("B");
  old.resolve({ items: [{ name: "a-only" }] });
  await Promise.resolve();
  expect(c.menu).toBeNull();
});

test("wheel gestures follow the live model cursor across pages without selecting a model", async () => {
  const { c, bind, input, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  input.set_value("a draft");
  const page = (offset: number) => ({ id: "m" + offset, kind: "model", selector: "model", q: "Select Model and Effort", sel: 2, below: true,
    options: [1, 2, 3].map((i) => "Model " + (i + offset)) });
  const show = (prompt: any) => c.onEvent({ ev: "live", prompt });
  const wheel = (y: number, mouse = false) => c.modelWheel(c.state.prompt, { delta: { y }, delta_lines: mouse ? { y } : undefined });
  show(page(0));
  wheel(-18);
  wheel(10);
  wheel(0);
  expect(requests).toHaveLength(0);
  wheel(-18);
  wheel(-18);
  wheel(-1, true);
  wheel(-1, true);
  expect(show(page(0))).toBe(false);
  expect(requests).toHaveLength(1);
  const first = requests.shift();
  expect(first.op).toBe("navigate");
  expect(first.args).toEqual({ terminal: "A", prompt: page(0), step: 1 });
  first.resolve({ ok: true });
  await Promise.resolve();
  show(page(1));
  expect(requests.shift().args).toEqual({ terminal: "A", prompt: page(1), step: 1 });
  show({ ...page(2), below: false });
  wheel(-1, true);
  expect(requests).toHaveLength(0);
  wheel(1, true);
  expect(requests.shift().args.step).toBe(-1);
  wheel(1, true);
  show({ id: "a", kind: "approval", q: "Allow?", options: [{ label: "Yes" }, { label: "No" }], sel: 1 });
  wheel(1, true);
  expect(requests).toHaveLength(0);
  expect(input.value()).toBe("a draft");
});

test("the highlight in the CLI's model list moves at once, waits for its cursor, and goes back when that didn't follow", async () => {
  const { c, bind, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const p = { id: "m", kind: "model", selector: "model", q: "Model", sel: 0, options: Array.from({ length: 30 }, (_, i) => "Model " + i) };
  const show = (sel: number) => c.onEvent({ ev: "live", prompt: { ...p, sel } });
  show(0);
  c.moveModel(c.state.prompt, 10);
  c.moveModel(c.state.prompt, 1);
  expect(c.state.prompt.sel).toBe(11);
  expect(requests.map((r) => r.args.step)).toEqual([8]);
  expect(requests[0].args.prompt.sel).toBe(0);
  // Half way there: neither a step back on show nor another batch of keys.
  show(3);
  expect([c.state.prompt.sel, requests.length]).toEqual([11, 1]);
  show(8);
  expect([c.state.prompt.sel, requests.length]).toEqual([11, 2]);
  expect(requests[1].args).toMatchObject({ step: 3, prompt: { sel: 8 } });
  // It stopped short of there.
  show(9);
  expect(c.state.prompt.sel).toBe(11);
  requests[1].resolve({ stale: true });
  await settle();
  expect(c.state.prompt.sel).toBe(9);
  // A choice shows at once too, and rolls back with a notice.
  c.answer(4, c.state.prompt);
  expect(c.state.prompt.sel).toBe(4);
  requests[2].resolve({ error: "The list changed." });
  await settle();
  expect([c.state.prompt.sel, c.notice]).toEqual([9, "The list changed."]);
});

test("limits, scope, stale menus and pane changes keep navigation separate from confirmation", async () => {
  const { c, bind, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const p = { id: "s1", kind: "model", q: "Scope: all | scoped", selector: "model", scope: true, sel: 0, options: ["A", "B"], position: 52, total: 53 };
  const show = (prompt: any) => { c.onEvent({ ev: "live", prompt }); return c.state.prompt; };
  const first = show(p);
  c.moveModel(first, 7);
  expect(requests.shift().args.step).toBe(1);
  const end = show({ ...p, position: 53, sel: 1 });
  c.moveModel(end, 1);
  c.moveModel(first, -1);
  expect(requests).toHaveLength(0);
  c.moveModel(end, "scope");
  expect(requests.shift().args.step).toBe("scope");
  const next = show({ ...p, id: "s2", options: ["A", "C"], position: 1, total: 2 });
  c.moveModel(next, -1);
  c.answer(1, next);
  expect(requests.shift()).toMatchObject({ op: "answer", args: { terminal: "A", prompt: { id: "s2" }, act: { pick: 1 } } });
  c.swap("B");
  c.moveModel(next, 1);
  expect(requests).toHaveLength(0);
});

test("a group opens on a click only, a call on its own body, and the person's choice stays", async () => {
  const { c, bind, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const call = (name: string, s = "ok") => ({ name, kind: "run", run: "Running", done: "Ran", detail: name + ".txt", s });
  const send = (entries: any[], more = {}) => c.onEvent({ ev: "entries", entries, total: 9, working: true, ...more });
  const rows = () => rowsOf(c.rows({}));
  const shape = () => rows().map((r: any) => r.key + (r.expanded ? "+" : ""));
  const click = (key: string) => c.clickRow(key, cx, rows().find((r: any) => r.key === key));
  send([{ i: 0, k: "user", t: "go" }, { i: 1, k: "tools", tools: [call("a"), call("b", "run")] }]);
  expect(shape()).toEqual(["e0", "e1"]);
  expect(c.groupLive).toBe(true);
  click("e1");
  expect(shape()).toEqual(["e0", "e1+", "e1-tool-0", "e1-tool-1"]);

  click("e1-tool-1");
  expect(requests[0]).toMatchObject({ op: "tool", args: { terminal: "A", i: 1, n: 1 } });
  expect(rows()[3].body).toBeUndefined();
  requests.shift().resolve({ d: "ls", o: "one" });
  await settle();
  expect(rows()[3].body).toMatchObject({ d: "ls", o: "one" });
  // It ended: what it gave is read again, and the first part stays until then.
  send([{ i: 1, k: "tools", tools: [call("a"), call("b")] }]);
  expect(rows()[3].body.o).toBe("one");
  requests.shift().resolve({ d: "ls", o: "one\ntwo" });
  await settle();
  expect(rows()[3].body.o).toBe("one\ntwo");

  const copied: string[] = [];
  const clipboard = { write_to_clipboard: (t: string) => copied.push(t) };
  c.copyRow("e1-tool-1", clipboard);
  c.copyRow("e1", clipboard);
  send([{ i: 1, k: "tools", tools: [call("a"), call("b", "off")] }]);
  rows();
  c.copyRow("e1", clipboard);
  send([{ i: 1, k: "tools", tools: [call("a"), call("b")] }]);
  expect(copied).toEqual(["Ran b.txt\nls\none\ntwo", "Ran a.txt\n\nRan b.txt", "Ran a.txt\n\nRun b.txt"]);

  click("e1");
  send([{ i: 2, k: "tools", tools: [call("c", "run")] }]);
  expect(shape()).toEqual(["e0", "e1", "e2"]);
  click("e1");
  send([{ i: 3, k: "assistant", t: "Done." }], { working: false });
  c.seen.clear();
  c.list.reset(c.entries, c.first, c.seen);
  expect(shape()).toEqual(["e0", "e1+", "e1-tool-0", "e1-tool-1+", "e2", "e3"]);
});

// scripts/yuzora-render-effects.ts can't see this one: thread.js calls entryRow() for the Chat in the frame.
test("a reply with a diagram asks for it once and notifies nothing while it is drawn", async () => {
  const { c, bind, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  let notified = 0;
  c.acx = c.threadCx = { ...cx, notify: () => notified++ };
  c.onEvent({ ev: "entries", total: 1, entries: [{ i: 0, k: "assistant", t: "Look:\n\n```mermaid\ngraph TD\n```" }] });
  const sig = () => rowsOf(c.rows({}))[0].sig;
  const before = sig();
  expect([sig(), notified, requests.map((r) => r.op)]).toEqual([before, 0, ["mermaid"]]);
  requests[0].resolve({ file: "x", w: 3, h: 2 });
  await settle();
  expect(notified).toBe(1);
  expect(sig()).not.toBe(before);
});

test("an event draws only what it changed", async () => {
  const { c, bind } = setup("A");
  const drawn: string[] = [];
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  c.acx = { ...cx, notify: () => drawn.push("chat") };
  c.threadCx = { ...cx, notify: () => drawn.push("thread") };
  const draw = () => { c.rows({}); c.follow = false; c.looked = c.threadLook(); drawn.length = 0; };
  const arrive = (m: any) => { draw(); c.arrived(m); return drawn.join(); };
  c.arrived({ ev: "entries", total: 2, entries: [{ i: 0, k: "user", t: "go" }, { i: 1, k: "assistant", t: "ok" }], working: false, blocked: false, model: "m", screen: { ctxPct: 1 } });
  const live = { ev: "live", prompt: null, panel: null, screen: { ctxPct: 1 }, working: false, blocked: false };
  expect(arrive(live)).toBe("");
  expect(arrive({ ...live, screen: { ctxPct: 2 } })).toBe("chat");
  expect(arrive({ ...live, screen: { ctxPct: 2 } })).toBe("");
  expect(arrive({ ev: "entries", total: 3, entries: [{ i: 2, k: "assistant", t: "more" }], working: false, model: "m", screen: { ctxPct: 2 } })).toBe("thread");
  expect(arrive({ ev: "state", working: true, blocked: false })).toBe("chat,thread");
  expect(arrive({ ev: "state", working: true, blocked: false })).toBe("");
});

test("a finished group folds after its delay, and a time on show is drawn again only when it reads differently", async () => {
  const { c, bind } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const now = Date.now;
  let clock = 1_000_000;
  Date.now = () => clock;
  try {
    const timers: { at: number; f: () => void }[] = [];
    let threads = 0;
    c.acx = { ...cx, timer: { after: (ms: number, f: () => void) => timers.push({ at: clock + ms, f }) } };
    c.threadCx = { ...cx, notify: () => threads++ };
    c.shown = true;
    const run = (until: number) => {
      for (;;) {
        timers.sort((a, b) => a.at - b.at);
        if (!timers.length || timers[0].at > until) break;
        const next = timers.shift()!;
        clock = next.at;
        next.f();
      }
      clock = until;
    };
    const chain = { i: 1, k: "thinking", t: "hm", t0: clock };
    c.arrived({ ev: "entries", total: 2, entries: [{ i: 0, k: "user", t: "go" }, chain], working: true });
    threads = 0;
    run(clock + 5000);
    expect(threads).toBe(5);
    c.arrived({ ev: "entries", total: 3, entries: [{ ...chain, t1: clock }, { i: 2, k: "assistant", t: "ok" }], working: false });
    const open = () => rowsOf(c.rows({})).map((r: any) => r.key);
    expect(open()).toEqual(["e0", "e1", "e1-thought", "e2"]);
    threads = 0;
    run(clock + 899);
    expect([threads, open().length]).toEqual([0, 4]);
    run(clock + 1);
    expect([threads, open().length]).toEqual([1, 3]);
    run(clock + 60000);
    expect([threads, timers.length]).toEqual([1, 0]);
  } finally { Date.now = now; }
});

test("no event moves a question's highlight or loses the keyboard's answer", async () => {
  const { c, bind, input, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const ask = (over = {}) => ({ id: "q1", kind: "question", q: "Which?", options: [{ label: "Red" }, { label: "Blue" }], sel: 0, ...over });
  c.onEvent({ ev: "live", prompt: ask() });
  c.asks.move(1);
  c.onEvent({ ev: "live", prompt: ask({ sel: 1 }) });
  // "/" is part of an answer now, not a menu.
  input.set_value("/");
  c.updateMenu();
  expect(c.menu).toBeNull();
  input.set_value("");
  c.submit(cx);
  await settle();
  expect(requests.map((r) => [r.op, r.args])).toEqual([["answer", { terminal: "A", prompt: { id: "q1" }, act: { pick: 1 } }]]);
  requests.shift().resolve({ error: "It changed." });
  await settle();
  c.escape();
  await settle();
  expect(requests.shift().args.act).toEqual({ cancel: true });
  // An answer the CLI didn't take comes back.
  c.onEvent({ ev: "live", prompt: ask({ id: "q3", options: [{ label: "Red" }, { label: "Other", role: "other" }] }) });
  input.set_value("teal");
  c.submit(cx);
  expect(input.value()).toBe("");
  await settle();
  expect(requests[0].args.act).toEqual({ text: "teal" });
  requests.shift().resolve({ error: "It didn't go through.", back: "teal" });
  await settle();
  expect(input.value()).toBe("teal");
  // One asked in the conversation takes any message, and the agent goes on meanwhile.
  c.onEvent({ ev: "live", prompt: ask({ id: "q4", via: "message" }), working: true });
  expect(c.waiting()).toBe(true);
  c.sendTyped();
  await settle();
  expect(requests.shift().args).toMatchObject({ prompt: { id: "q4" }, act: { text: "teal" } });
  expect(input.value()).toBe("");
  // With something written, Esc still cancels the question, and the text stays.
  requests.length = 0;
  c.onEvent({ ev: "live", prompt: ask({ id: "q2" }), working: true });
  c.inputFocused = true;
  input.set_value("half");
  c.escape();
  await settle();
  expect(requests.map((r) => [r.args.prompt?.id, r.args.act])).toEqual([["q2", { cancel: true }]]);
  expect(input.value()).toBe("half");
});

const ready = async (pane = "A") => {
  const s = setup(pane), b = await s.bind(pane);
  b.commands.resolve({ items: [] });
  await b.done;
  s.c.acx = { ...clocked, spawn: (f: any) => { f(clocked); } };
  return s;
};
const ask = (over = {}) => ({ id: "q1", kind: "question", q: "Which?", options: [{ label: "Red" }, { label: "Other", role: "other" }], sel: 0, ...over });

// Bug: the text was gone, with no error and no notice.
test("an answer typed here comes back when the question changed or closed on its way", async () => {
  for (const next of [ask({ id: "q2" }), null]) {
    const { c, input, requests } = await ready();
    c.onEvent({ ev: "live", prompt: ask() });
    input.set_value("a long considered answer");
    c.submit(cx);
    await settle();
    expect(input.value()).toBe("");
    c.onEvent({ ev: "live", prompt: next });
    requests.shift().resolve({ error: "The choices have changed.", back: "a long considered answer" });
    await settle();
    expect([input.value(), c.notice]).toEqual(["a long considered answer", "The choices have changed."]);
  }
});

// Bug: pi's screen shows no question for 15 to 39 ms between two; the card went and ticks were lost.
test("a question stays up through the moment without one, and goes when the agent goes on or the time is up", async () => {
  const { c, requests } = await ready();
  c.onEvent({ ev: "live", prompt: ask({ multi: true }), blocked: true });
  c.asks.press(0);
  c.onEvent({ ev: "live", prompt: null, blocked: true });
  expect(c.state.prompt?.id).toBe("q1");
  await settle();
  expect(requests.shift().args.act).toEqual({ toggle: 0 });
  c.onEvent({ ev: "live", prompt: ask({ id: "q2" }), blocked: true });
  await pass(1000);
  expect(c.state.prompt?.id).toBe("q2");
  c.onEvent({ ev: "live", prompt: null, blocked: false, working: true });
  expect(c.state.prompt).toBeNull();
  c.onEvent({ ev: "live", prompt: ask({ id: "q3" }), blocked: true });
  c.onEvent({ ev: "live", prompt: null, blocked: true });
  await pass(500);
  expect([c.state.prompt, c.asks.id]).toEqual([null, null]);
});

test("Enter runs a whole command, or one the list doesn't have, and completes only the start of one", async () => {
  const { c, input, requests } = await ready();
  c.cmds = [{ name: "plugin" }, { name: "teamwork", desc: "Work with agents" }, { name: "reload-skills" }, { name: "review", desc: "" }];
  const enter = (text: string, move = 0) => {
    input.set_value(text);
    c.updateMenu();
    if (move) c.menuMove(move);
    c.submit(cx);
    const sent = requests.splice(0).filter((r) => r.op === "send").map((r) => r.args.text);
    return [sent, input.value()];
  };
  expect(enter("/plugin")).toEqual([["/plugin"], ""]);
  expect(enter("/agents")).toEqual([["/agents"], ""]);
  expect(enter("/skills")).toEqual([["/skills"], ""]);
  expect(enter("/plu")).toEqual([[], "/plugin "]);
  expect(enter("/re", 1)).toEqual([[], "/review "]);
  expect(enter("/")).toEqual([[], "/plugin "]);
});

test("a command that opened and wrote nothing says where its answer is", async () => {
  const { c, input, requests } = await ready();
  const run = async (after: () => void) => {
    c.notice = null;
    input.set_value("/mcp list");
    c.sendTyped();
    requests.splice(0).find((r) => r.op === "send").resolve({ ok: true });
    after();
    await pass(3000);
    requests.length = 0;
    return c.notice;
  };
  expect(await run(noop)).toBe("/mcp ran in Agent. What it printed is in the terminal.");
  expect(await run(() => { c.onEvent({ ev: "live", panel: { lines: ["x"] } }); })).toBeNull();
  c.onEvent({ ev: "live", panel: null });
  expect(await run(() => { c.onEvent({ ev: "entries", total: 1, entries: [{ i: 0, k: "note", t: "ok" }] }); })).toBeNull();
});

test("a sign-in that can be left has a Close and takes Esc, and no other key", async () => {
  const { c, requests } = await ready();
  const drawn = () => words(tree(c.panelCard(c.state.panel, load("./ui.js").palette({ background: "#ffffff" }))));
  c.onEvent({ ev: "live", panel: { auth: true } });
  c.escape();
  expect([requests.length, drawn().includes("Close")]).toEqual([0, false]);
  c.onEvent({ ev: "live", panel: { auth: true, closes: true } });
  c.keys(["enter"]);
  c.escape();
  expect(requests.map((r) => r.args.keys)).toEqual([["esc"]]);
  expect(drawn()).toEqual(expect.arrayContaining(["Terminal", "Close"]));
});

// Bug: with the cursor in the middle of a long list the keys, Close too, were cut off.
test("a tall panel's rows leave room for its keys, around the selected one", async () => {
  const { c } = await ready();
  const t = load("./ui.js").palette({ background: "#ffffff" });
  const lines = Array.from({ length: 60 }, (_, i) => (i === 40 ? "→ " : "  ") + "Row " + i);
  for (const [height, width] of [[764, 960], [500, 320], [330, 238]]) {
    Object.assign(c, { paneHeight: height, paneWidth: width, boxHeight: 150 });
    const list = tree(c.panelCard({ lines, hint: "[1] Good [2] Fine" }, t)), rows = list.filter((n) => n.props.h === 20);
    const more = words(list).filter((w) => w === "⋯").length;
    expect(rows.length).toBeGreaterThanOrEqual(4);
    expect(rows.length * 20 + more * 18 + 16).toBeLessThanOrEqual(Math.max(96, height - 33 - 150 - 28 - 32));
    expect(words(list)).toEqual(expect.arrayContaining(["  ▸ Row 40".trimStart(), "Close", "Good", "Fine"]));
  }
});

test("a call opened while it ran is read again when a new snapshot has its end", async () => {
  const { c, requests } = await ready();
  const at = (s: string) => ({ ...snapshot("A"), entries: [{ i: 0, k: "tools", tools: [{ name: "Bash", kind: "run", s }] }], total: 1 });
  c.apply(at("run"));
  c.open.add("e0-tool-0");
  c.fetchBody("e0-tool-0", 0, 0);
  requests.shift().resolve({ d: "ls", o: "" });
  await settle();
  c.apply(at("run"));
  expect(requests.length).toBe(0);
  c.apply(at("ok"));
  expect(requests.shift()).toMatchObject({ op: "tool", args: { i: 0, n: 0 } });
});

test("a question put away in one terminal shows in another", async () => {
  const { c, bind } = setup();
  const prompt = { id: "q1", kind: "question", via: "message", q: "Which?", options: [], sel: null };
  for (const [t, shown] of [["A", "q1"], ["B", "q1"], ["A", undefined]] as const) {
    const b = await bind(t);
    b.commands.resolve({ items: [] });
    await b.done;
    c.onEvent({ ev: "live", prompt });
    expect(c.state.prompt?.id).toBe(shown);
    if (shown) c.escape();
  }
});

test("while the agent waits for an answer nothing in the thread says it works", async () => {
  const { c } = await ready();
  const tools = [{ name: "Ask", kind: "ask", s: "run", t0: 1 }];
  c.onEvent({ ev: "entries", total: 1, entries: [{ i: 0, k: "tools", tools }], working: true });
  expect(rowsOf(c.rows({}))[0]).toMatchObject({ live: true, asks: false });
  c.onEvent({ ev: "live", prompt: ask(), working: false, blocked: true });
  expect(c.threadStale()).toBe(true);
  expect(rowsOf(c.rows({}))[0]).toMatchObject({ live: true, asks: true });
  c.onEvent({ ev: "live", prompt: null, working: false, blocked: false });
  expect(rowsOf(c.rows({}))[0].live).toBe(false);
});

test("a question asked in the conversation is put away by Esc until the next message", async () => {
  const { c, bind, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const prompt = { id: "q1", kind: "question", via: "message", q: "Which?", options: [{ label: "Red" }], sel: null };
  const user = (i: number) => c.onEvent({ ev: "entries", total: i + 1, entries: [{ i, k: "user", t: "go" }] });
  const live = (p: any = prompt) => { c.onEvent({ ev: "live", prompt: p, working: false }); return c.state.prompt?.id; };
  user(0);
  expect(live()).toBe("q1");
  c.escape();
  expect(c.state.prompt).toBeNull();
  expect(c.asks.id).toBeNull();
  // A panel over it, and the agent's next event, don't bring it back; another question does show.
  live(null);
  expect(live()).toBeUndefined();
  expect(live({ ...prompt, id: "q2" })).toBe("q2");
  c.apply({ ...snapshot("A"), entries: [{ i: 0, k: "user", t: "go" }], prompt });
  expect(c.state.prompt).toBeNull();
  await settle();
  expect(requests).toEqual([]);
  // Asked again after the person's next message, it is a new question.
  live(null);
  user(1);
  expect(live()).toBe("q1");
});

test("two visible panes stay pinned to their own terminal even as focus and zoom change", () => {
  const { c, panes, faces, calls } = setup("B");
  expect(c.target()).toBe("B");
  expect(c.isShown()).toBe(true);
  panes[0].zoomed = true;
  expect(c.isShown()).toBe(false);
  panes[0].zoomed = false;
  c.swap("B");
  c.toTerminal();
  expect([...faces]).toEqual(["A"]);
  expect(c.isShown()).toBe(false);
  expect(calls).toEqual([["pane.focus", { pane: "pB" }]]);
  c.toChat();
  expect([...faces]).toEqual(["A", "B"]);
  expect(calls.every(([cmd, p]) => cmd === "pane.focus" && p.pane === "pB")).toBe(true);
  panes[1].terminal = "different";
  expect(c.target()).toBeNull();
});

test("a cached conversation cannot send or stop the agent still being watched", async () => {
  const { c, input, requests, bind } = setup();
  const b = await bind("B");
  b.commands.resolve({ items: [] });
  await b.done;
  const a = await bind("A");
  c.swap("B");
  await Promise.resolve();
  expect(c.state.terminal).toBe("B");
  input.set_value("B only");
  c.sendTyped();
  c.stop();
  expect(requests).toHaveLength(0);
  expect(input.value()).toBe("B only");
  a.commands.resolve({ items: [{ name: "from-A" }] });
  await a.done;
  expect(c.cmds).toBeNull();
  const pending = c.sync(cx);
  expect(c.canSend()).toBe(false);
  requests.shift().resolve({ state: snapshot("B") });
  await Promise.resolve();
  requests.shift().resolve({ items: [] });
  await pending;
  c.sendTyped();
  c.keys(["esc"]);
  expect(requests.map(({ op, args }) => [op, args.terminal])).toEqual([["send", "B"], ["keys", "B"]]);
});

test("a late failure stays with its original terminal, including a same-text pending row", async () => {
  const { c, input, requests, bind } = setup();
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  input.set_value("A only");
  c.sendTyped();
  const failed = requests.shift();
  c.swap("B");
  await Promise.resolve();
  c.pending = [{ text: "A only" }];
  failed.resolve({ error: "late failure", back: "A only" });
  await settle();
  expect(input.value()).toBe("");
  expect(c.notice).toBeNull();
  expect(c.pending).toHaveLength(1);
  c.swap("A");
  await Promise.resolve();
  expect(input.value()).toBe("A only");
});

test("two switches in one frame cannot copy the input of the previous pane into an unseen one", async () => {
  const { c, input } = setup();
  c.swap("A");
  await Promise.resolve();
  input.set_value("text for A");
  c.drafts.set("B", "saved for B");
  c.swap("B");
  c.swap("A");
  await Promise.resolve();
  expect(input.value()).toBe("text for A");
  c.swap("B");
  await Promise.resolve();
  expect(input.value()).toBe("saved for B");
});

test("late keys, snapshots, and older pages never change the new conversation", async () => {
  const { c, requests, bind } = setup();
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  c.first = 20;
  const page = c.earlier(cx);
  c.keys(["esc"]);
  c.swap("B");
  c.onEvent({ ev: "snapshot", state: snapshot("A") });
  requests.shift().resolve({ entries: [{ i: 0, t: "from A" }] });
  requests.shift().resolve({ error: "wrong target" });
  await page;
  expect(c.state).toBeNull();
  expect(c.entries).toEqual([]);
  expect(c.notice).toBeNull();
});

test("a detached or hidden pane rejects input even with its previous watch acknowledged", async () => {
  const { c, requests, bind, input, faces, panes } = setup("B");
  const b = await bind("B");
  b.commands.resolve({ items: [] });
  await b.done;
  expect(c.canSend()).toBe(true);
  faces.delete("B");
  input.set_value("leave in B");
  c.sendTyped();
  c.configure("/model");
  faces.add("B");
  panes[1].terminal = "C";
  c.keys(["enter"]);
  expect(requests).toEqual([]);
  expect(input.value()).toBe("leave in B");
});

test("only a fresh echo settles a pending row", async () => {
  const { c, bind, input, panes } = setup("A");
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  c.state.agent = "agy";
  panes[0].program.key = "antigravity";
  c.state.total = 2;
  c.entries = [{ k: "user", t: "test", i: 0 }, { k: "assistant", t: "ok", i: 1 }];
  input.set_value("test");
  c.sendTyped();
  c.settlePending();
  expect(c.pending).toHaveLength(1);
  c.entries.push({ k: "user", t: "test", i: 2 });
  c.settlePending();
  expect(c.pending).toHaveLength(0);
});

test("what the agent puts back in its box after Stop or a cancelled question comes to the message box", async () => {
  const { c, bind, input, requests } = setup("A");
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  input.set_value("queued one");
  c.sendTyped();
  requests.shift().resolve({ ok: true });
  await settle();
  input.set_value("half a thought");
  c.stop();
  expect(requests.map((r) => [r.op, r.args.keys])).toEqual([["keys", ["esc"]]]);
  requests.shift().resolve({ ok: true });
  await settle();
  expect(requests.map((r) => r.op)).toEqual(["back"]);
  requests.shift().resolve({ text: "queued one" });
  await settle();
  expect(input.value()).toBe("half a thought\nqueued one");
  expect(c.notice).toContain("wasn't sent");
  // Nothing came back: nothing changes.
  c.notice = null;
  c.stop();
  requests.splice(0).forEach((r) => r.resolve({ text: null }));
  await settle();
  expect([input.value(), c.notice]).toEqual(["half a thought\nqueued one", null]);
  // It left the box only for the next message, which went out.
  input.set_value("next");
  c.sendTyped();
  requests.shift().resolve({ ok: true, back: "queued two" });
  await settle();
  expect(input.value()).toBe("queued two");
  // The chat has moved on: it waits there as a draft.
  c.stop();
  requests.shift().resolve({ ok: true });
  await settle();
  const back = requests.shift();
  c.swap("B");
  back.resolve({ text: "queued three" });
  await settle();
  expect(c.drafts.get("A")).toBe("queued two\nqueued three");
});

test("a chat bound to the agent that ran before asks for the new one until it has it", async () => {
  const { c, bind, panes } = setup("A");
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  const waits: any[] = [];
  c.acx = { ...cx, timer: { after: (ms: number, f: any) => waits.push(f) } };
  let asked = 0;
  c.refresh = () => { asked++; };
  const draw = () => { c.shown = true; c.host = { panes, focused: panes[0], faces: ["A"] }; c.rebind(); };
  draw();
  expect(waits).toHaveLength(0);
  panes[0].program.key = "antigravity";
  draw();
  draw();
  expect(waits).toHaveLength(1);
  waits.shift()();
  expect(asked).toBe(1);
  draw();
  c.state.agent = "agy";
  draw();
  waits.shift()();
  expect(asked).toBe(1);
  // A shell in front says nothing about the agent.
  panes[0].program.key = "zsh";
  draw();
  expect(waits).toHaveLength(0);
});

test("a shell or a new harness in the old terminal cannot receive a stale chat action", async () => {
  const { c, bind, input, requests, panes, calls } = setup("A");
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  input.set_value("keep");
  for (const key of ["zsh", "pi"]) {
    panes[0].program.key = key;
    c.sendTyped();
    c.keys(["enter"]);
    c.giveBack("A");
  }
  expect(input.value()).toBe("keep");
  expect(calls).toEqual([]);
  expect(requests).toEqual([]);
});

test("a dialog is answered once and a retained draft survives selection", async () => {
  const { c, input, requests, bind } = setup("A");
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  input.set_value("later");
  const p = { id: "a1", kind: "approval", q: "Do you want to proceed?", options: [{ label: "Allow once" }, { label: "Reject" }], sel: 0 };
  c.onEvent({ ev: "live", prompt: p });
  c.sendTyped();
  expect(c.notice).toContain("Choose an answer");
  c.asks.press(1);
  c.asks.press(1);
  c.onEvent({ ev: "live", prompt: { ...p, sel: 1 } });
  c.asks.press(1);
  await settle();
  expect(requests.map(({ op, args }) => [op, args])).toEqual([["answer", { terminal: "A", prompt: { id: "a1" }, act: { pick: 1 } }]]);
  expect(input.value()).toBe("later");
});

test("reusing a reply's prompt never sends, replaces a draft or crosses a session", async () => {
  const { c, bind, input, requests } = setup("A");
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  const user = { k: "user", t: "Check this." }, answer = { k: "assistant", t: "Done." };
  c.entries = [user, answer];
  input.set_value("unsent");
  c.reusePrompt(answer);
  expect(input.value()).toBe("unsent");
  input.set_value("");
  c.reusePrompt({ ...answer });
  expect(input.value()).toBe("");
  c.reusePrompt(answer);
  expect(input.value()).toBe(user.t);
  expect(requests).toEqual([]);
});

test("a clipboard image alone goes through the same live count check as a file", async () => {
  const { c, bind } = setup("A", true);
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  const actions: any[] = [];
  let staged: Promise<void> | undefined;
  c.acx = { ...cx, spawn: (f: any) => { staged = f(cx); } };
  c.chatd.call = async (op: string, params: any) => {
    actions.push([op, params]);
    return { count: 0 };
  };
  c.setHeld("A", "[Image #1]");
  c.sendTyped();
  await staged;
  expect(actions).toEqual([["attachments", { terminal: "A" }]]);
  expect(c.heldText()).toBe("[Image #1]");
  expect(c.notice).toContain("no longer attached");
});

test("a picture is pasted separately and sent only once the original pane confirms it", async () => {
  const { c, input, calls, bind } = setup("B", true);
  const b = await bind("B");
  b.commands.resolve({ items: [] });
  await b.done;
  input.set_value("describe");
  const files = addFiles([], ["/tmp/photo 1.png"]);
  c.uploads.set("B", files);
  const counts = [0, 0, 1];
  const sent: any[] = [];
  c.chatd.call = async (op: string, args: any) => {
    if (op === "attachments") return { count: counts.shift() };
    sent.push([op, args]);
    return { ok: true };
  };
  await c.stageImages(files, files, cx);
  expect(calls).toEqual([
    ["terminal.send_text", { terminal: "B", text: "/tmp/photo 1.png" }],
    ["terminal.send_text", { terminal: "B", text: "describe" }],
  ]);
  expect(sent).toEqual([["send", { terminal: "B", text: "", images: 1 }]]);
  expect(input.value()).toBe("");
  expect(c.files()).toEqual([]);
  expect(c.pending[0].previews).toEqual([{ path: "/tmp/photo 1.png" }]);
});

test("an interrupted image paste never presses Enter or erases edits", async () => {
  const { c, input, calls, bind, faces } = setup("A", true);
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  const files = addFiles([], ["/tmp/a.png", "/tmp/b.png"]);
  c.uploads.set("A", files);
  input.set_value("first");
  const rpc: string[] = [];
  c.chatd.call = async (op: string) => {
    rpc.push(op);
    if (rpc.length > 1) {
      faces.delete("A");
      input.set_value("new draft");
    }
    return { count: rpc.length - 1 };
  };
  await c.stageImages(files, files, cx);
  expect(calls).toHaveLength(1);
  expect(rpc).toEqual(["attachments", "attachments"]);
  expect(c.files()).toHaveLength(2);
  expect(input.value()).toBe("new draft");
});

// What is typed, panels, notices and sending. Each of these was a bug.
const typed = (input: any, c: any, text: string) => { input.set_value(text); c.updateMenu(); };
const clocks = (f: (go: (ms: number) => Promise<void>) => Promise<void>) => async () => {
  const real = Date.now;
  let t = real();
  Date.now = () => t;
  try { await f(async (ms) => { t += ms; await pass(ms); }); } finally { Date.now = real; }
};
const answered = async (requests: any[], r: any) => { requests.splice(0).forEach((q) => q.resolve(r)); await pass(0); };

test("Esc closes what the agent shows also while something is written, which stays", async () => {
  for (const [shows, op] of [[{ panel: { lines: ["x"] } }, "keys"], [{ prompt: ask({ kind: "model", selector: "model" }) }, "keys"], [{ prompt: ask({ kind: "menu" }) }, "answer"]] as const) {
    const { c, input, requests } = await ready();
    c.inputFocused = true;
    input.set_value("half a message");
    c.onEvent({ ev: "live", ...shows });
    c.escape();
    await settle();
    expect(requests.map((r) => [r.op, r.args.keys ?? r.args.act])).toEqual([[op, op === "keys" ? ["esc"] : { cancel: true }]]);
    expect(input.value()).toBe("half a message");
  }
});

test("Enter with text written never chooses a row of the model list, and without it does", async () => {
  const { c, input, requests } = await ready();
  c.onEvent({ ev: "live", prompt: { id: "m1", kind: "model", selector: "model", options: [{ label: "A" }, { label: "B" }], sel: 1 } });
  input.set_value("fix the bug");
  c.submit(cx);
  await settle();
  expect([requests.length, input.value(), Boolean(c.notice)]).toEqual([0, "fix the bug", true]);
  input.set_value("");
  c.submit(cx);
  expect(requests.map((r) => r.args.act)).toEqual([{ pick: 1 }]);
});

test("keys go to what is drawn: a dialog or panel by its id, a turn without one", async () => {
  const { c, requests } = await ready();
  c.state.working = true;
  c.keys(["esc"]);
  c.onEvent({ ev: "live", prompt: ask({ kind: "menu" }) });
  c.keys(["up"]);
  c.onEvent({ ev: "live", prompt: null, panel: { lines: ["x"] } });
  c.keys(["down"]);
  c.onEvent({ ev: "live", panel: { lines: ["x"], id: "p7" } });
  c.keys(["enter"]);
  expect(requests.map((r) => [r.args.prompt?.id, r.args.panel])).toEqual([[undefined, undefined], ["q1", undefined], [undefined, true], [undefined, "p7"]]);
  requests[2].resolve({ stale: true });
  await settle();
  expect(c.notice).toBeNull();
  requests[3].resolve({ stale: true });
  await settle();
  expect(c.notice).toContain("Try again");
});

test("a notice goes with what it is about", clocks(async (go) => {
  const { c, input, requests, panes } = await ready();
  const said = (m: any) => { c.onEvent({ ev: "live", ...m }); return c.notice; };
  input.set_value("half a message\n");
  c.onEvent({ ev: "live", prompt: ask({ options: [{ label: "Red" }] }) });
  c.submit(cx);
  expect(c.notice).not.toBeNull();
  expect(said({ prompt: null, working: true })).toBeNull();
  c.onEvent({ ev: "live", panel: { lines: ["x"] } });
  c.sendTyped();
  expect(c.notice).not.toBeNull();
  expect(said({ panel: null })).toBeNull();
  // Not connected, then connected again.
  panes[0].program.key = "zsh";
  c.sendTyped();
  expect(c.notice).toContain("isn't connected");
  panes[0].program.key = "codex";
  expect(said({ working: true })).toBeNull();
  // Until the agent is done.
  c.configure("/compact");
  expect(c.notice).toContain("is done");
  expect(said({ screen: { ctxPct: 3 } })).not.toBeNull();
  expect(said({ working: false })).toBeNull();
  // What came back stays until it is dealt with.
  requests.length = 0;
  c.sendTyped();
  await answered(requests, { error: "Something is typed in the terminal.", back: "half a message" });
  await go(200000);
  expect([input.value(), said({ screen: { ctxPct: 4 } })]).toEqual(["half a message", "Something is typed in the terminal."]);
}));

test("where a command's answer is: never for one that failed or starts anew, and not over a dialog", clocks(async (go) => {
  const run = async (text: string, r: any) => {
    const s = await ready();
    s.input.set_value(text);
    s.c.sendTyped();
    await go(2500);
    expect(s.c.notice).toBeNull();
    await answered(s.requests, r);
    await go(2500);
    return s.c;
  };
  expect((await run("/mcp", { error: "No." })).notice).toBe("No.");
  expect((await run("/new", { ok: true })).notice).toBeNull();
  expect((await run("/clear", { ok: true })).notice).toBeNull();
  const c = await run("/mcp", { ok: true });
  expect(c.notice).toContain("/mcp ran");
  c.onEvent({ ev: "live", prompt: ask() });
  expect(c.notice).toBeNull();
}));

test("agy's editor of its key bindings is not opened from here", async () => {
  const { c, input, requests, panes } = await ready();
  c.state.agent = "agy";
  panes[0].program.key = "antigravity";
  input.set_value("/keybindings");
  c.sendTyped();
  expect([requests.length, input.value()]).toEqual([0, "/keybindings"]);
  expect(c.notice).toContain("terminal");
});

test("text that didn't go comes back under what is written meanwhile", async () => {
  const s = await ready(), { c, input, requests } = s;
  input.set_value("first message");
  c.sendTyped();
  input.set_value("next");
  await answered(requests, { error: "Something is typed in the terminal.", back: "first message" });
  expect([input.value(), c.pending.length, c.waiting()]).toEqual(["next\nfirst message", 0, false]);
  // An answer to a question that still shows.
  input.set_value("a long considered answer");
  c.onEvent({ ev: "live", prompt: ask() });
  c.asks.draft = null;
  c.sendTyped();
  await settle();
  input.set_value("and");
  await answered(requests, { error: "It didn't go through.", back: "a long considered answer" });
  expect(input.value()).toBe("and\na long considered answer");
  // What the agent's own box held when the model was changed.
  const m = await ready();
  m.c.configure("/compact");
  await answered(m.requests, { ok: true, back: "what Stop gave back" });
  expect(m.input.value()).toBe("what Stop gave back");
});

test("text handed back is no answer to the question on show at the next Enter", async () => {
  const { c, input, requests } = await ready();
  c.state.working = true;
  input.set_value("also rename the helper");
  c.sendTyped();
  c.onEvent({ ev: "live", prompt: ask() });
  await answered(requests, { error: "Answer the agent's question first.", back: "also rename the helper", open: "question" });
  expect(input.value()).toBe("also rename the helper");
  c.submit(cx);
  await settle();
  expect([requests.length, input.value()]).toEqual([0, "also rename the helper"]);
});

test("a message the agent gave back is not still on its way", async () => {
  const { c, input, requests } = await ready();
  c.state.working = true;
  for (const text of ["one", "two", "three"]) {
    input.set_value(text);
    c.sendTyped();
  }
  await answered(requests, { ok: true });
  c.handBack("A", "one\ntwo");
  expect(c.pending.map((p: any) => p.text)).toEqual(["three"]);
  expect(input.value()).toBe("one\ntwo");
});

test("an answer given as a message takes its files along", async () => {
  const { c, input, requests } = await ready();
  c.uploads.set("A", addFiles([], ["/tmp/spec.md"]));
  c.onEvent({ ev: "live", prompt: ask({ via: "message" }), working: true });
  input.set_value("see the attached file");
  c.submit(cx);
  await settle();
  expect(requests.map((r) => r.op)).toEqual(["send"]);
  expect(requests[0].args.text).toContain("/tmp/spec.md");
  expect(c.files()).toEqual([]);
});

test("a message waits for the model chosen just before it, and comes back when that was refused", clocks(async (go) => {
  for (const [end, sent] of [[undefined, 1], [{ error: "No such model." }, 0], [null, 1]] as const) {
    const { c, input, requests } = await ready();
    let done: any;
    c.picker.busy = true;
    c.picker.settled = () => new Promise((resolve) => { done = resolve; });
    input.set_value("hello");
    c.sendTyped();
    await settle();
    expect([requests.length, c.pending.length]).toEqual([0, 1]);
    // null: it never settles.
    if (end === null) await go(2000); else { done(end); await go(0); }
    expect(requests.map((r) => r.op)).toEqual(Array(sent).fill("send"));
    expect([input.value(), c.pending.length]).toEqual(sent ? ["", 1] : ["hello", 0]);
  }
}));

test("a reply that never comes is waited for two minutes, and a failed message leaves no wait", clocks(async (go) => {
  const { c, input, requests } = await ready();
  let draws = 0;
  c.threadCx = { ...cx, notify: () => { draws++; } };
  input.set_value("hello");
  c.sendTyped();
  await answered(requests, { ok: true });
  c.arrived({ ev: "entries", total: 1, entries: [{ i: 0, k: "user", t: "hello" }] });
  await go(60000);
  expect(c.waiting()).toBe(true);
  c.looked = c.threadLook();
  draws = 0;
  await go(61000);
  expect(c.waiting()).toBe(false);
  expect(draws).toBeGreaterThan(0);
  input.set_value("again");
  c.sendTyped();
  await answered(requests, { error: "No.", back: "again" });
  expect(c.waiting()).toBe(false);
}));

test("a message queued behind a long turn shows until it goes or comes back", clocks(async (go) => {
  const { c, input, requests } = await ready();
  c.state.working = true;
  input.set_value("later");
  c.sendTyped();
  await answered(requests, { ok: true });
  for (let i = 0; i < 10; i++) await go(31000);
  expect(c.pending).toHaveLength(1);
  c.arrived({ ev: "state", working: false });
  await go(31000);
  expect(c.pending).toHaveLength(0);
}));

test("another program than the bound agent is asked about less and less often, and the thread keeps its place", clocks(async (go) => {
  const { c, panes } = await ready();
  panes[0].program.key = "pi";
  c.shown = c.shownSent = true;
  c.host = null;
  let watched = 0, jumps = 0;
  c.chatd.call = (op: string) => {
    if (op === "watch") watched++;
    return Promise.resolve(op === "watch" ? { state: snapshot("A") } : { items: [] });
  };
  c.poke = () => { c.sync(c.acx); };
  c.atBottom = () => false;
  c.rebind();
  for (let i = 0; i < 300; i++) {
    c.follow = false;
    await go(200);
    if (c.follow) jumps++;
  }
  expect(watched).toBeGreaterThan(9);
  expect(watched).toBeLessThan(20);
  expect(jumps).toBe(0);
}));

test("a question is taken away only by the moment without one it is in", async () => {
  const { c } = await ready();
  c.onEvent({ ev: "live", prompt: ask(), blocked: true });
  c.onEvent({ ev: "live", prompt: null, blocked: true });
  c.onEvent({ ev: "snapshot", state: { ...snapshot("A"), blocked: true, prompt: ask({ id: "q2" }) } });
  await pass(1000);
  expect(c.state.prompt?.id).toBe("q2");
  // An event that says nothing of it doesn't keep it.
  c.onEvent({ ev: "live", prompt: null, blocked: true });
  c.onEvent({ ev: "live", working: true, blocked: true });
  await pass(1000);
  expect(c.state.prompt).toBeNull();
});

test("a row chosen in the agent's own list goes back when the agent doesn't take it", clocks(async (go) => {
  const { c, requests } = await ready();
  c.onEvent({ ev: "live", prompt: { id: "m1", kind: "effort", selector: "effort", options: [{ label: "low" }, { label: "high" }], sel: 0 } });
  c.answer(1);
  expect(c.state.prompt.sel).toBe(1);
  await answered(requests, { ok: true });
  await go(1100);
  expect(c.state.prompt.sel).toBe(0);
}));

test("a tool that ended while its output was read is read again", async () => {
  const { c, requests } = await ready();
  const tool = (s: string) => c.onEvent({ ev: "entries", total: 1, working: true, entries: [{ i: 0, k: "tools", tools: [{ kind: "run", s, name: "Bash" }] }] });
  tool("run");
  c.open.add("e0-tool-0");
  c.fetchBody("e0-tool-0", 0, 0);
  const first = requests.shift();
  tool("ok");
  first.resolve({ d: "ls" });
  await settle();
  await answered(requests, { d: "ls", o: "all of it" });
  expect(c.bodies.get("e0-tool-0").o).toBe("all of it");
});

test("the commands are read once for a conversation, and never those of the agent before", async () => {
  const { c, requests, panes } = await ready();
  c.cmds = [{ name: "codex-only" }];
  c.onEvent({ ev: "snapshot", state: snapshot("A") });
  expect(requests).toHaveLength(0);
  panes[0].program.key = "claude";
  c.onEvent({ ev: "snapshot", state: { ...snapshot("A"), agent: "claude", session: "A-2" } });
  expect([requests.map((r) => r.op), c.cmds]).toEqual([["commands"], null]);
  // Asked for a new session while on its way: only the last answer counts.
  c.onEvent({ ev: "snapshot", state: { ...snapshot("A"), agent: "claude", session: "A-3" } });
  requests[1].resolve({ items: [{ name: "new" }] });
  requests[0].resolve({ items: [{ name: "old" }] });
  await settle();
  expect(c.cmds).toEqual([{ name: "new" }]);
});

test("Enter takes nothing from a list made for other text, and sends when nothing matches", async () => {
  const { c, input, requests } = await ready();
  typed(input, c, "see @ma");
  await answered(requests, { items: ["main.js", "map.rs"] });
  typed(input, c, "see @thread");
  await pass(100);
  c.submit(cx);
  expect([input.value(), requests.map((r) => r.op)]).toEqual(["see @thread", ["files"]]);
  await answered(requests, { items: [] });
  c.submit(cx);
  expect(requests.map((r) => [r.op, r.args.text])).toEqual([["send", "see @thread"]]);
});

test("a second Stop waits until the first one is done", clocks(async (go) => {
  const { c, requests } = await ready();
  c.state.working = true;
  c.escape();
  c.escape();
  expect(requests.filter((r) => r.op === "keys")).toHaveLength(1);
  await go(10000);
  c.escape();
  expect(requests.filter((r) => r.op === "keys")).toHaveLength(2);
}));

test("an agent that ended takes nothing, says so, and its thread stays", async () => {
  const { c, input, requests } = await ready();
  c.onEvent({ ev: "entries", total: 1, entries: [{ i: 0, k: "assistant", t: "Done." }] });
  c.onEvent({ ev: "state", working: false, ended: true });
  input.set_value("hello");
  c.sendTyped();
  expect([c.canSend(), requests.length, input.value(), c.entries.length]).toEqual([false, 0, "hello", 1]);
  expect(c.notice).toContain("ended");
});

test("a picture's text is what is in the box when it goes, and a second try never sends the first one's", async () => {
  const { c, input, calls, bind } = setup("B", true);
  const b = await bind("B");
  b.commands.resolve({ items: [] });
  await b.done;
  const files = addFiles([], ["/tmp/a.png"]);
  c.uploads.set("B", files);
  input.set_value("first");
  const counts = [0, 1];
  c.chatd.call = async (op: string) => {
    if (op !== "attachments") return { ok: true };
    // Typed on while the picture is placed.
    if (counts.length === 1) input.set_value("first, and more");
    return { count: counts.shift() };
  };
  await c.stageImages(files, files, cx);
  expect(calls.map(([, a]) => a.text)).toEqual(["/tmp/a.png", "first, and more"]);
  // The echo never came: the text is here again, with why.
  expect([input.value(), c.notice]).toEqual(["first, and more", expect.stringContaining("Nothing was submitted")]);
  expect(c.left.text).toBe("first, and more");
});

test("the time a question waits is not the turn's, and a turn that never began has none", clocks(async (go) => {
  const { c, input, requests } = await ready();
  const live = async (m: any) => { c.arrived({ ev: "live", ...m }); await go(1000); };
  input.set_value("go");
  c.sendTyped();
  await go(1000);
  await answered(requests, { ok: true });
  c.state.session = null;
  c.arrived({ ev: "snapshot", state: { ...snapshot("A"), entries: [{ i: 0, k: "user", t: "go" }], total: 1, working: true } });
  await live({ prompt: ask(), working: false, blocked: true });
  expect(c.turn.to).toBeUndefined();
  await live({ prompt: null, working: true, blocked: false });
  c.arrived({ ev: "entries", total: 2, entries: [{ i: 1, k: "assistant", t: "Done." }], working: false });
  expect(c.turn.to - c.turn.from).toBe(2000);
  input.set_value("again");
  c.sendTyped();
  await answered(requests, { ok: true });
  c.arrived({ ev: "entries", total: 3, entries: [{ i: 2, k: "user", t: "again" }] });
  await go(121000);
  expect(c.turn).toBeNull();
}));

// Bug: the timer went on for as long as the window was covered, since only a draw ends it.
test("a reply being typed out asks for frames only while they come", async () => {
  const { c, bind } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const now = Date.now;
  let clock = 1_000_000, frames = 0, drawing = true;
  Date.now = () => clock;
  try {
    c.acx = { ...clocked, spawn: (f: any) => f(clocked) };
    c.threadCx = { ...cx, notify: () => { frames++; if (drawing) c.rows({}); } };
    const run = async (ms: number) => { frames = 0; for (let t = 0; t < ms; t += 90) { clock += 90; await pass(90); } return frames; };
    const reply = (i: number) => c.arrived({ ev: "entries", total: i + 1, entries: [{ i, k: "assistant", t: "word ".repeat(600) }] });
    await pass(1000);
    reply(0);
    c.rows({});
    expect(await run(1800)).toBe(20);
    expect(c.rev.key).toBe("e0");
    await run(5000);
    expect(c.rev).toBeNull();
    reply(1);
    c.rows({});
    drawing = false;
    expect(await run(60000)).toBeLessThan(13);
    expect(c.rev).toBeNull();
  } finally { Date.now = now; }
});

test("a message of any length is drawn in pieces a text view lays out at once", () => {
  for (const own of ["selectable", "raw_html"]) methods.add(own);
  const { c } = setup("A");
  for (const text of ['say "<b>x</b>" & go '.repeat(170), "word ".repeat(1200), "你好，世界。".repeat(900), "a\n\n".repeat(3000)]) {
    for (const el of [c.plain("id", text, "#000000"), c.md("id", text, "#000000")]) {
      const views = tree(el).filter((n) => n.tag === "html" || n.tag === "md");
      expect(Math.max(...views.map((n) => Buffer.byteLength(n.kids[0] as any)))).toBeLessThanOrEqual(4096);
      expect(new Set(views.map((n) => n.args[0])).size).toBe(views.length);
    }
  }
});

test("Enter leaves the text as it is, and a \\ before it makes a new line", async () => {
  const { c, input, requests } = await ready();
  input.set_value("first\nsecond");
  input.set_selected_range({ start: 0, end: 5 });
  c.submit(cx);
  expect(requests.map((r) => r.args.text)).toEqual(["first\nsecond"]);
  input.set_value("one\\ two");
  input.set_selected_range({ start: 4, end: 4 });
  c.submit(cx);
  expect([input.value(), requests.length]).toEqual(["one\n two", 1]);
  // Before the text box takes it: in every key context of the message box but the picker's own.
  const keys: any[] = [];
  setup().c.init({}, { ...cx, bind_keys: (k: any[]) => { keys.push(...k); } });
  const sends = new Set(keys.filter((k) => k.action === "yzc_send" && k.keystroke === "enter").map((k) => k.context.split(" ")[0]));
  for (const [shown, typed] of [[{}, ""], [{}, "x"], [{ panel: { lines: [] } }, ""], [{ prompt: ask() }, ""], [{ prompt: ask({ kind: "model", selector: "model" }) }, ""]] as const) {
    c.state = { ...snapshot("A"), ...shown };
    input.set_value(typed);
    const box = tree(load("./ai-composer.js").composer(c, load("./ui.js").palette({ background: "#ffffff" }), true)).find((n) => n.props.id === "yzc-composer")!;
    expect(sends.has(box.props.key_context.split(" ")[0])).toBe(true);
    expect(box.on["action:yzc_send"]).toBeFunction();
  }
});

test("a raw panel closes at once, and shows again when it is another one or stops a message", clocks(async (go) => {
  const s = await ready(), { c, input, requests } = s;
  const vim = { id: "p1", raw: true, lines: ["~"], hint: "" }, more = { ...vim, lines: ["~", ":"] };
  c.onEvent({ ev: "live", panel: vim });
  c.closePanel();
  expect([c.state.panel, requests.at(-1).args]).toEqual([null, { terminal: "A", keys: ["esc"], panel: "p1" }]);
  // Vim shows the Esc for a second, then the same screen: still closed.
  c.onEvent({ ev: "live", panel: { ...vim, lines: ["~", "^["] } });
  c.onEvent({ ev: "live", panel: vim });
  await go(5000);
  expect([c.state.panel, c.covered()]).toEqual([null, true]);
  c.onEvent({ ev: "live", panel: more });
  expect(c.state.panel.lines).toEqual(["~", ":"]);
  // The Esc brought up something else, which stays: that shows. One a reader knows shows at once.
  c.closePanel();
  c.onEvent({ ev: "live", panel: { ...vim, lines: ["Save? y/n"] } });
  expect(c.state.panel).toBeNull();
  await go(3000);
  expect(c.state.panel.lines).toEqual(["Save? y/n"]);
  c.closePanel();
  c.onEvent({ ev: "live", panel: { id: "p2", lines: ["Status"] } });
  expect(c.state.panel.id).toBe("p2");
  // Gone, and opened anew.
  c.onEvent({ ev: "live", panel: more });
  c.closePanel();
  c.onEvent({ ev: "live", panel: null });
  expect(c.covered()).toBe(false);
  await go(3000);
  c.onEvent({ ev: "live", panel: more });
  expect(c.state.panel.id).toBe("p1");
  c.closePanel();
  requests.length = 0;
  input.set_value("hello");
  // What is written here is no text for it.
  c.giveBack("A");
  expect([s.calls, input.value()]).toEqual([[], "hello"]);
  c.submit(cx);
  c.onEvent({ ev: "snapshot", state: { ...snapshot("A"), panel: more } });
  expect(c.state.panel).toBeNull();
  await answered(requests, { error: "Something else is on its screen.", open: "panel", back: "hello" });
  expect([c.state.panel?.id, input.value(), c.notice]).toEqual(["p1", "hello", "Close what Agent shows first, or answer it above."]);
  // Its own Esc, also from the message box, and the notice goes with it.
  c.escape();
  expect(requests.at(-1).args.keys).toEqual(["esc"]);
  c.onEvent({ ev: "live", panel: null });
  expect(c.notice).toBeNull();
}));

test("an empty Enter chooses only what shows as marked, and grants nothing", async () => {
  const { c, input, requests } = await ready();
  const lines = ["Pick", "❯ one", "  two"];
  for (const [panel, sent] of [[{ lines }, 1], [{ lines, sel: 1 }, 1], [{ lines, sel: null }, 0], [{ lines: ["text"] }, 0], [{ lines, raw: true }, 0], [{ lines, asks: true }, 0]] as const) {
    c.onEvent({ ev: "live", panel });
    requests.length = 0;
    input.set_value("");
    c.submit(cx);
    await settle();
    expect([requests.map((r) => r.args.keys), Boolean(c.notice)]).toEqual([Array(sent).fill(["enter"]), !sent]);
  }
});

test("a key meant for one panel never goes to the next", async () => {
  const { c, requests } = await ready();
  c.onEvent({ ev: "live", panel: { id: "p1", lines: ["Skills"], hint: "type to search", typing: { text: "" } } });
  c.field.field.set_value("pdf");
  const going = c.field.press("enter");
  await settle();
  expect(requests.map((r) => r.args.keys)).toEqual([["p", "d", "f"]]);
  c.onEvent({ ev: "live", panel: { id: "p2", lines: ["Delete it?"], hint: "enter to delete" } });
  await answered(requests, { ok: true });
  await going;
  expect(requests).toEqual([]);
});

test("while a question of the conversation waits, a command is a command and other text its answer", async () => {
  for (const [agent, text, op] of [["codex", "/status", "send"], ["codex", "$review it", "send"], ["claude", "!ls", "send"], ["codex", "/tmp/x is the one", "answer"], ["agy", "!important", "answer"], ["codex", "blue", "answer"]] as const) {
    const { c, input, requests, panes } = await ready();
    c.state.agent = agent;
    panes[0].program.key = agent === "agy" ? "antigravity" : agent;
    c.onEvent({ ev: "live", prompt: ask({ via: "message", header: "Color" }) });
    expect(c.hint()).toBe("Answer: Color");
    input.set_value(text);
    c.submit(cx);
    await settle();
    expect([text, requests.map((r) => r.op)]).toEqual([text, [op]]);
  }
});

test("Stop gives a message that waits for the model back, once, and only a Stop that got there ends the turn", clocks(async (go) => {
  const { c, input, requests } = await ready();
  c.picker.busy = true;
  c.picker.settled = () => new Promise(() => {});
  input.set_value("hello");
  c.sendTyped();
  c.stop();
  await go(0);
  expect([requests.length, input.value(), c.pending.length, c.notice]).toEqual([0, "hello", 0, "Stopped before it was sent."]);
  await go(5000);
  expect([requests.length, input.value()]).toEqual([0, "hello"]);
  c.picker.busy = false;
  c.arrived({ ev: "state", working: true });
  c.stop();
  expect(c.waiting()).toBe(false);
  await answered(requests, { error: "It didn't take the key." });
  expect([c.turn.to, c.waiting(), c.notice]).toEqual([undefined, true, "It didn't take the key."]);
  c.stop();
  await answered(requests, { ok: true });
  expect(c.turn.to).toBeNumber();
}));

test("a send whose end isn't known yet says so, keeps its row and can't go twice", clocks(async (go) => {
  for (const early of [false, true]) for (const [end, box, notice] of [[{ sent: true }, "", null], [{ sent: false, back: "hello", error: "It didn't take it." }, "hello", "It didn't take it."]] as const) {
    const { c, input, requests } = await ready();
    input.set_value("hello");
    c.sendTyped();
    const done = { ev: "settled", terminal: "A", unknown: 7, ...end };
    if (early) c.arrived(done);
    await answered(requests, { unknown: 7 });
    if (!early) {
      await go(100000);
      expect([c.pending.length, input.value(), c.notice]).toEqual([1, "", "Checking whether Agent got this…"]);
      c.arrived(done);
      await go(0);
    }
    expect([c.pending.length, input.value(), c.notice]).toEqual([end.sent ? 1 : 0, box, notice]);
  }
  // The connection went: nobody knows, so it isn't offered again.
  const { c, input, requests } = await ready();
  input.set_value("hello");
  c.sendTyped();
  await answered(requests, { error: "the chat service closed" });
  expect([input.value(), c.pending.length]).toEqual(["", 1]);
  expect(c.notice).toContain("Look in the terminal");
}));

test("a list that can't be seen takes no key, and the commands come while / is written", async () => {
  const { c, input, requests } = setup("A");
  const { openMenu } = load("./ai-composer.js");
  c.swap("A");
  const done = c.sync(cx);
  requests.shift().resolve({ state: snapshot("A") });
  await Promise.resolve();
  input.set_value("/");
  c.updateMenu();
  expect(openMenu(c)).toBeNull();
  requests.shift().resolve({ items: [{ name: "status", kind: "command" }] });
  await done;
  expect(openMenu(c).items.map((i: any) => i.label)).toEqual(["/status"]);
  c.onEvent({ ev: "live", panel: { id: "p1", lines: ["x"] } });
  expect(openMenu(c)).toBeNull();
  c.escape();
  expect(requests.map((r) => r.args.keys)).toEqual([["esc"]]);
});

test("the files for an @ are asked for once in a while, and again while the folder is read", clocks(async (go) => {
  const { c, input, requests } = await ready();
  for (const q of ["@m", "@ma", "@mai", "@main"]) typed(input, c, q);
  expect(requests.map((r) => r.args.q)).toEqual(["m"]);
  await go(100);
  expect(requests.map((r) => r.args.q)).toEqual(["m", "main"]);
  requests.shift().resolve({ stale: true });
  await answered(requests, { loading: true });
  expect([c.menu.loading, c.menu.old]).toEqual([true, true]);
  await go(300);
  expect(requests.map((r) => r.args.q)).toEqual(["main"]);
  await answered(requests, { items: ["main.js"] });
  expect([c.menu.loading, c.menu.old, c.menu.items.length]).toEqual([false, false, 1]);
}));

test("Enter before the agent can take it sends the message once it can, unless it was changed", async () => {
  for (const change of [false, true]) {
    const { c, input, requests } = setup("A");
    c.swap("A");
    await Promise.resolve();
    const done = c.sync(cx);
    input.set_value("hello");
    c.submit(cx);
    expect(c.notice).toContain("as soon as it is");
    if (change) input.set_value("hello, wait");
    requests.shift().resolve({ state: snapshot("A") });
    await Promise.resolve();
    requests.shift().resolve({ items: [] });
    await done;
    await settle();
    expect([requests.map((r) => r.op), c.notice]).toEqual([change ? [] : ["send"], null]);
  }
});

test("an agent that waits without a question the chat can show ends its turn after a while", clocks(async (go) => {
  const { c } = await ready();
  c.arrived({ ev: "state", working: true });
  await go(2000);
  c.arrived({ ev: "state", working: false, blocked: true });
  await go(4000);
  expect(c.turn.to).toBeUndefined();
  await go(2000);
  expect(c.turn.to - c.turn.from).toBe(2000);
}));

test("Claude's editor of its key bindings is not opened from here", async () => {
  const { c, input, requests, panes } = await ready();
  c.state.agent = panes[0].program.key = "claude";
  input.set_value("/keybindings");
  c.submit(cx);
  expect([requests.length, input.value()]).toEqual([0, "/keybindings"]);
});

// The thread, 400 high, with rows as high as `tall` says.
const threaded = async (tall: (key: string) => number) => {
  const s = await ready(), { c } = s, went: any[] = [];
  let end = true;
  Object.assign(c, { width: 600, bodyH: 400, paneWidth: 600, revealed: true, isShown: () => true });
  c.scroll = { scroll_to_item: (i: number, how: string) => { went.push([c.list.show[i].key, how]); end = false; }, scroll_to_bottom: () => { went.push("end"); end = true; } };
  c.atBottom = () => end;
  const draw = () => {
    let sizes: number[] = [];
    for (let k = 0; k < 4; k++) {
      c.thread(load("./ui.js").palette({ background: "#ffffff" }));
      for (const r of [...c.list.todo.values(), { key: "foot", sig: "foot|600" }]) c.list.measured(r, r.key === "foot" ? 40 : tall(r.key));
      sizes = c.list.sizes;
    }
    return sizes;
  };
  return { ...s, went, draw, come: (i: number, k: string, t: string) => { c.arrived({ ev: "entries", total: i + 1, entries: [{ i, k, t }] }); c.rev = null; went.length = 0; return draw(); } };
};

test("a sent message stands at the top of the thread, and its answer fills the room under it", async () => {
  const { c, input, draw, went, come } = await threaded((key) => key === "e3" ? 300 : 60);
  come(0, "user", "one");
  come(1, "assistant", "two");
  input.set_value("three");
  c.sendTyped();
  went.length = 0;
  const under = (key: string) => c.list.sizes.slice(c.list.indexOf(key)).reduce((a: number, b: number) => a + b, 0);
  draw();
  expect([went.at(-1), under("p" + c.pending[0].at)]).toEqual(["end", 400]);
  come(2, "user", "three");
  expect([went.at(-1), under("e2")]).toEqual(["end", 400]);
  come(3, "assistant", "four");
  expect([went.at(-1), under("e2")]).toEqual(["end", 400]);
  come(4, "assistant", "five");
  expect(under("e2")).toBe(460);
});

test("a reply longer than the thread is shown from its start, a short one at its end", async () => {
  const { come, went, draw, c } = await threaded((key) => key === "e1" ? 900 : 60);
  come(0, "user", "one");
  expect(went).toContain("end");
  come(1, "assistant", "long");
  expect(went).toEqual([["e0", "start"]]);
  // Whoever scrolled back to the end stays there.
  c.scroll.scroll_to_bottom();
  come(2, "user", "two");
  come(3, "assistant", "short");
  expect(went.at(-1)).toBe("end");
  draw();
  expect(went.at(-1)).toBe("end");
});

test("the message box has fewer lines in a low pane, so that its keys stay in it", async () => {
  const { c } = await ready(), { boxRows } = load("./ai-composer.js");
  for (const [paneHeight, prompt, keys] of [[900, null, 124], [461, ask(), 124], [420, null, 84], [291, null, 84], [291, ask(), 24], [231, ask(), 24], [120, ask(), 24]] as const) {
    Object.assign(c, { paneHeight, notice: null });
    c.state.prompt = prompt;
    const rows = boxRows(c);
    expect(rows).toBeGreaterThan(0);
    expect(rows).toBeLessThan(9);
    if (rows > 1) expect(33 + 20 + 46 + keys + 23 * rows).toBeLessThanOrEqual(paneHeight);
  }
});

test("a list fits over the message box in a low pane, and the wait for the person has no clock", async () => {
  const { c, input } = await ready();
  c.cmds = Array.from({ length: 20 }, (_, i) => ({ name: "cmd" + i }));
  const t = load("./ui.js").palette({ background: "#ffffff" }), draw = () => tree(load("./ai-composer.js").composer(c, t, true));
  typed(input, c, "/cmd");
  c.boxHeight = 150;
  for (const [paneHeight, notice] of [[900, null], [420, null], [420, "Something to know"], [340, null]] as const) {
    Object.assign(c, { paneHeight, notice });
    c.noticeHeight = notice ? 30 : 0;
    const list = draw(), rows = list.filter((n) => /^yzc-menu-\d/.test(n.props.id)).length, foot = words(list).includes("to move");
    expect(rows).toBeGreaterThan(0);
    // The header, the box and its gap, a notice, the list's own edges and heading, then its rows and keys.
    expect(33 + 150 + 20 + (notice ? 38 : 0) + 46 + 40 * rows + (foot ? 28 : 0)).toBeLessThanOrEqual(paneHeight);
  }
  // A question in a pane lower still: one line for the message, and no row of keys.
  Object.assign(c, { paneHeight: 290, menu: null });
  expect(draw().some((n) => n.props.id === "yzc-attach")).toBe(true);
  c.onEvent({ ev: "live", prompt: ask() });
  expect(draw().some((n) => n.props.id === "yzc-attach")).toBe(false);
  c.onEvent({ ev: "live", prompt: null });
  input.set_value("");
  Object.assign(c, { paneHeight: 900, turn: { from: Date.now() - 5000 } });
  c.state.working = true;
  expect(words(draw()).join()).toContain("Working · 5s");
  c.state.blocked = true;
  expect(words(draw())).toContain("Waiting for you");
});
