// How text is cut up to be drawn: Mermaid blocks become diagrams (parts), and what is long becomes
// pieces a TextView lays out at once (markdownPieces, htmlPieces).
import { RULE } from "./reveal.js";

// A fence line: up to three spaces, three or more backticks or tildes, then its info string
// (a backtick fence's info has no backtick).
const FENCE = /^ {0,3}(`{3,}|~{3,})(.*)$/;

const lineEnd = (text, at) => {
  const n = text.indexOf("\n", at);
  return n < 0 ? text.length : n;
};

/** Splits Markdown into [{md}] and [{mermaid}] parts. Only a closed ```mermaid fence is a diagram;
 *  fences read as CommonMark reads them, so one inside another code block is that block's text. */
export function parts(text) {
  const out = [];
  const keep = (md) => { if (md.trim()) out.push({ md }); };
  let at = 0;
  for (let pos = 0; pos < text.length; ) {
    const eol = lineEnd(text, pos);
    const m = FENCE.exec(text.slice(pos, eol));
    if (!m || (m[1][0] === "`" && m[2].includes("`"))) {
      pos = eol + 1;
      continue;
    }
    // It closes on a line of the same character, at least as many, and nothing else but blanks.
    const closing = new RegExp("^ {0,3}" + m[1][0] + "{" + m[1].length + ",}[ \\t]*$");
    let c = eol + 1;
    while (c < text.length && !closing.test(text.slice(c, lineEnd(text, c)))) c = lineEnd(text, c) + 1;
    if (c >= text.length) break; // never closed: the rest of the reply is its text
    const end = lineEnd(text, c);
    if (m[2].trim() === "mermaid" && c > eol + 1) {
      keep(text.slice(at, pos));
      out.push({ mermaid: text.slice(eol + 1, c - 1) });
      at = end;
    }
    pos = end + 1;
  }
  keep(text.slice(at));
  return out;
}

// A TextView parses at most 4 KiB before its first layout and the rest on another thread, so a
// longer text is first measured short and the rows under it overlap it: none longer is drawn.
export const PIECE = 3500;

// The cutting runs while a frame is drawn, which has little time for script: over the text go the
// engine's own string functions, not a loop here.

/** UTF-8 length of s. */
export function bytes(s) {
  if (!/[^\x00-\x7f]/.test(s)) return s.length;
  const wide = s.replace(/[\x00-\x7f]+/g, "");
  // Three each, but two up to U+07FF and for each half of a pair.
  return s.length + 2 * wide.length - wide.replace(/[^\x80-\u07ff\ud800-\udfff]+/g, "").length;
}

// One line break in a reply is a break, as the agent's terminal draws it: Markdown would join the
// two lines. Only between two lines of plain text, outside code.
const MARKED = /^(?: {4}|\t| {0,3}(?:#{1,6}\s|>|[-+*]\s|\d+[.)]\s|\||`{3}|~{3}|=+\s*$|-{2,}\s*$|[-*_](?:\s*[-*_]){2,}\s*$|[|:\s-]+$))/;
export function breaks(md) {
  if (!/\S\n\S/.test(md)) return md;
  let fence = null;
  const lines = md.split("\n");
  return lines.map((l, i) => {
    const mark = /^ {0,3}(`{3,}|~{3,})/.exec(l)?.[1];
    if (mark && (!fence || (mark[0] === fence[0] && mark.length >= fence.length))) { fence = fence ? null : mark; return l; }
    const next = lines[i + 1];
    if (fence || !l.trim() || !next?.trim() || MARKED.test(l) || MARKED.test(next) || l.endsWith("  ") || l.endsWith("\\")) return l;
    return l + "  ";
  }).join("\n");
}

/** A reply as a TextView shows it, in pieces it lays out at once. */
export const markdownPieces = (text) => pieces(breaks(text));

/** Plain text as HTML a TextView shows as written (nothing in it is Markdown or markup, and line
 *  breaks and runs of spaces stay), in pieces it lays out at once. */
export function htmlPieces(text) {
  const html = String(text ?? "").replace(/\r\n?/g, "\n").replace(/\t/g, "    ")
    .replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;")
    .replace(/^ /, "&nbsp;").replaceAll("\n ", "\n&nbsp;").replaceAll("  ", " &nbsp;");
  const cut = fill(html.split("\n"), PIECE, "<br>".length);
  // An empty line where a piece starts or ends would be left out.
  const line = (l, i, part) => l || (cut.length > 1 && (i === 0 || i === part.length - 1) ? "&nbsp;" : "");
  return cut.map((part) => "<p>" + part.map(line).join("<br>") + "</p>");
}

/** Markdown in pieces of at most max bytes, cut at a blank line outside code before a line at the
 *  margin (a new block, not more of the item or quote above). A block too long for one piece is cut
 *  at its lines: code is fenced again and a table gets its header again in each piece. */
export function pieces(md, max = PIECE) {
  if (bytes(md) <= max) return [md];
  const lines = md.split("\n");
  const blocks = [];
  let cur = [];
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    const m = FENCE.exec(l);
    if (m && !(m[1][0] === "`" && m[2].includes("`"))) {
      const closing = new RegExp("^ {0,3}" + m[1][0] + "{" + m[1].length + ",}[ \\t]*$");
      let c = i + 1;
      while (c < lines.length && !closing.test(lines[c])) c++;
      if (cur.length) blocks.push(cur.join("\n"));
      cur = [];
      // Never closed: the rest is its text.
      blocks.push(...fenced(l, lines.slice(i + 1, c), lines[c] ?? m[1], max));
      i = c;
      continue;
    }
    if (l.trim() === "" && !cur.length) continue;
    if (l.trim() === "" && i + 1 < lines.length && /^\S/.test(lines[i + 1])) {
      blocks.push(cur.join("\n"));
      cur = [];
      continue;
    }
    cur.push(l);
  }
  if (cur.length) blocks.push(cur.join("\n"));
  const out = [];
  let acc = null;
  let size = 0;
  for (const b of blocks.flatMap((b) => bytes(b) <= max ? [b] : cutBlock(b, max))) {
    if (!b.trim()) continue;
    const n = bytes(b);
    if (acc !== null && size + 2 + n > max) { out.push(acc); acc = null; }
    if (acc === null) { acc = b; size = n; } else { acc += "\n\n" + b; size += 2 + n; }
  }
  if (acc !== null) out.push(acc);
  return out.length ? out : [md];
}

// A code block as one piece, or cut at its lines into blocks fenced like it.
function fenced(open, body, close, max) {
  const whole = [open, ...body, close].join("\n");
  if (bytes(whole) <= max) return [whole];
  const room = max - bytes(open) - bytes(close) - 2;
  // Fences that long leave no room for code: as text, cut like any other.
  if (room < max / 2) return fill([open, ...body, close], max).map((part) => part.join("\n"));
  return fill(body, room).map((part) => [open, ...part, close].join("\n"));
}

function cutBlock(b, max) {
  const out = [], lines = b.split("\n");
  let text = [];
  const keep = () => {
    if (text.length) out.push(...fill(text, max).map((part) => part.join("\n")));
    text = [];
  };
  for (let i = 0; i < lines.length; ) {
    const table = lines[i].includes("|") && lines[i + 1]?.includes("|") && RULE.test(lines[i + 1]);
    const head = table ? lines[i] + "\n" + lines[i + 1] : "", room = max - bytes(head) - 1;
    if (!table || room < max / 2) {
      text.push(lines[i++]);
      continue;
    }
    keep();
    let end = i += 2;
    while (lines[end]?.includes("|")) end++;
    out.push(...fill(lines.slice(i, end), room).map((rows) => [head, ...rows].join("\n")));
    i = end;
  }
  keep();
  return out;
}

// The lines in parts of at most max bytes, a line break taking brk.
function fill(lines, max, brk = 1) {
  const out = [];
  let room = -1;
  const add = (l, n) => {
    if (n > room) { out.push([]); room = max; }
    out.at(-1).push(l);
    room -= n;
  };
  for (const l of lines) {
    const n = brk + bytes(l);
    if (n <= max) add(l, n);
    else for (const part of cutLine(l, max - brk)) add(part, brk + bytes(part));
  }
  return out;
}

function cutLine(l, max) {
  const out = [];
  let from = 0;
  while (l.length - from > max || bytes(l.slice(from)) > max) {
    let head = l.slice(from, from + max);
    for (let n; head.length > 1 && (n = bytes(head)) > max; ) head = head.slice(0, Math.floor(head.length * max / n) || 1);
    const cut = from + placeIn(head);
    out.push(l.slice(from, cut));
    from = l[cut] === " " ? cut + 1 : cut;
  }
  out.push(l.slice(from));
  return out;
}

// Nothing open at the end of s: no code, emphasis or link.
const closed = (s) => !/[`*~[]/.test(s) || (["`", "**", "~~"].every((m) => s.split(m).length % 2)
  && s.lastIndexOf("[") <= s.lastIndexOf("]") && s.lastIndexOf("](") <= s.lastIndexOf(")"));

// How many places are looked at from the end.
const PLACES = 20;

// Where to cut s: in its second half, after the last sentence, else word, with nothing open there;
// else after any word, else at its end, but not inside a pair or an entity (htmlPieces).
function placeIn(s) {
  const half = s.length / 2;
  for (let i = s.length, n = 0; i > half && n < PLACES; i--) {
    if (!"。！？：；".includes(s[i - 1]) && !(s[i] === " " && ".!?:;…".includes(s[i - 1]))) continue;
    if (closed(s.slice(0, i))) return i;
    n++;
  }
  for (let i = s.lastIndexOf(" "), n = 0; i > half && n < PLACES; i = s.lastIndexOf(" ", i - 1), n++)
    if (closed(s.slice(0, i))) return i;
  return s.lastIndexOf(" ") + 1 || s.replace(/(?:[\ud800-\udbff]|&\w{0,4})$/, "").length || s.length;
}
