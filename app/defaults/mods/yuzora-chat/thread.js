// The thread's rows, kept between draws: what changed is built, measured and placed again, and
// the rest is left as it is. show and sizes hold what the virtual list drew last, so they only
// change inside sync(), which the thread calls as it is drawn.
import { ASKS, FOLD, groupRows, isLive, nextTick, segments, summary } from "./groups.js";

// The room a row takes until it is measured.
const GUESS = 120;

const sameSeg = (a, b) => a.key === b.key && a.kind === b.kind && Boolean(a.tail) === Boolean(b.tail) &&
  (a.kind === "entry" ? a.e === b.e : a.parts.length === b.parts.length && a.parts.every((e, i) => e === b.parts[i]));

export class ThreadRows {
  constructor() {
    // By row key: {h, sig, row}, the height of what row shows.
    this.heights = new Map();
    this.segs = [];
    // The groups at work, or about to fold: all a clock or the agent's state can change.
    this.hot = new Set();
    this.clear();
  }

  clear() {
    this.head = { rows: [], at: 0 };
    this.tail = { rows: [], at: 0 };
    this.blocks = [];
    this.show = [];
    this.sizes = [];
    this.owner = new Map();
    this.todo = new Map();
    // Entries that change without a new entry: their diagrams finish drawing on their own.
    this.moving = new Set();
    this.dirty = new Set();
    this.fresh = new Set();
    this.footed = false;
    this.typed = null;
    this.live = false;
    this.cut = 0;
    this.stale = true;
  }

  // Older entries were put before the first. Those a group starts with may go on one that began
  // before them, under its key: what the person opened or closed goes along.
  prepend(entries, first, seen, open) {
    const old = this.segs;
    this.reset(entries, first, seen);
    for (const was of old) {
      const now = was.parts && this.segs.find((seg) => seg.parts?.includes(was.parts[0]));
      if (!now || now.key === was.key) break;
      for (const key of ["!", ""]) if (open.delete(key + was.key)) { open.delete("!" + now.key); open.add(key + now.key); }
      if (seen.has(was.key)) seen.set(now.key, seen.get(was.key));
      seen.delete(was.key);
    }
  }

  // Other entries altogether.
  reset(entries, first, seen) {
    this.segs = [];
    this.hot.clear();
    this.clear();
    this.segment(entries, first, -Infinity, seen);
  }

  // The entries from number i on changed. segments() starts over after an entry of its own (a
  // group never reaches across one), so only what follows the last one before i is grouped again.
  segment(entries, first, i, seen) {
    const { segs } = this;
    let keep = segs.length;
    while (keep && !(segs[keep - 1].kind === "entry" && segs[keep - 1].e.i < i)) keep--;
    const start = keep ? segs[keep - 1].e.i - first + 1 : 0;
    const next = segments(start ? entries.slice(start) : entries);
    let same = 0;
    while (same < next.length && keep + same < segs.length && sameSeg(segs[keep + same], next[same])) same++;
    this.cut = Math.min(this.cut, keep + same);
    for (const seg of segs.splice(keep + same)) this.hot.delete(seg);
    for (let k = same; k < next.length; k++) {
      const seg = next[k];
      segs.push(seg);
      if (seg.kind !== "entry" && (seg.tail || seen.has(seg.key) || summary(seg).running)) this.hot.add(seg);
    }
    this.stale = true;
  }

  // The row with this key was opened or closed, or what it shows arrived.
  again(key) {
    this.dirty.add(key);
    this.stale = true;
  }

  measured(row, h) {
    this.heights.set(row.key, { h, sig: row.sig, row });
    this.fresh.add(row.key);
    this.stale = true;
  }

  segOf(key) { return this.owner.get(key)?.seg ?? null; }

  // Where the row is, or the one that holds its entry now.
  indexOf(key) {
    const block = this.owner.get(key);
    if (block) return block.at + block.rows.findIndex((r) => r.key === key);
    return this.blocks.find(({ seg }) => (seg.parts ?? [seg.e]).some((e) => "e" + e.i === key))?.at ?? -1;
  }

  // Where to scroll to for the reply at `at`: the message it answers, if that and what is between
  // them take no more than `room`, else the reply.
  turnAt(at, room) {
    for (let k = at - 1, h = 0; k >= 0 && (h += this.sizes[k]) <= room; k--) if (this.show[k].kind === "user") return k;
    return at;
  }

  place(r, at) {
    const m = this.heights.get(r.key), fits = m?.sig === r.sig;
    // A reply being typed out is measured whole, and drawn in that height.
    if (!fits) this.todo.set(r.key, r.full ?? r);
    else {
      this.todo.delete(r.key);
      m.row = r;
      if (r.full) r.h = m.h;
    }
    // While a new version is measured, what was drawn last stands in for it.
    this.show[at] = fits || !m?.row ? r : m.row;
    this.sizes[at] = m?.h ?? GUESS;
  }

  leave(block) {
    for (const { key } of block.rows) {
      this.owner.delete(key);
      this.todo.delete(key);
    }
    this.moving.delete(block);
  }

  enter(block) {
    const { rows, at } = block;
    for (let j = 0; j < rows.length; j++) {
      this.owner.set(rows[j].key, block);
      this.place(rows[j], at + j);
    }
    if (rows[0]?.ps) this.moving.add(block);
  }

