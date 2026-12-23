// The thread's groups: which entries belong together, when a group is open, and the rows it
// takes. No GPUI and no clock in here: main.js passes the time, and keeps segments() until the
// entries change.

// How long a chain stays open once it is over.
export const FOLD = 900;

const LOOKUP = new Set(["search", "read", "web"]);
// A call that only ran the ones listed after it says nothing they don't, unless it failed.
const listed = (x) => !x.wraps || x.s === "err";
const lookup = (e) => e.k === "tools" && e.tools.every((x) => LOOKUP.has(x.kind) || !listed(x));
const blank = (e) => e.k === "tools" ? !e.tools.some(listed)
  : e.k === "assistant" && !e.t?.trim() && !e.images?.length && !e.previews?.length;

// Consecutive thoughts, with the searches and reads among and after them, are one chain: a lookup
// joins the chain as it starts, so nothing folds or moves when the next thought comes.
export function segments(entries) {
  const out = [];
  let chain = null;
  for (const e of entries) {
    if (blank(e)) continue;
    if (e.k === "thinking") {
      if (!chain) out.push(chain = { kind: "chain", key: "e" + e.i, parts: [] });
      chain.parts.push(e);
    } else if (chain && lookup(e)) chain.parts.push(e);
    else {
      chain = null;
      out.push(e.k === "tools" ? { kind: "tools", key: "e" + e.i, parts: [e] } : { kind: "entry", key: "e" + e.i, e });
    }
  }
  if (out.length) out.at(-1).tail = true;
  return out;
}

// What a group says of itself.
export function summary(seg) {
  if (seg.sum) return seg.sum;
  const all = seg.parts.flatMap((e) => e.k === "tools" ? e.tools : []), calls = all.filter(listed);
  const some = (s) => calls.filter((x) => x.s === s).length;
  return seg.sum = {
    calls,
    t0: (seg.kind === "chain" ? seg.parts[0] : all[0])?.t0 ?? null,
    // running keeps the group live, busy is what it shows.
    running: all.some((x) => x.s === "run"),
    busy: some("run"),
    failed: some("err"),
    declined: calls.filter(declined).length,
  };
}

const busyIn = (calls) => calls.some((x) => x.s === "run");
const declined = (x) => x.s === "off" && x.result === "Declined";

// How long a group has taken, up to `now` while it works, or null where the transcript doesn't say:
// a chain from its start to its end, a group of tools while any of its calls ran. The time a
// person took to answer or to decline is no tool's.
export function took(seg, now) {
  let ms;
  if (seg.kind === "chain") ms = (now ?? Math.max(...seg.parts.flatMap((e) => e.k === "tools" ? e.tools : [e]).map((x) => x.t1))) - (summary(seg).t0 ?? NaN);
  else {
    const timed = summary(seg).calls.filter((x) => x.kind !== "ask" && !declined(x));
    // Calls that ran at once count once.
    let end = -Infinity;
    ms = timed.length ? 0 : NaN;
    for (const [from, to] of timed.map((x) => [x.t0 ?? NaN, x.s === "run" ? now : x.t1 ?? NaN]).sort((a, b) => a[0] - b[0])) {
      ms += Math.max(0, to - Math.max(from, end));
      end = Math.max(end, to);
    }
    // The transcript wrote the calls and what came of them at once: it doesn't say.
    if (ms === 0 && !busyIn(timed)) ms = NaN;
  }
  return Number.isFinite(ms) ? Math.max(0, ms) : null;
}

// How long until a time in a group at work reads differently, or null while none goes on.
export function nextTick(seg, now) {
  const { calls, busy } = summary(seg);
  if (seg.kind !== "chain" && !busy) return null;
  const ms = took(seg, now) ?? now - calls.find((x) => x.s === "run" && x.t0 != null)?.t0;
  return Number.isFinite(ms) ? 1000 - Math.max(0, ms) % 1000 : null;
}

// working: whether the agent works; ASKS while it waits for the person. Between two calls of a turn
// the group stays live, though it shows no work then.
export const ASKS = "asks";
export const isLive = (seg, working) => seg.kind !== "entry" && Boolean(working) && (Boolean(seg.tail) || summary(seg).running);

// seen: a Map of the chains that were live while the chat watched: 0 while live, then when it
// ended. One already over when it first shows is never in it, and starts folded. Call it after
// each change; the answer is how long until a chain folds, or null. Tools never open by themselves.
export function track(seen, segs, working, now) {
  let next = null;
  for (const seg of segs) {
    if (seg.kind !== "chain") continue;
    if (isLive(seg, working)) { seen.set(seg.key, 0); continue; }
    let at = seen.get(seg.key);
    if (at === undefined) continue;
    if (at === 0) seen.set(seg.key, at = now);
    const left = at + FOLD - now;
    if (left > 0) next = Math.min(next ?? left, left);
    else seen.delete(seg.key);
  }
  return next;
}

