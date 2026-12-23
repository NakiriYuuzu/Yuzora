// The rows the thread keeps between draws (thread.js) against the ones built from nothing.
import { expect, test } from "bun:test";
import { ASKS, groupRows, segments, toggle, track } from "../defaults/mods/yuzora-chat/groups.js";
import { ThreadRows, untilTick } from "../defaults/mods/yuzora-chat/thread.js";
import { rowsOf } from "./yuzora-chat-fixture";

// mulberry32
const random = (seed: number) => () => {
  let t = seed += 0x6d2b79f5;
  t = Math.imul(t ^ t >>> 15, t | 1);
  t ^= t + Math.imul(t ^ t >>> 7, t | 61);
  return ((t ^ t >>> 14) >>> 0) / 4294967296;
};
const shape = (rows: any[]) => rows.map((r) => [r.key, r.kind, r.sig, r.expanded, r.live, r.first, r.last, r.body?.o]);

test("after any run of changes the kept rows are the ones built from nothing, each in its place", () => {
  for (let seed = 1; seed <= 60; seed++) {
    const rnd = random(seed), pick = (n: number) => Math.floor(rnd() * n);
    const list = new ThreadRows();
    const open = new Set<string>(), seen = new Map(), bodies = new Map();
    let entries: any[] = [], first = 0, working: any = false, now = 1000, width = 600, typing: string | null = null, pending: any[] = [];
    const rowOf = new Map<any, any>();
    const entry = (e: any) => {
      const sig = e.k + (e.t ?? "") + (open.has("e" + e.i) ? "+" : "") + width, old = rowOf.get(e);
      if (typing === "e" + e.i) return { key: typing, kind: e.k, e, sig, full: old, typed: now };
      if (old?.sig === sig) return old;
      const row = { key: "e" + e.i, kind: e.k, e, sig, ps: e.ps };
      rowOf.set(e, row);
      return row;
    };
    const make = (i: number) => {
      const s = () => ["run", "ok", "ok", "err"][pick(4)];
      switch (pick(6)) {
        case 0: return { i, k: "user", t: "u" + pick(9) };
        case 1: return { i, k: "thinking", t: "x".repeat(pick(9)) };
        case 2: return { i, k: "assistant", t: ["", "yes", "long reply"][pick(3)], ps: pick(2) ? [1] : undefined };
        case 3: return { i, k: "tools", tools: [{ kind: "read", s: s() }] };
        default: return { i, k: "tools", tools: Array.from({ length: 1 + pick(3) }, () => ({ kind: ["search", "run", "edit"][pick(3)], s: s() })) };
      }
    };
    list.reset(entries, first, seen);
    for (let step = 0; step < 120; step++) {
      const change = pick(12);
      if (change < 4) {
        const e = make(first + entries.length);
        entries.push(e);
        list.segment(entries, first, e.i, seen);
      } else if (change < 6 && entries.length) {
        const at = Math.max(0, entries.length - 1 - pick(pick(3) ? 3 : entries.length));
        entries[at] = make(first + at);
        list.segment(entries, first, first + at, seen);
      } else if (change === 6) working = [true, false, ASKS][pick(3)];
      else if (change === 7) now += pick(1200);
      else if (change === 8) {
        const rows = rowsOf(list).filter((r: any) => ["chain", "tools", "tool"].includes(r.kind)), r = rows[pick(rows.length)];
        if (r) { toggle(open, r.key, r.expanded); list.again(r.key); }
      } else if (change === 9) {
        const r = rowsOf(list).find((r: any) => r.tool && r.expanded);
        if (r) { bodies.set(r.key, { o: "out" + step }); list.again(r.key); }
      } else if (change === 10) pending = pick(2) ? [{ key: "p" + step, kind: "pending", sig: "p" }] : [];
      else if (pick(6) === 0) width = 500 + pick(3);
      else if (pick(4) === 0) {
        entries = [...Array.from({ length: 3 }, (_, k) => make(first - 3 + k)), ...entries];
        first -= 3;
        list.reset(entries, first, seen);
      } else typing = typing ? null : entries.at(-1)?.k === "assistant" && entries.at(-1).t ? "e" + entries.at(-1).i : null;
      track(seen, list.hot, working, now);
      if (pick(4) === 0) continue;

      const head = first < 0 ? [{ key: "earlier", kind: "earlier", sig: "earlier" + first }] : [];
      const ctx = { open, seen, working, now, width, entry, body: (key: string) => bodies.get(key) };
      list.sync({ ...ctx, head, tail: pending, typing });
      const fresh = groupRows(segments(entries), ctx);
      const want = [...head, ...fresh.rows, ...pending];
      expect(shape(rowsOf(list))).toEqual(shape(want));
      expect(list.live).toBe(fresh.live);
      want.forEach((r: any, at: number) => {
        expect(list.indexOf(r.key)).toBe(at);
        const m = list.heights.get(r.key), fits = m?.sig === r.sig;
        expect(list.todo.has(r.key)).toBe(!fits);
        expect(list.sizes[at]).toBe(m?.h ?? 120);
        expect(list.show[at].key).toBe(r.key);
        if (fits) expect(list.show[at]).toMatchObject({ sig: r.sig, ...(r.typed && { typed: r.typed }) });
        else if (m) expect(list.show[at]).toBe(m.row);
      });
      expect([list.show.length, list.sizes.length, list.owner.size]).toEqual([want.length, want.length, want.length]);
      expect([...list.todo.keys()].every((key) => want.some((r) => r.key === key))).toBe(true);
      const foot = { key: "foot", sig: "foot" };
      const view = list.view(foot);
      const last = want.findLastIndex((r: any) => list.heights.has(r.key)) + 1;
      expect(view.show.map((r: any) => r.key)).toEqual([...want.slice(0, last).map((r) => r.key), ...(list.heights.has("foot") ? ["foot"] : [])]);
      expect(view.sizes.length).toBe(view.show.length);
      expect(view.settled).toBe(last === want.length && !list.todo.size);
      for (const r of [...list.todo.values()].slice(0, pick(5))) list.measured(r, 20 + pick(80));
      if (pick(3) === 0) list.measured(foot, 40);
    }
  }
});

