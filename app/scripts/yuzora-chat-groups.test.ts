import { expect, test } from "bun:test";
import { by, load, tree, words } from "./yuzora-chat-fixture";
import { ASKS, chainLabel, clock, elapsed, groupRows, isLive, nextTick, segments, spent, toggle, took, toolsLabel, track, verb } from "../defaults/mods/yuzora-chat/groups.js";

const think = (i: number, more = {}) => ({ i, k: "thinking", t: "thought " + i, ...more });
const say = (i: number, t = "reply") => ({ i, k: "assistant", t });
const user = (i: number) => ({ i, k: "user", t: "go" });
const call = (kind: string, s = "ok", more = {}) => ({ name: kind, kind, s, ...more });
const tools = (i: number, ...list: any[]) => ({ i, k: "tools", tools: list });

function view(entries: any[], over: any = {}) {
  const segs = segments(entries);
  const ctx = { open: new Set<string>(), seen: new Map(), working: false, now: 0, width: 500,
    entry: (e: any) => ({ key: "e" + e.i, kind: e.k, e, sig: "" }), body: () => undefined, ...over };
  return { segs, ctx, ...groupRows(segs, ctx) };
}
const shape = (rows: any[]) => rows.map((r) => r.kind + ":" + r.key);

test("lookups after a thought join its chain as they start", () => {
  const entries = [user(0), think(1), tools(2, call("read"), call("search")), think(3), tools(4, call("read")), say(5)];
  expect(shape(view(entries).rows)).toEqual(["user:e0", "chain:e1", "assistant:e5"]);
  const { rows } = view(entries, { open: new Set(["e1"]) });
  expect(shape(rows)).toEqual(["user:e0", "chain:e1", "step:e1-thought", "step:e2-tool-0", "step:e2-tool-1", "step:e3-thought", "step:e4-tool-0", "assistant:e5"]);
  expect(rows.filter((r) => r.last).map((r) => r.key)).toEqual(["e4-tool-0"]);
  expect(rows.filter((r) => r.first).map((r) => r.key)).toEqual(["e1-thought"]);
});

// Bug: the chain folded 900 ms after each read began, and opened again, longer, at the next thought.
test("a chain stays open through thought, read, thought, read", () => {
  const seen = new Map(), entries: any[] = [];
  let now = 0;
  for (let i = 0; i < 8; i++, now += 2000) {
    entries.push(i % 2 ? tools(i, call("read", "run", { t0: now })) : think(i, { t0: now }));
    const { segs, rows } = view(entries, { working: true, seen, now });
    track(seen, segs, true, now);
    // By itself it shows its thoughts only; opened by the person, its lookups too.
    expect([segs.length, rows[0].expanded, rows.length]).toEqual([1, true, (i >> 1) + 2]);
    const all = view(entries, { working: true, seen, now, open: new Set(["e0"]) }).rows;
    expect(all.length).toBe(i + 2);
    if (i % 2) expect(all.at(-1)).toMatchObject({ live: true, tool: { s: "run" } });
    entries[i] = { ...entries[i], ...(i % 2 && { tools: [call("read", "ok", { t0: now, t1: now + 1 })] }) };
  }
});

test("a call that only ran the ones listed after it is neither shown nor counted, unless it failed", () => {
  const list = (s: string) => [tools(0, call("run", s, { wraps: true }), call("read"), call("edit"))];
  const open = new Set(["e0"]);
  expect(shape(view(list("ok"), { open }).rows)).toEqual(["tools:e0", "tool:e0-tool-1", "tool:e0-tool-2"]);
  expect(toolsLabel(segments(list("ok"))[0], false)).toBe("Used 2 tools");
  expect(toolsLabel(segments(list("err"))[0], false)).toBe("Used 3 tools, 1 failed");
  expect(shape(view([tools(0, call("run", "ok", { wraps: true }))]).rows)).toEqual([]);
});

