// How a reply is cut up to be drawn: Mermaid blocks become diagrams (parts), and long
// Markdown becomes pieces a TextView lays out at once (pieces).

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

// A TextView parses at most 4 KiB of Markdown before its first layout and the rest on another
// thread, so a longer one is first measured short and the rows under it overlap it.
export const PIECE = 3500;

/** UTF-8 length of s. */
export function bytes(s) {
  let n = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0x80) n += 1;
    else if (c < 0x800) n += 2;
    else if (c >= 0xd800 && c < 0xdc00) { n += 4; i++; }
    else n += 3;
  }
  return n;
}

/** Markdown in pieces of at most max bytes where it can be cut: at a blank line outside code before
 *  a line at the margin (a new block, not more of the item or quote above), and a code block too
 *  long for one piece at its lines, each piece fenced again. A block with no such place (one long
 *  paragraph or table) stays whole. Pieces joined with blank lines are the Markdown again. */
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
      if (c >= lines.length) { cur.push(...lines.slice(i)); break; } // never closed: the rest is its text
      if (cur.length) blocks.push(cur.join("\n"));
      cur = [];
      blocks.push(...fenced(l, lines.slice(i + 1, c), lines[c], max));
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
  // A block still too long (one long paragraph) is cut at its line breaks, unless it is a table.
  for (let k = blocks.length - 1; k >= 0; k--) {
    const b = blocks[k];
    if (bytes(b) <= max || FENCE.test(b) || /^\s*\|/m.test(b)) continue;
    const parts = [];
    let part = [];
    let size = 0;
    for (const l of b.split("\n")) {
      const n = bytes(l) + 1;
      if (part.length && size + n > max) { parts.push(part.join("\n")); part = []; size = 0; }
      part.push(l);
      size += n;
    }
    if (part.length) parts.push(part.join("\n"));
    blocks.splice(k, 1, ...parts);
  }
  let size = 0;
  for (const b of blocks) {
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
  const out = [];
  let cur = [];
  let size = 0;
  for (const l of body) {
    const n = bytes(l) + 1;
    if (cur.length && size + n > room) { out.push([open, ...cur, close].join("\n")); cur = []; size = 0; }
    cur.push(l);
    size += n;
  }
  if (cur.length) out.push([open, ...cur, close].join("\n"));
  return out;
}