test("one entry more, one reply typed or one group opened leaves the rest of a long thread alone", () => {
  const entries: any[] = Array.from({ length: 2000 }, (_, i) => i % 2 ? { i, k: "assistant", t: "reply" } : { i, k: "tools", tools: [{ kind: "run", s: "ok" }] });
  let built = 0;
  const rows = new Map();
  const entry = (e: any) => { built++; return rows.get(e) ?? rows.set(e, { key: "e" + e.i, kind: e.k, e, sig: e.t }).get(e); };
  const list = new ThreadRows(), open = new Set<string>(), seen = new Map();
  const sync = (typing: string | null = null) => {
    built = 0;
    list.sync({ open, seen, working: false, now: 5000, width: 600, head: [], tail: [], typing, entry, body: () => undefined });
    return built;
  };
  list.reset(entries, 0, seen);
  expect(sync()).toBe(1000);
  for (const r of rowsOf(list)) list.measured(r, 50);
  expect(sync()).toBe(0);
  entries.push({ i: 2000, k: "assistant", t: "new" });
  list.segment(entries, 0, 2000, seen);
  expect(sync()).toBe(1);
  expect(sync("e2000")).toBe(1);
  open.add("e4");
  list.again("e4");
  expect(sync()).toBe(1);
  expect(list.indexOf("e5")).toBe(6);
  expect([...list.todo.keys()]).toEqual(["e2000", "e4", "e4-tool-0"]);
});