test("while the agent waits for the person its group says so and shows no work", () => {
  const entries = [tools(0, call("ask", "run", { t0: 1000 }))], open = new Set(["e0"]);
  const { rows } = view(entries, { working: ASKS, now: 60000, open });
  expect(rows.map((r: any) => [r.live, r.asks])).toEqual([[true, true], [true, true]]);
  expect([toolsLabel(rows[0].seg, true, true), chainLabel(rows[0].seg, true, true)]).toEqual(["Waiting for you", "Waiting for you"]);
  // Bug: the command that waits for an answer was listed as "Running", with a clock.
  const row = view([tools(0, call("run", "run", { t0: 1000, run: "Running", detail: "ls" }))], { working: ASKS, now: 60000, open }).rows[1];
  expect(words(tree(load("./ai-tool-calls.js").toolCall(row, load("./ui.js").palette({ background: "#ffffff" }), "x", [])))).toEqual(["Waiting for you", "ls", ""]);
});

test("a command, an edit, a message or text ends a chain; an empty reply doesn't", () => {
  expect(shape(view([think(1), tools(2, call("read"), call("run")), think(3)]).rows)).toEqual(["chain:e1", "tools:e2", "chain:e3"]);
  expect(shape(view([think(1), say(2), think(3)]).rows)).toEqual(["chain:e1", "assistant:e2", "chain:e3"]);
  expect(shape(view([think(1), say(2, " "), think(3), user(4)]).rows)).toEqual(["chain:e1", "user:e4"]);
});

test("tools stay folded, at work and after; a chain that was at work folds after its delay", () => {
  const entries = [tools(1, call("run", "run")), say(2)];
  expect(shape(view(entries).rows)).toEqual(["tools:e1", "assistant:e2"]);

  const seen = new Map(), runs = [tools(1, call("run", "run"))];
  expect(track(seen, segments(runs), true, 1000)).toBeNull();
  expect(shape(view(runs, { working: true, seen }).rows)).toEqual(["tools:e1"]);
  expect(track(seen, segments([tools(1, call("run")), say(2)]), true, 2000)).toBeNull();
  expect(seen.size).toBe(0);

  const over = [think(1), say(2)];
  track(seen, segments([think(1)]), true, 0);
  expect(track(seen, segments(over), true, 2000)).toBe(900);
  expect(track(seen, segments(over), true, 2400)).toBe(500);
  expect(view(over, { seen, now: 2899 }).rows).toHaveLength(3);
  expect(view(over, { seen, now: 2900 }).rows).toHaveLength(2);
  expect(track(seen, segments(over), true, 2900)).toBeNull();
  expect(seen.size).toBe(0);
});

test("the person's own open or close wins in both directions", () => {
  const running = [tools(1, call("run", "run"))];
  const open = new Set<string>();
  toggle(open, "e1", true);
  expect(shape(view(running, { working: true, open }).rows)).toEqual(["tools:e1"]);
  toggle(open, "e1", false);
  expect([...open]).toEqual(["e1"]);
  expect(view([...running, say(2)], { open }).rows).toHaveLength(3);
});

test("between two calls of a turn the group stays live, and an old one never does", () => {
  const between = [tools(1, call("run"))];
  expect(isLive(segments(between)[0], true)).toBe(true);
  expect(isLive(segments(between)[0], false)).toBe(false);
  expect(isLive(segments([...between, say(2)])[0], true)).toBe(false);
  // Left running by an interrupted turn.
  expect(isLive(segments([tools(1, call("run", "run")), user(2)])[0], false)).toBe(false);
});