// open holds the person's own choices: "key" opened, "!key" closed. They win over the automatic ones.
export const shows = (open, key, auto) => open.has(key) || (auto && !open.has("!" + key));

// A call opened or closed keeps its group open, until the group itself is closed.
const touched = (open, seg) => open.size > 0 && seg.parts.some((e) => e.k === "tools" && e.tools.some((_x, n) => {
  const key = "e" + e.i + "-tool-" + n;
  return open.has(key) || open.has("!" + key);
}));

export function toggle(open, key, expanded) {
  open.delete(expanded ? key : "!" + key);
  open.add(expanded ? "!" + key : key);
}

const WAITS = "Waiting for you";
export const count = (n, word) => n + " " + word + (n === 1 ? "" : "s");

export function chainLabel(seg, live, asks) {
  if (live) return asks ? WAITS : "Thinking";
  const ms = took(seg);
  return ms === null ? "Thought" : "Thought for " + clock(Math.max(1000, ms));
}

// The call a folded group is at: the last one that runs.
export const current = (seg) => summary(seg).calls.findLast((x) => x.s === "run");

export function toolsLabel(seg, live, asks) {
  if (live) return asks ? WAITS : "Working";
  const { calls, failed, declined } = summary(seg);
  return "Used " + count(calls.length, "tool") + (failed ? ", " + failed + " failed" : "") + (declined ? ", " + declined + " declined" : "");
}

// "Editing", "Edited", or "Edit" for a call that never got to its end.
const plain = (word) => ({ Running: "Run", Using: "Use" })[word] ?? word.replace(/ing$/, "");
export const verb = (x, live, asks) => asks && x.kind !== "ask" ? WAITS : (live ? x.run : x.s === "ok" || x.s === "err" ? x.done : x.run?.replace(/^\w+/, plain)) || x.name;

// "7s", "1m 5s".
export function clock(ms) {
  const s = Math.round(ms / 1000);
  return s < 60 ? s + "s" : Math.floor(s / 60) + "m " + s % 60 + "s";
}
export const spent = (ms) => ms < 59950 ? (ms / 1000).toFixed(1) + "s" : clock(ms);
// While it runs: whole seconds, since each change draws the thread again.
export const elapsed = (ms) => clock(Math.floor(Math.max(0, ms) / 1000) * 1000);

// ctx: { open, seen, working, now, width, entry(e) -> row, body(key, tool) -> what the tool op gave }
// Answers { rows, live }: live says a group already shows the agent at work.
export function groupRows(segs, ctx) {
  const rows = [], asks = ctx.working === ASKS;
  let busy = false;
  for (const seg of segs) {
    if (seg.kind === "entry") { rows.push(ctx.entry(seg.e)); continue; }
    const chain = seg.kind === "chain", held = isLive(seg, ctx.working), live = held && (chain || summary(seg).busy > 0);
    const at = ctx.seen.get(seg.key);
    const expanded = shows(ctx.open, seg.key, chain && (held || at === 0 || ctx.now - at < FOLD) || touched(ctx.open, seg));
    busy ||= live;
    rows.push({ key: seg.key, kind: seg.kind, seg, live, asks: live && asks, expanded, sig: seg.kind + ":" + expanded + "|" + ctx.width });
    if (!expanded) continue;
    // A chain that opened by itself shows its thoughts, and what was looked up once the person opens it.
    const calls = !chain || ctx.open.has(seg.key) || touched(ctx.open, seg), steps = [];
    for (const e of seg.parts) {
      if (e.k === "thinking") steps.push({ key: "e" + e.i + "-thought", e });
      else if (calls) e.tools.forEach((tool, n) => { if (listed(tool)) steps.push({ key: "e" + e.i + "-tool-" + n, tool, i: e.i, n }); });
    }
    steps.forEach((step, n) => {
      const first = n === 0, last = n === steps.length - 1;
      const row = { ...step, kind: chain ? "step" : "tool", first, last, expanded: false, live: live && last && !asks };
      let sig = (step.e ? "t" + (step.e.t?.length ?? 0) : "c") + first + last;
      if (step.tool) {
        row.live = live && step.tool.s === "run";
        row.asks = row.live && asks;
        if (row.expanded = ctx.open.has(step.key)) {
          row.body = ctx.body(step.key, step.tool);
          const b = row.body;
          sig += ":" + (b ? [b.error, b.d?.length, b.o?.length, b.images?.length].join(",") : "wait");
        }
      }
      row.sig = row.kind + sig + "|" + ctx.width;
      rows.push(row);
    });
  }
  return { rows, live: busy };
}
