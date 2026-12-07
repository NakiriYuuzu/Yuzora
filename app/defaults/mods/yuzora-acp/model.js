// What the ACP view draws, worked out from the transcript (yuzora:acp) with no
// host calls, so the bun tests run it as it is (scripts/yuzora-acp.test.ts).

/** The composer's text without the line break Enter just put at the cursor
 *  (a UTF-16 offset, as the textarea gives it). */
export function unbreak(value, cursor) {
  const at = Math.min(Math.max(cursor, 0), value.length);
  return at > 0 && value[at - 1] === "\n" ? value.slice(0, at - 1) + value.slice(at) : value;
}

/** What Enter sends: that text trimmed; "" when there is nothing to send. */
export function draft(value, cursor) {
  return unbreak(value, cursor).trim();
}

// Code colors by theme color name, as the Markdown preview's (yuzora-markdown/doc-pane.js).
const SYNTAX = {
  keyword: "ansi5",
  function: "ansi12", "function.method": "ansi12", link: "ansi12",
  "function.builtin": "ansi6", operator: "ansi6", "string.escape": "ansi6",
  type: "ansi11", "type.builtin": "ansi11", constructor: "ansi11",
  string: "ansi2", number: "ansi3", boolean: "ansi3", constant: "ansi3",
  comment: "dim", property: "ansi1", tag: "ansi1", heading: "ansi1",
};

/** The theme's colors for code blocks (`syntax` of Markdown). */
export function syntax(th) {
  return Object.fromEntries(Object.entries(SYNTAX).filter(([, color]) => th[color]).map(([name, color]) => [name, th[color]]));
}

/** The rows of the stream, in order: one per entry, then what the session is
 *  doing, then an empty row the view scrolls to when it follows the end. */
export function rows(t) {
  const out = (t?.entries ?? []).map((entry, index) => ({ kind: "entry", entry, index }));
  const phase = t?.phase?.type ?? "starting";
  const last = t?.entries?.at(-1);
  if (phase === "starting") out.push({ kind: "starting" });
  // Working with nothing streaming at the end: a line that says so.
  else if (phase === "working" && !t.permission && !(last && (last.type === "agent" || last.type === "thought"))) out.push({ kind: "working" });
  out.push({ kind: "end" });
  return out;
}

/** True while something on screen moves: a thought streaming in, or the
 *  starting / working line. */
export function moving(t) {
  const phase = t?.phase?.type ?? "starting";
  if (phase === "starting") return true;
  if (phase !== "working" || t.permission) return false;
  return t.entries.at(-1)?.type !== "agent";
}

/** The thought at `index` is the one streaming in now. */
export function thinking(t, index) {
  return t?.phase?.type === "working" && !t.permission && index === t.entries.length - 1;
}

/** `a` and `b` (#rrggbb) mixed, `share` of `a`; `a` when either is not #rrggbb. */
export function mix(a, b, share) {
  const rgb = (c) => (/^#[0-9a-f]{6}$/i.test(c ?? "") ? [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)) : null);
  const [x, y] = [rgb(a), rgb(b)];
  if (!x || !y) return a;
  return "#" + x.map((v, i) => Math.round(v * share + y[i] * (1 - share)).toString(16).padStart(2, "0")).join("");
}

/** Text with a light band sweeping across it, frame `tick`: runs of
 *  [text, color], from `dim` to `bright` at the band. */
export function shimmer(text, tick, dim, bright) {
  const chars = [...text];
  const span = chars.length + 8;
  const at = (tick % span) - 4;
  const runs = [];
  chars.forEach((ch, i) => {
    const near = Math.max(0, 1 - Math.abs(i - at) / 4);
    const color = mix(bright, dim, Math.round(near * 4) / 4);
    const last = runs.at(-1);
    if (last && last[1] === color) last[0] += ch;
    else runs.push([ch, color]);
  });
  return runs;
}

const lines = (s) => (s === "" ? [] : s.replace(/\n$/, "").split("\n"));

/** A diff as lines: {kind: "del" | "add" | "same", text}, and {kind: "gap",
 *  count} for unchanged lines away from any change (`context` kept on each
 *  side). `old` null: a new file. Past `limit` lines a side, every old line
 *  goes and every new one comes. */
export function diffLines(old, next, context = 3, limit = 400) {
  const a = old == null ? [] : lines(old);
  const b = lines(next ?? "");
  if (a.length > limit || b.length > limit) {
    return [...a.map((text) => ({ kind: "del", text })), ...b.map((text) => ({ kind: "add", text }))];
  }
  // Longest common subsequence, from the end.
  const n = a.length, m = b.length;
  const len = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) len[i][j] = a[i] === b[j] ? len[i + 1][j + 1] + 1 : Math.max(len[i + 1][j], len[i][j + 1]);
  const all = [];
  let i = 0, j = 0;
  while (i < n || j < m) {
    if (i < n && j < m && a[i] === b[j]) { all.push({ kind: "same", text: a[i] }); i++; j++; }
    else if (i < n && (j === m || len[i + 1][j] >= len[i][j + 1])) all.push({ kind: "del", text: a[i++] });
    else all.push({ kind: "add", text: b[j++] });
  }
  const near = all.map((_, k) => all.slice(Math.max(0, k - context), k + context + 1).some((l) => l.kind !== "same"));
  const out = [];
  all.forEach((l, k) => {
    if (l.kind !== "same" || near[k]) return out.push(l);
    const last = out.at(-1);
    if (last?.kind === "gap") last.count++;
    else out.push({ kind: "gap", count: 1 });
  });
  return out;
}

/** The icon file (in the mod's icons/) for a tool kind. */
export function kindIcon(kind) {
  return { read: "file", edit: "pencil", delete: "trash", move: "move", search: "search", execute: "terminal", think: "bulb", fetch: "globe" }[kind] ?? "tool";
}

/** `path` from `cwd` when it is in it, else as it is. */
export function rel(path, cwd) {
  const dir = (cwd ?? "").replace(/[/\\]+$/, "");
  return dir && (path ?? "").startsWith(dir + "/") ? path.slice(dir.length + 1) : path ?? "";
}

/** A path's last name. */
export function base(path) {
  return (path ?? "").replace(/[/\\]+$/, "").split(/[/\\]/).pop() || path || "";
}

/** The plan's progress. */
export function progress(items) {
  return { done: items.filter((i) => i.status === "completed").length, all: items.length };
}