test("a tick comes when a shown time changes, not before, and none while the agent waits or is idle", () => {
  const live = (e: any) => segments([{ i: 0, ...e }]);
  const run = (t0?: number) => live({ k: "tools", tools: [{ kind: "run", s: "run", t0 }] });
  expect(untilTick(run(1000), true, 1050)).toBe(950);
  expect(untilTick(run(1000), true, 13400)).toBe(600);
  expect(untilTick(live({ k: "thinking", t: "", t0: 1000 }), true, 2500)).toBe(500);
  expect(untilTick(run(), true, 5)).toBeNull();
  // The time shown is what the calls took, added up: the one before it counts.
  const after = live({ k: "tools", tools: [{ kind: "run", s: "ok", t0: 0, t1: 700 }, { kind: "run", s: "run", t0: 5000 }] });
  expect(untilTick(after, true, 5100)).toBe(200);
  expect(untilTick(run(1000), true, 200)).toBeGreaterThan(0);
  expect(untilTick(run(1000), ASKS, 1050)).toBeNull();
  expect(untilTick([...run(1000), { kind: "entry" }], false, 1050)).toBeNull();
});

test("a thread opens at its end: it shows once the rows that fill the pane are measured, before those above", () => {
  const entries = Array.from({ length: 60 }, (_, i) => ({ i, k: "user", t: "m" + i }));
  const list = new ThreadRows();
  list.reset(entries, 0, new Map());
  const sync = () => list.sync({ open: new Set(), seen: new Map(), working: false, now: 0, width: 600, head: [], tail: [], typing: null,
    entry: (e: any) => ({ key: "e" + e.i, kind: "user", e, sig: "" }), body: () => undefined });
  const foot = { key: "foot", sig: "foot" };
  sync();
  for (const r of [...list.todo.values()].slice(-30)) list.measured(r, 40);
  sync();
  expect(list.view(foot, 800)).toMatchObject({ settled: false, ready: true });
  sync();
  expect(list.view(foot, 1300)).toMatchObject({ settled: false, ready: false });
  for (const r of [...list.todo.values()].slice(-30)) list.measured(r, 40);
  sync();
  expect(list.view(foot, 9000)).toMatchObject({ settled: true, ready: true });
});

test("a group that earlier messages join under another key keeps what the person chose", () => {
  const think = (i: number) => ({ i, k: "thinking", t: "hm" }), read = (i: number) => ({ i, k: "tools", tools: [{ kind: "read", s: "ok" }] });
  const later = [read(5), think(6), { i: 7, k: "assistant", t: "ok" }, think(8)];
  const joined = (choice: string) => {
    const list = new ThreadRows(), open = new Set([choice, "e8"]), seen = new Map([["e6", 0]]);
    list.reset(later, 5, seen);
    list.prepend([{ i: 3, k: "user", t: "go" }, think(4), ...later], 3, seen, open);
    expect(list.segs.map((s: any) => s.key)).toEqual(["e3", "e4", "e7", "e8"]);
    expect([...seen]).toEqual([["e4", 0]]);
    return [...open].sort();
  };
  expect(joined("e6")).toEqual(["e4", "e8"]);
  expect(joined("e5")).toEqual(["e4", "e8"]);
  expect(joined("!e6")).toEqual(["!e4", "e8"]);
  const list = new ThreadRows(), open = new Set(["e6"]);
  list.reset([think(6)], 6, new Map());
  list.prepend([{ i: 5, k: "user", t: "go" }, think(6)], 5, new Map(), open);
  expect([...open]).toEqual(["e6"]);
});

test("a long reply is read from the message it answers, unless that takes the room", () => {
  const list = new ThreadRows();
  const at = (rows: [string, number][], room: number) => {
    list.show = rows.map(([kind]) => ({ kind }));
    list.sizes = rows.map(([, h]) => h);
    return list.turnAt(rows.length - 1, room);
  };
  expect(at([["assistant", 90], ["user", 60], ["assistant", 2000]], 300)).toBe(1);
  expect(at([["user", 60], ["chain", 44], ["assistant", 2000]], 300)).toBe(0);
  expect(at([["user", 700], ["assistant", 2000]], 300)).toBe(1);
  expect(at([["user", 60], ["tools", 280], ["assistant", 2000]], 300)).toBe(2);
  expect(at([["assistant", 2000]], 300)).toBe(0);
});