test("durations come from the transcript or aren't said", () => {
  const seg = (...e: any[]) => segments(e)[0];
  expect(chainLabel(seg(think(1, { t0: 1000, t1: 1200 })), false)).toBe("Thought for 1s");
  expect(chainLabel(seg(think(1, { t0: 1000, t1: 4000 }), tools(2, call("read", "ok", { t0: 4000, t1: 5000 })), think(3, { t0: 5000, t1: 13000 })), false)).toBe("Thought for 12s");
  expect(chainLabel(seg(think(1, { t0: 1000, t1: 4000 }), think(2)), false)).toBe("Thought");
  expect(chainLabel(seg(think(1, { t1: 4000 })), false)).toBe("Thought");
  expect(chainLabel(seg(think(1)), true)).toBe("Thinking");
  expect(toolsLabel(seg(tools(1, call("run"))), false)).toBe("Used 1 tool");
  expect(toolsLabel(seg(tools(1, call("run"), call("edit", "err"))), false)).toBe("Used 2 tools, 1 failed");
  expect([clock(65000), spent(1340), spent(59960), elapsed(9949), elapsed(12900)]).toEqual(["1m 5s", "1.3s", "1m 0s", "9s", "12s"]);
});

// Bug: the time from the first start to the last end, with the model's own time and a hidden wrapper in it.
test("a group's time is what its calls took, added up, and nothing where one doesn't say", () => {
  const seg = (...list: any[]) => segments([tools(1, ...list)])[0];
  const ran = (t0: number, t1: number, more = {}) => call("run", "ok", { t0, t1, ...more });
  expect(took(seg(ran(0, 24000, { wraps: true }), ran(1000, 3000), ran(9000, 10000), ran(20000, 21000)))).toBe(4000);
  expect(took(seg(ran(0, 2000), call("run")))).toBeNull();
  // The time a person took to answer or to say no isn't a tool's.
  const no = call("edit", "off", { result: "Declined", t0: 0, t1: 21800 });
  expect([took(seg(ran(0, 2000), no, call("ask", "ok", { t0: 0, t1: 60000 }))), took(seg(no))]).toEqual([2000, null]);
  expect(took(seg(ran(0, 2000), call("run", "run", { t0: 3000 })), 4500)).toBe(3500);
});

// Bug: "Working" with a spinner and a clock for as long as the agent thought after its last call.
test("a group whose calls have all ended works and counts no more", () => {
  const between = [tools(1, call("run", "ok", { t0: 0, t1: 2000 }))];
  const { rows, live, segs } = view(between, { working: true, now: 9000 });
  expect([rows[0].live, rows.length, live]).toEqual([false, 1, false]);
  expect(nextTick(segs[0], 9000)).toBeNull();
  // The next one goes on from there.
  const next = segments([tools(1, call("run", "ok", { t0: 0, t1: 2000 }), call("run", "run", { t0: 9000 }))])[0];
  expect([took(next, 9400), nextTick(next, 9400)]).toEqual([2400, 600]);
  // Two at once: one drawing a second, when the sum is a whole one.
  const both = segments([tools(1, call("run", "run", { t0: 0 }), call("run", "run", { t0: 0 }))])[0];
  expect([nextTick(both, 1200), took(both, 1200 + nextTick(both, 1200)!)! % 1000]).toEqual([800, 0]);
  // A model goes on thinking after a lookup.
  expect(view([think(1, { t0: 0, t1: 5 }), tools(2, call("read", "ok", { t0: 5, t1: 9 }))], { working: true, now: 3400 }).rows[0].live).toBe(true);
  expect(nextTick(segments([think(1, { t0: 0 })])[0], 3400)).toBe(600);
});

// Bug: "Used 1 tool 21.8s", "Edited w.txt Declined": nothing was edited.
test("a declined call isn't told as done or failed", () => {
  const list = [call("run", "err"), call("edit", "off", { result: "Declined" }), call("run", "off", { result: "Interrupted" })];
  expect(toolsLabel(segments([tools(1, ...list)])[0], false)).toBe("Used 3 tools, 1 failed, 1 declined");
  const word = (run: string, done: string, s: string, live = false) => verb({ run, done, s, name: "n" }, live);
  expect([word("Editing", "Edited", "off"), word("Running", "Ran", "off"), word("Using deploy", "Used deploy", "off"), word("Reading", "Read", "run")]).toEqual(["Edit", "Run", "Use deploy", "Read"]);
  expect([word("Editing", "Edited", "ok"), word("Editing", "Edited", "err"), word("Editing", "Edited", "run", true), verb({ name: "n", s: "ok" }, false)]).toEqual(["Edited", "Edited", "Editing", "n"]);
});

