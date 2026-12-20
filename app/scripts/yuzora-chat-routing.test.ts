// Drive the shipped Chat methods with a delayed transport. Each view gets its own
// input and connection as it does in herdr-shell, without starting an agent.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import * as controls from "../defaults/mods/yuzora-chat/controls.js";
const { addFiles } = controls;

const source = readFileSync(new URL("../defaults/mods/yuzora-chat/main.js", import.meta.url), "utf8")
  .replace(/^import .*;$/gm, "").replace("export default class", "class");
const noop = () => {};
const cx = { new: noop, notify: noop, bind_keys: noop, spawn: noop };
const snapshot = (terminal: string) => ({ terminal, agent: "codex", entries: [], session: terminal + "-1" });
const setup = (pane?: string, immediate = false) => {
  let text = "";
  let cursor = 0;
  const input = { on: noop, set_auto_grow: noop, focus: noop,
    set_selected_range: (r: { start: number }) => { cursor = r.start; },
    selected_range: () => ({ start: cursor, end: cursor }),
    value: () => text, set_value: (s: string) => { text = s; cursor = s.length; } };
  const calls: any[] = [];
  const panes = ["A", "B"].map((t) => ({ terminal: t, pane: "p" + t, tab: "one", program: { key: "codex" }, focused: t === "A" }));
  const props = pane ? { pane: "p" + pane, terminal: pane, chatPane: true } : {};
  const faces = new Set(["A", "B"]);
  const stubs = {
    ...controls,
    View: class {}, Chatd: class {}, TextareaState: { new: () => input }, VirtualListScrollHandle: { new: noop },
    panes: () => panes, focused: () => panes.find((p) => p.focused), props: () => props,
    shared: () => "A", chattable: () => true, chatFaces: () => [...faces], chatShown: () => true,
    setChatFace: (t: string, show: boolean) => show ? faces.add(t) : faces.delete(t),
    sleep: () => immediate ? Promise.resolve() : new Promise(noop), run: (name: string, args: any) => calls.push([name, args]),
    checking: () => false, theme: () => ({}), PIECE: 16384,
    readDraft: async () => ({ text: calls.length > 1 ? "[Image #1] describe" : "[Image #1]" }),
    attachments: () => 1,
  };
  const Chat = new Function(...Object.keys(stubs), source + "\nreturn Chat;")(...Object.values(stubs));
  const c = new Chat();
  c.init(props, cx);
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
  const page = (offset: number) => ({ selector: "model", q: "Select Model and Effort", sel: 2, below: true,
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
  show(page(0));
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
  show({ q: "Allow?", options: ["Yes", "No"], sel: 1 });
  wheel(1, true);
  expect(requests).toHaveLength(0);
  expect(input.value()).toBe("a draft");
});

test("limits, scope, stale menus and pane changes keep navigation separate from confirmation", async () => {
  const { c, bind, requests } = setup("A");
  const b = await bind("A");
  b.commands.resolve({ items: [] });
  await b.done;
  const p = { q: "Scope: all | scoped", selector: "model", scope: true, sel: 0, options: ["A", "B"], position: 52, total: 53 };
  c.onEvent({ ev: "live", prompt: p });
  c.moveModel(p, 7);
  expect(requests.shift().args.step).toBe(1);
  const end = { ...p, position: 53, sel: 1 };
  c.onEvent({ ev: "live", prompt: end });
  c.moveModel(end, 1);
  c.moveModel(p, -1);
  expect(requests).toHaveLength(0);
  c.moveModel(end, "scope");
  expect(requests.shift().args.step).toBe("scope");
  const next = { ...p, position: 1, total: 2 };
  c.onEvent({ ev: "live", prompt: next });
  c.moveModel(next, -1);
  c.answer(1, next);
  expect(requests.shift()).toMatchObject({ op: "answer", args: { answer: 1, terminal: "A", prompt: next } });
  c.swap("B");
  c.moveModel(next, 1);
  expect(requests).toHaveLength(0);
});

test("tool rows show live calls, then only the final result, with independent manual disclosures", () => {
  const { c } = setup("A");
  c.swap("A");
  const item = (ti: string, s = "ok") => ({ ti, s, d: ti + ".txt", o: s === "run" ? "" : ti + " result" });
  const group = (i: number, ...tools: unknown[]) => ({ i, k: "tools", tools });
  const one = group(1, item("a"), item("b", "run"), item("c", "run"));
  c.entries = [{ i: 0, k: "user" }, one];
  const rows = () => c.rows({}).filter((r: any) => r.kind === "tool");
  const expanded = () => rows().filter((r: any) => r.expanded).map((r: any) => r.tool.ti);
  const click = (row: any) => c.clickRow(row.key, cx, row);
  expect(expanded()).toEqual(["b", "c"]);
  c.entries[1] = group(1, item("a"), item("b", "run"), item("c"));
  expect(expanded()).toEqual(["b"]);
  c.entries[1] = group(1, item("a"), item("b", "err"), item("c"));
  expect(expanded()).toEqual(["c"]);
  expect(rows()).toHaveLength(3);
  click(rows()[0]);
  expect(expanded()).toEqual(["a", "c"]);
  click(rows()[2]);
  expect(expanded()).toEqual(["a"]);
  c.entries.push({ i: 2, k: "thinking" }, group(3, item("d", "run")));
  expect(expanded()).toEqual(["a", "d"]);
  c.entries[3] = group(3, item("d", "err"));
  c.entries.push({ i: 4, k: "assistant" });
  expect(expanded()).toEqual(["a", "d"]);
  const copied: string[] = [];
  c.copyRow(rows()[1].key, { write_to_clipboard: (t: string) => copied.push(t) });
  expect(copied).toEqual(["b\nb.txt\nb result"]);
  click(c.rows({}).find((r: any) => r.key === "e1"));
  expect(rows()).toHaveLength(1);
  click(c.rows({}).find((r: any) => r.key === "e1"));
  expect(expanded()).toEqual(["a", "d"]);
});

test("the first visible reply folds completed calls once and a later tool can still open", () => {
  const { c } = setup("A");
  const group = (i: number, s: string) => ({ i, k: "tools", tools: [{ ti: "Read", s }] });
  const groups = () => c.rows({}).filter((r: any) => r.kind === "tools");
  const open = () => groups().map((r: any) => r.expanded);
  c.entries = [group(0, "ok"), { i: 1, k: "thinking" }, group(2, "ok"), { i: 3, k: "assistant", t: " " }];
  expect(open()).toEqual([true, true]);
  c.entries[3] = { i: 3, k: "assistant", t: "A" };
  expect(open()).toEqual([false, false]);
  c.clickRow("e2", cx, groups()[1]);
  c.entries[3] = { i: 3, k: "assistant", t: "An answer" };
  expect(open()).toEqual([false, true]);
  c.entries.push(group(4, "run"), { i: 5, k: "assistant", images: ["file"] });
  expect(open()).toEqual([false, true, true]);
  c.entries[4] = group(4, "ok");
  expect(open()).toEqual([false, true, false]);
});

test("starting a new turn folds old groups and reopening a group shows its last result", () => {
  const { c } = setup("A");
  c.entries = [{ i: 0, k: "tools", tools: [{ ti: "a", s: "ok" }, { ti: "b", s: "ok" }] }, { i: 1, k: "user" }];
  const [group, user] = c.rows({});
  expect(user.kind).toBe("user");
  c.clickRow(group.key, cx, group);
  const rows = c.rows({});
  expect(rows.map((r: any) => r.kind)).toEqual(["tools", "tool", "tool", "user"]);
  expect(rows[1].expanded).toBe(false);
  expect(rows[2].expanded).toBe(true);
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
  failed.resolve({ error: "late failure" });
  await Promise.resolve();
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

test("only a fresh echo settles a pending row, including agy's automatic plan prefix", async () => {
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
  c.entries.push({ k: "user", t: "/plan test", i: 2 });
  c.settlePending();
  expect(c.pending).toHaveLength(0);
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

test("the exact displayed question goes back once and a retained draft survives selection", async () => {
  const { c, input, requests, bind } = setup("A");
  const a = await bind("A");
  a.commands.resolve({ items: [] });
  await a.done;
  input.set_value("later");
  const p = { q: "Do you want to proceed?", options: ["Allow once", "Reject"], sel: 0 };
  c.state.prompt = p;
  c.sendTyped();
  c.answer(0, { ...p, q: "earlier" });
  c.answer(1, p);
  c.answer(1, p);
  c.state.prompt = { ...p, sel: 1 };
  c.answer(1, c.state.prompt);
  expect(requests.map(({ op, args }) => [op, args])).toEqual([["answer", { terminal: "A", answer: 1, prompt: p }]]);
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
  await c.stageImages(files, files, "describe", "describe", cx);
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
  await c.stageImages(files, files, "first", "first", cx);
  expect(calls).toHaveLength(1);
  expect(rpc).toEqual(["attachments", "attachments"]);
  expect(c.files()).toHaveLength(2);
  expect(input.value()).toBe("new draft");
});
