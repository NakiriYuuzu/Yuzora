// A new reply is typed out, as KokonutUI's ai-chat streams one: a few words every TICK ms at
// its pace first, then faster, so a long reply is done within MAX_MS. How far it is depends
// on the time alone, so a frame that comes late skips a step rather than slowing the whole.
//
// Where it may stop: after a word (two CJK characters) that leaves no code, emphasis or link
// open; inside a code fence at a line's end, with the fence closed after it; in a table a row
// at a time, its header and first row together. A line's marker (#, -, 1., >) goes with its
// first word. So what is shown is markdown already in its final shape, only shorter.

export const TICK = 90;
export const MAX_MS = 3500;
// Units a second at KokonutUI's pace (2–5 words every 45–95 ms), for how long, and how fast
// it then speeds up: a reply of 2000 words takes ~3.2 s instead of 40.
const PACE = 50;
const STEADY = 1.2;
const RAMP = 0.45;
// A line of code and a table row read as about this many words.
const LINE_UNITS = 4;

/** Units shown ms after a reply started. */
export function unitsAt(ms) {
  const t = ms / 1000;
  return t <= STEADY ? PACE * t : PACE * STEADY + PACE * RAMP * (Math.exp((t - STEADY) / RAMP) - 1);
}

const FENCE = /^ {0,3}(`{3,}|~{3,})/;
/** The line under a table's header. */
export const RULE = /^ {0,3}\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;
const MARK = /^(#{1,6}|[-*+]|\d+[.)]|>+)$/;
// By code, not by regex: asked for every character of a reply.
const isCjk = (c) => c >= 0x2e80 && (c <= 0x9fff || (c >= 0xac00 && c <= 0xd7af) || (c >= 0xf900 && c <= 0xfaff) || (c >= 0xff00 && c <= 0xffef));
const isSpace = (c) => c <= 32 || (c >= 0xa0 && (c === 0xa0 || c === 0x3000 || c === 0xfeff || c === 0x1680 || (c >= 0x2000 && c <= 0x200a) || c === 0x2028 || c === 0x2029 || c === 0x202f || c === 0x205f));

/** Where one piece of markdown may stop: [{o, u, close}], in order; the last is its end. */
export function stopsOf(md) {
  const out = [];
  let u = 0;
  let at = 0;
  let fence = null;
  let table = false;
  const lines = md.split("\n");
  for (let n = 0; n < lines.length; n++) {
    const line = lines[n];
    const end = at + line.length;
    const start = at;
    at = end + 1;
    if (fence) {
      if (new RegExp("^ {0,3}" + fence[0] + "{" + fence.length + ",}\\s*$").test(line)) {
        fence = null;
        out.push({ o: end, u, close: "" });
      } else {
        u += LINE_UNITS;
        out.push({ o: end, u, close: "\n" + fence });
      }
      continue;
    }
    const f = FENCE.exec(line);
    if (f) {
      fence = f[1];
      continue;
    }
    if (table) {
      if (line.trim() && line.includes("|")) {
        u += LINE_UNITS;
        out.push({ o: end, u, close: "" });
        continue;
      }
      table = false;
    }
    if (line.includes("|") && n + 1 < lines.length && lines[n + 1].includes("|") && RULE.test(lines[n + 1])) {
      // Its header and rule come with the first row (the table branch, next line).
      table = true;
      n++;
      at += lines[n].length + 1;
      continue;
    }
    let ticks = 0, strong = 0, strike = 0, square = 0, url = false, skip = false;
    let first = true;
    let tokenAt = -1;
    let pair = 0;
    for (let i = 0; i < line.length; i++) {
      const c = line[i];
      const next = line[i + 1];
      if (skip) skip = false;
      else if (c === "`") ticks++;
      else if (c === "*" && next === "*") { strong++; skip = true; }
      else if (c === "~" && next === "~") { strike++; skip = true; }
      else if (c === "[") square++;
      else if (c === "]") { if (square) square--; if (next === "(") url = true; }
      else if (c === ")" && url) url = false;
      const code = line.charCodeAt(i), after = line.charCodeAt(i + 1);
      if (isSpace(code)) {
        pair = 0;
        continue;
      }
      if (tokenAt < 0) tokenAt = i;
      let stop;
      if (isCjk(code)) {
        pair++;
        stop = pair === 2 || next === undefined || !isCjk(after);
        if (stop) pair = 0;
      } else {
        pair = 0;
        stop = next === undefined || isSpace(after) || isCjk(after);
      }
      if (!stop) continue;
      const token = line.slice(tokenAt, i + 1);
      tokenAt = -1;
      if (first) {
        first = false;
        if (MARK.test(token)) continue;
      }
      if (ticks % 2 || strong % 2 || strike % 2 || square || url) continue;
      u += 1;
      out.push({ o: start + i + 1, u, close: "" });
    }
  }
  if (!out.length || out.at(-1).o < md.length || out.at(-1).close) out.push({ o: md.length, u: u + 1, close: "" });
  return out;
}

/** Where a reply in these pieces may stop, its units counted throughout. */
export function revealStops(ps) {
  const stops = [];
  let base = 0;
  ps.forEach((p, k) => {
    for (const s of stopsOf(p)) stops.push({ p: k, o: s.o, u: base + s.u, close: s.close });
    base = stops.at(-1).u;
  });
  return stops;
}

/** The last stop within u units, else the first. */
export function stopAt(stops, u) {
  let lo = 0, hi = stops.length - 1, found = 0;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (stops[mid].u <= u) { found = mid; lo = mid + 1; } else hi = mid - 1;
  }
  return found;
}

/** What a stop shows: the pieces before it whole, its own up to it. */
export function shownAt(ps, stop) {
  return [...ps.slice(0, stop.p), ps[stop.p].slice(0, stop.o) + stop.close];
}
