// What is typed in an agent's own input box, read from the app's view of its terminal
// (terminalRows): the rows of the box around the cursor. The cursor tells typed text from
// a hint the agent draws in the box (Claude Code's `Try "…"` or the prompt it suggests,
// Codex's "Ask Codex to do anything"): with nothing typed it sits where the text starts.
import { run, terminals, terminalRows } from "herdr";

/** What starts an agent's input line: Claude Code's "❯", agy's ">", Codex's "›". pi draws none. */
const MARKS = ["❯", ">", "›"];
/** A rule across the screen, plain or with a label in it: pi's "── ⠦ Working ───" while it works,
 *  "─── ↑ 2 more ───" over a box taller than it shows. */
const RULE = /^\s*[─━▔]{10,}|^\s*[─━▔]{2,}.*[─━▔]{10,}\s*$/;
/** How far from the cursor the box may reach, in rows. */
const REACH = 40;

/** What an agent writes in its input for something pasted: Claude Code's [Image #1] and
 *  [Pasted text #1 +20 lines], Codex's [image …] and [Pasted Content …], pi's [paste #1 …]. */
const ATTACHMENT = /\[(?:Image #\d+|image\b[^\]\n]*|Pasted text #\d+[^\]\n]*|Pasted Content[^\]\n]*|paste #\d+[^\]\n]*)\]/g;

/** A draft's text in order: {text} and {attachment} (what the brackets hold). */
export function pieces(text) {
  const s = String(text ?? "");
  const out = [];
  let at = 0;
  for (const m of s.matchAll(ATTACHMENT)) {
    if (m.index > at) out.push({ text: s.slice(at, m.index) });
    out.push({ attachment: m[0].slice(1, -1) });
    at = m.index + m[0].length;
  }
  if (at < s.length) out.push({ text: s.slice(at) });
  return out;
}

export function hasAttachment(text) {
  return attachments(text) > 0;
}

export function attachments(text) {
  return pieces(text).filter((p) => p.attachment).length;
}

// A row's cells and the column each starts at (a wide one takes two; their spacers aren't listed).
function cellsOf(row) {
  const out = [];
  let col = 0;
  for (const c of row?.cells ?? []) {
    const w = c.wide ? 2 : 1;
    // Claude Code draws a no-break space after its mark.
    out.push({ t: !c.text || c.text === "\u00a0" ? " " : c.text, col, w });
    col += w;
  }
  return out;
}

const textFrom = (cells, col) => cells.filter((c) => c.col >= col).map((c) => c.t).join("").replace(/\s+$/, "");
const isWide = (ch) => /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe4f\uff00-\uff60\uffe0-\uffe6]/.test(ch ?? "");
const span = (s) => [...s].reduce((n, ch) => n + (isWide(ch) ? 2 : 1), 0);

/**
 * The draft in an input box, from rows of a screen and the cursor in them ({row, col}, row an
 * index into rows): {text} ("" when nothing is typed), with atEnd when the cursor is past the
 * text on its last row, or null when the cursor isn't in an input box (a menu or a panel has the
 * screen). A box taller than it shows says so on its rules ("↑ 4 more" in Claude Code and pi):
 * then {text, partial: true}, what shows, "…" for the rest.
 */
export function draftIn(rows, cur) {
  const cells = rows.map(cellsOf);
  const str = (i) => cells[i].map((c) => c.t).join("");
  const rule = (i) => i >= 0 && i < rows.length && RULE.test(str(i));
  const blank = (i) => !str(i).trim();
  const marked = (i) => MARKS.some((m) => str(i).startsWith(m + " ") || str(i).trimEnd() === m);
  if (!rows[cur.row] || rule(cur.row)) return null;
  // Its first row: the one under a rule (agy, Claude Code, pi), or the one a mark starts (Codex).
  let top = -1;
  for (let i = cur.row; i >= 0 && cur.row - i <= REACH; i--) {
    if (rule(i)) { top = i + 1; break; }
    if (marked(i)) { top = i; break; }
  }
  if (top < 0) return null;
  const ruled = rule(top - 1);
  // Its last row: the one over the rule under it, else the last before an empty row (Codex).
  let bottom = -1;
  for (let i = cur.row; i < rows.length && i - cur.row <= REACH; i++) {
    if (rule(i)) { bottom = i - 1; break; }
    if (!ruled && i > cur.row && blank(i)) { bottom = i - 1; break; }
  }
  if (bottom < 0) {
    if (ruled) return null;
    bottom = Math.min(rows.length - 1, cur.row + REACH);
  }
  // Where text starts: after the mark and its space, else at the box's least indent.
  let start = Infinity;
  if (marked(top)) start = cells[top][0].col + cells[top][0].w + 1;
  else for (let i = top; i <= bottom; i++) {
    const c = cells[i].find((x) => x.t !== " ");
    if (c) start = Math.min(start, c.col);
  }
  if (!Number.isFinite(start)) start = 0;
  const more = (i) => rule(i) && /[↑↓]\s*\d+\s*more/.test(str(i));
  const above = more(top - 1), below = more(bottom + 1);
  // Nothing typed: the cursor is where the text starts, and what is drawn after it is a hint.
  if (!above && cur.row === top && cur.col <= start) return { text: "" };
  // A rule's width in columns: its label may hold wide characters.
  const edge = (i) => cells[i].filter((c) => c.t !== " ").reduce((m, c) => Math.max(m, c.col + c.w), 0);
  const width = ruled ? edge(top - 1) : Math.max(0, ...cells.map((c) => (c.length ? c[c.length - 1].col + 1 : 0)));
  // How far text reaches: Claude Code leaves the last two columns of the box free.
  const reach = width - 2;
  const lines = [];
  for (let i = top; i <= bottom; i++) lines.push(textFrom(cells[i], start));
  while (lines.length > 1 && !lines[lines.length - 1].trim()) lines.pop();
  // A row the terminal wrapped joins the next as it is. One the agent wrapped (the next row's
  // first word wouldn't have fit after it) joins with the space the wrap took, none between wide
  // characters or in a word cut at the edge. Else the person started a new line.
  let text = lines[0];
  for (let k = 1; k < lines.length; k++) {
    const i = top + k - 1;
    const prev = lines[k - 1], next = lines[k];
    let sep = "\n";
    if (rows[i]?.wrapped) sep = "";
    else if (prev.trim() && next.trim()) {
      const end = cells[i].filter((c) => c.t !== " ").reduce((m, c) => Math.max(m, c.col + c.w), 0);
      const word = next.trimStart().split(/\s/)[0] ?? "";
      if (end >= reach) sep = "";
      else if (end + 1 + span(word) > reach) sep = isWide(prev.slice(-1)) || isWide(next.trimStart()[0]) ? "" : " ";
    }
    text += sep + next;
  }
  text = text.replace(/\s+$/, "");
  if (above || below) return { text: (above ? "…\n" : "") + text + (below ? "\n…" : ""), partial: true };
  const last = top + lines.length - 1;
  return { text, atEnd: cur.row > last || (cur.row === last && cur.col >= edge(last)) };
}

const sleep = (cx, ms) => new Promise((resolve) => cx.timer.after(ms, () => resolve()));

// The terminal's cursor: a selection made at it, and the person's own put back after.
async function cursorOf(terminal, cx) {
  const find = () => terminals().find((x) => x.address === terminal);
  if (!find()) return null;
  const before = find().selection ?? null;
  const same = (a, b) => a.start.row === b.start.row && a.start.col === b.start.col && a.end.row === b.end.row && a.end.col === b.end.col;
  try {
    run("terminal.select", { terminal, at: "cursor" });
  } catch {
    return null;
  }
  let sel = null;
  for (let i = 0; i < 10 && !sel; i++) {
    const s = find()?.selection;
    if (s && (!before || !same(s, before) || i >= 3)) sel = s;
    else await sleep(cx, 16);
  }
  try {
    if (before) run("terminal.select", { terminal, at: before.start, to: before.end });
    else run("terminal.clear_selection", { terminal });
  } catch {}
  return sel ? { row: sel.end.row, col: sel.end.col } : null;
}

/** The draft in terminal's input box ({text}), or null when it can't be told (no view of the
 *  terminal, or no input box on its screen). */
export async function readDraft(terminal, cx) {
  const cur = await cursorOf(terminal, cx);
  if (!cur) return null;
  const from = Math.max(0, cur.row - REACH);
  let got = null;
  try { got = terminalRows(terminal, from, 2 * REACH + 1); } catch {}
  if (!got?.rows?.length) return null;
  return draftIn(got.rows, { row: cur.row - from, col: cur.col });
}

/** Keys (keys.json names) that empty an input box holding text: to the end of its line, then
 *  Backspace over every character (more is harmless). Not Ctrl+C or Esc: an agent at work
 *  stops on those. */
export function clearKeys(text) {
  const s = String(text ?? "");
  return ["ctrl-e", ...Array([...s].length + s.split("\n").length + 2).fill("backspace")];
}