// Bug: 650 ms after the turn ended the group folded over the output being read.
test("a group stays open while a person has one of its calls open, and doesn't fold as that one closes", () => {
  const over = [tools(1, call("run"), call("run")), say(2)], open = new Set<string>();
  const count = () => view(over, { open }).rows.length;
  toggle(open, "e1-tool-1", false);
  expect(count()).toBe(4);
  toggle(open, "e1-tool-1", true);
  expect(count()).toBe(4);
  toggle(open, "e1", true);
  expect(count()).toBe(2);
});

test("a time that goes on never re-measures a row", () => {
  const run = [tools(1, call("run", "run", { t0: 1000 }))];
  const at = (now: number) => view(run, { working: true, seen: new Map([["e1", 0]]), now });
  expect(at(2000).live).toBe(true);
  expect(at(2000).rows.map((r: any) => r.sig)).toEqual(at(12000).rows.map((r: any) => r.sig));
  expect(view([tools(1, call("run", "ok", { t0: 1, t1: 2 })), say(2)], { now: 9 }).live).toBe(false);
});

test("an opened call waits for its body and is measured again when it comes", () => {
  const entries = [tools(1, call("run")), say(2)];
  const open = new Set(["e1", "e1-tool-0"]);
  const wait = view(entries, { open }).rows[1];
  const got = view(entries, { open, body: () => ({ d: "ls", o: "a\nb" }) }).rows[1];
  expect(wait).toMatchObject({ expanded: true, i: 1, n: 0 });
  expect(got.body.o).toBe("a\nb");
  expect(got.sig).not.toBe(wait.sig);
});

const { palette } = load("./ui.js");
const { toolCall, toolCalls } = load("./ai-tool-calls.js");
const { reasoning, reasoningStep } = load("./ai-reasoning.js");
const themes = ["#ffffff", "#09090b"].map((background) => palette({ background }));
const chat = { md: (_id: string, text: string) => text };
const group = (list: any[], over: any = {}) => view([tools(1, ...list)], { open: new Set(["e1", ...list.map((_x, n) => "e1-tool-" + n)]), body: () => ({ d: "ls", o: "a\nb" }), ...over }).rows;
const named = (kind: string, run: string, done: string, s = "ok", more = {}) => call(kind, s, { run, done, detail: "x.rs", ...more });

// Bug: a declined edit read "Edited x.rs", with an orange pencil, and nothing told the group's row of it.
test("a declined call is drawn grey, with a plain verb; a failed one keeps its red", () => {
  for (const t of themes) {
    const [head, no, bad] = group([named("edit", "Editing", "Edited", "off", { result: "Declined" }), named("run", "Running", "Ran", "err")]);
    const [row, failed] = [no, bad].map((r) => tree(toolCall(r, t, r.key, [])));
    expect(words(row)).toEqual(["Edit", "x.rs", "Declined", "ls", "a\nb"]);
    expect(row.find((n) => n.tag === "svg")!.props.text_color).toBe(t.faint);
    expect(row.find((n) => n.kids[0] === "Declined")!.props.text_color).toBe(t.muted);
    expect(failed.find((n) => n.kids[0] === "Failed")!.props.text_color).toBe(t.danger);
    const list = tree(toolCalls(head, t, "h"));
    expect(words(list)).toEqual(["Used 2 tools, 1 failed, 1 declined"]);
    expect(list.filter((n) => n.tag === "svg").map((n) => n.props.text_color)).toEqual([t.rose, t.dim]);
  }
});