  // Other rows for a block that stays where it is.
  put(block, rows) {
    const grown = rows.length - block.rows.length;
    this.leave(block);
    if (grown) {
      const room = Array(rows.length).fill(null), end = block.at + block.rows.length;
      this.show = this.show.slice(0, block.at).concat(room, this.show.slice(end));
      this.sizes = this.sizes.slice(0, block.at).concat(room, this.sizes.slice(end));
      const from = block === this.head ? 0 : block === this.tail ? this.blocks.length : this.blocks.indexOf(block) + 1;
      for (let k = from; k < this.blocks.length; k++) this.blocks[k].at += grown;
      if (block !== this.tail) this.tail.at += grown;
    }
    block.rows = rows;
    this.enter(block);
  }

  build(block, ctx) {
    const { seg } = block;
    if (seg.kind === "entry") return [ctx.entry(seg.e)];
    const { rows, live } = groupRows([seg], ctx);
    block.state = this.stateOf(seg, ctx);
    block.live = live;
    return rows;
  }

  // What the clock and the agent's state say of a group: its rows change with nothing else.
  stateOf(seg, ctx) {
    const at = ctx.seen.get(seg.key);
    return (isLive(seg, ctx.working) && ctx.working) + (at === 0 || ctx.now - at < FOLD[seg.kind] ? "+" : "");
  }

  refresh(block, ctx) {
    if (!block?.seg) return;
    const rows = this.build(block, ctx);
    if (rows.length !== 1 || rows[0] !== block.rows[0]) this.put(block, rows);
  }

  // ctx: what groupRows takes, and head and tail (rows before and after the entries') and typing
  // (the key of the reply being typed out).
  sync(ctx) {
    if (this.footed) {
      this.show.pop();
      this.sizes.pop();
      this.footed = false;
    }
    if (this.width !== ctx.width) {
      this.clear();
      this.width = ctx.width;
    }
    this.stale = false;
    const same = (a, b) => a.length === b.length && a.every((r, i) => r.key === b[i].key && r.sig === b[i].sig);
    if (!same(this.head.rows, ctx.head)) this.put(this.head, ctx.head);
    if (this.cut < Math.max(this.blocks.length, this.segs.length)) this.extend(ctx);
    if (!same(this.tail.rows, ctx.tail)) this.put(this.tail, ctx.tail);
    this.cut = this.segs.length;
    for (const key of this.dirty) this.refresh(this.owner.get(key), ctx);
    for (const key of this.fresh) {
      const block = this.owner.get(key), j = block?.rows.findIndex((r) => r.key === key);
      if (block) this.place(block.rows[j], block.at + j);
    }
    this.dirty.clear();
    this.fresh.clear();
    for (const key of new Set([this.typed, ctx.typing])) this.refresh(this.owner.get(key), ctx);
    this.typed = ctx.typing;
    for (const block of [...this.moving]) this.refresh(block, ctx);
    this.live = false;
    for (const seg of this.hot) {
      const block = this.owner.get(seg.key);
      if (block.state !== this.stateOf(seg, ctx)) this.refresh(block, ctx);
      this.live ||= block.live;
      if (!seg.tail && !summary(seg).running && !ctx.seen.has(seg.key)) this.hot.delete(seg);
    }
  }

  // The blocks from the first segment that changed on.
  extend(ctx) {
    const old = this.blocks.splice(this.cut);
    this.leave(this.tail);
    for (const block of old) this.leave(block);
    let at = old[0]?.at ?? this.tail.at;
    this.show.length = this.sizes.length = at;
    for (let k = this.cut; k < this.segs.length; k++) {
      const block = { seg: this.segs[k], rows: [], at, state: "", live: false };
      block.rows = this.build(block, ctx);
      this.blocks.push(block);
      this.enter(block);
      at += block.rows.length;
    }
    this.tail = { rows: ctx.tail, at };
    this.enter(this.tail);
  }

  // What the list draws: up to the last measured row (those after it wait a frame), then foot.
  // Earlier ones not measured yet (a page just loaded above) take a guess, so the rows below keep
  // their places. ready: the rows at the end that fill `room` are measured, so it can show.
  view(foot, room = Infinity) {
    const { heights, show, sizes } = this;
    let count = show.length;
    while (count && !heights.has(show[count - 1].key)) count--;
    const settled = count === show.length && !this.todo.size, m = heights.get(foot.key);
    if (count === show.length) {
      let ready = settled;
      if (!ready) {
        let h = 0, i = count;
        while (i && h < room && heights.has(show[i - 1].key)) h += sizes[--i];
        ready = h >= room;
      }
      if (m) {
        show.push(foot);
        sizes.push(m.h);
        this.footed = true;
      }
      return { show, sizes, settled, ready };
    }
    return { show: show.slice(0, count).concat(m ? foot : []), sizes: sizes.slice(0, count).concat(m ? m.h : []), settled, ready: false };
  }
}

// How long until the time a working group shows reads differently, or null while none shows. One
// group's clock serves for all: every change draws the thread.
export function untilTick(segs, working, now) {
  if (working === ASKS) return null;
  for (const seg of segs) {
    const ms = isLive(seg, working) ? nextTick(seg, now) : null;
    if (ms !== null) return ms;
  }
  return null;
}