// Bug: 14 calls were four circles, one a kind, and nothing said so.
test("the folded stack has a circle a call, and counts those it has no room for", () => {
  const drawn = (n: number) => tree(toolCalls(group(Array.from({ length: n }, () => named("read", "Reading", "Read")))[0], themes[0], "h"));
  expect([drawn(6).filter((n) => n.tag === "svg").length, words(drawn(6))]).toEqual([6, ["Used 6 tools"]]);
  expect([drawn(14).filter((n) => n.tag === "svg").length, words(drawn(14))]).toEqual([5, ["+9", "Used 14 tools"]]);
});

// Bug: three commands that ran side by side for 3 s had taken 10 s.
test("calls that ran at once count once, and one with no time of its own says none", () => {
  const ms = (now: number | undefined, ...list: any[]) => took(segments([tools(1, ...list)])[0], now);
  const at = (t0: number, t1: number) => call("run", "ok", { t0, t1 }), run = (t0: number) => call("run", "run", { t0 });
  expect(ms(4000, run(1000), run(1000), run(2000))).toBe(3000);
  expect(ms(undefined, at(5000, 6000), at(0, 2000), at(500, 1000))).toBe(3000);
  expect([ms(undefined, at(5000, 5000)), ms(undefined, at(0, 9), call("run"))]).toEqual([null, null]);
});

test("a folded group at work says what runs, and opens", () => {
  const named2 = (detail: string, s: string) => ({ ...call("run", s, { run: "Running", done: "Ran", t0: 1000, t1: 2000 }), detail });
  const at = (over: any) => { const r = view([tools(1, named2("ls", "ok"), named2("bun test", "run"))], { working: true, now: 4000, ...over }).rows[0]; return tree(toolCalls(r, themes[0], "h")); };
  expect(words(at({})).slice(0, 2)).toEqual(["Running", "bun test"]);
  expect(words(at({ open: new Set(["e1"]) }))[0]).toBe("Working");
  expect(words(at({ working: ASKS }))).toEqual(["Waiting for you"]);
  expect(at({}).some((n) => n.tag === "Chevron")).toBe(true);
});

test("a web search looks like a search, and a page fetched like a file", () => {
  const rows = group([named("web", "Searching", "Searched", "ok", { name: "WebSearch" }), named("web", "Fetching", "Fetched", "ok", { name: "read_url_content" })]);
  const icons = rows.slice(1).map((r) => tree(toolCall(r, themes[1], r.key, [])).find((n) => n.tag === "svg")!);
  expect(icons.map((n) => [n.args[0].match(/(\w+)\.svg/)![1], n.props.text_color])).toEqual([["search", themes[1].sky], ["file", themes[1].violet]]);
});

test("long arguments and output have a scrollbar", () => {
  const list = tree(toolCall(group([named("run", "Running", "Ran")])[1], themes[0], "c", []));
  expect(list.filter((n) => n.tag === "Scrollbar").map((n) => n.args[0])).toEqual(["c-args", "c-result"]);
  expect(by(list, "c-result")!.props.max_h).toBe(260);
});

// Bug: each lookup's text left a picture of itself in the window's memory for good.
test("only the fixed word Thinking shimmers", () => {
  const entries = [think(1, { t0: 0, t1: 5 }), tools(2, named("search", "Searching", "Searched", "run", { t0: 5 }))];
  const { rows } = view(entries, { working: true, now: 9, open: new Set(["e1"]) });
  for (const t of themes) {
    const list = rows.flatMap((r: any) => tree(r.kind === "chain" ? reasoning(r, t, r.key) : reasoningStep(chat, r, t, r.key, [])));
    expect(list.filter((n: any) => n.tag === "Shimmer").map((n: any) => n.args[1].text)).toEqual(["Thinking"]);
    expect(list.find((n: any) => n.kids[0] === "x.rs").props.text_color).toBe(t.strong);
  }
});
