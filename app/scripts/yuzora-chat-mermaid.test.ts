// Property tests for defaults/mods/yuzora-chat/mermaid.js: each guards a bug the reply
// splitter once had. Inputs come from a seeded generator; a failure names its seed.
import { expect, test } from "bun:test";
import { PIECE, bytes, htmlPieces, markdownPieces, parts, pieces } from "../defaults/mods/yuzora-chat/mermaid.js";

const RUNS = 400;

// mulberry32: small, seeded, the same on every machine.
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const int = (r, lo, hi) => lo + Math.floor(r() * (hi - lo + 1));
const pick = (r, xs) => xs[int(r, 0, xs.length - 1)];
const times = (r, lo, hi, f) => Array.from({ length: int(r, lo, hi) }, f);

const FENCES = ["```", "````", "`````", "~~~", "~~~~"];
// What lines are made of: escapes a template literal would cook, backticks and tildes
// short of a fence, the word mermaid, wide characters.
const PIECES = [
  "graph TD", "A-->B", "A[Start]", "mermaid", "%% note", "\\n", "\\s\\S", "\\", "$1", "$&", "`code`", "``",
  "~", "~~", "你好", "**bold**", " ", "\t", "x", "1. one", "> quote", "```", "~~~",
];
const anyFence = /^ {0,3}(`{3,}|~{3,})/;
// CommonMark: the same character, at least as many.
const closes = (fence, l) => new RegExp("^ {0,3}" + fence[0] + "{" + fence.length + ",}[ \\t]*$").test(l);

function line(r, ok) {
  for (;;) {
    const l = times(r, 0, 6, () => pick(r, PIECES)).join("");
    if (ok(l)) return l;
  }
}
// Prose around the diagrams: no line of it starts a fence.
const prose = (r) => times(r, 0, 4, () => line(r, (l) => !anyFence.test(l)));
// A diagram's source: no line of it closes its fence.
const source = (r, fence) => times(r, 0, 5, () => line(r, (l) => !closes(fence, l))).join("\n");
const indent = (r) => " ".repeat(int(r, 0, 3));
const open = (r, fence, info) => indent(r) + fence + pick(r, ["", " ", "\t", "  "]) + info + pick(r, ["", " ", "\t "]) + "\n";

function check(name, property, runs = RUNS) {
  test(name, () => {
    for (let seed = 1; seed <= runs; seed++) {
      const { got, want, doc } = property(rng(seed), seed);
      if (!Bun.deepEquals(got, want)) {
        throw new Error("seed " + seed + "\n" + JSON.stringify(doc) + "\ngot  " + JSON.stringify(got) + "\nwant " + JSON.stringify(want));
      }
    }
  });
}

// Bugs: a diagram's source came out changed (a template literal cooked the pattern's
// escapes), and the text around diagrams came out changed. Every closed mermaid fence is
// a diagram with its source as written; the rest is kept as written, blank runs aside.
check("closed mermaid fences are diagrams and the text around them stays as written", (r) => {
  const want = [];
  const keep = (md) => md.trim() && want.push({ md });
  const n = int(r, 0, 3);
  const first = prose(r).join("\n");
  if (n === 0) {
    keep(first);
    return { got: parts(first), want, doc: first };
  }
  let doc = "";
  let between = first ? first + "\n" : "";
  for (let i = 0; i < n; i++) {
    doc += between;
    keep(between);
    const fence = pick(r, FENCES);
    const src = source(r, fence);
    doc += open(r, fence, "mermaid") + src + "\n" + indent(r) + fence + pick(r, ["", " ", "\t"]);
    want.push({ mermaid: src });
    const after = prose(r);
    between = "\n" + after.join("\n") + (i < n - 1 ? "\n" : "");
  }
  doc += between;
  keep(between);
  return { got: parts(doc), want, doc };
});

// Bug: a fence still streaming in (not closed yet), or closed by the other kind of fence,
// or not a mermaid fence at all, turned into a diagram. It stays text, as written.
check("a fence that isn't a closed mermaid fence stays text", (r) => {
  const fence = pick(r, FENCES);
  const info = pick(r, ["mermaid", "mermaid", "js", "mermaidx", ""]);
  const other = fence[0] === "~" ? "```" : "~~~";
  const tail = info === "mermaid" ? pick(r, ["", "\n" + other]) : pick(r, ["", "\n" + fence]);
  const before = prose(r);
  const doc = (before.length ? before.join("\n") + "\n" : "") + open(r, fence, info) + source(r, fence) + tail;
  return { got: parts(doc), want: [{ md: doc }], doc };
});

// Bugs: a mermaid fence inside another code block (an example of one) was drawn, and cut that
// block in two; a closing fence longer than the opening one didn't close it.
test("fences read as CommonMark reads them", () => {
  const nested = "````markdown\n```mermaid\ngraph LR\n```\n````";
  if (!Bun.deepEquals(parts(nested), [{ md: nested }])) throw new Error(JSON.stringify(parts(nested)));
  const longer = "```mermaid\ngraph LR\n````";
  if (!Bun.deepEquals(parts(longer), [{ mermaid: "graph LR" }])) throw new Error(JSON.stringify(parts(longer)));
  const unclosed = "```js\nx\n```mermaid\ngraph LR\n```";
  if (!Bun.deepEquals(parts(unclosed), [{ md: unclosed }])) throw new Error(JSON.stringify(parts(unclosed)));
});

// Pieces of a long reply. Markdown over 4 KiB is laid out after its first measure, so a reply
// measured whole came out shorter than drawn and the rows after it overlapped it.
const WORDS = ["word", "longer", "你好", "é", "😀", "`code`", "**b**", "x", "a-b", "[l](u)"];
const text = (r, lo, hi) => {
  let s = pick(r, ["A", "The", "So"]);
  for (let left = int(r, lo, hi) - bytes(s); left > 0; ) {
    const word = pick(r, WORDS);
    s += " " + word;
    left -= 1 + bytes(word);
  }
  return s;
};
function block(r) {
  switch (int(r, 0, 5)) {
    case 0: return times(r, 1, 4, () => text(r, 10, 60)).join("\n");
    case 1: return times(r, 1, 4, () => "- " + text(r, 5, 50) + (r() < 0.3 ? "\n  " + text(r, 5, 40) : "")).join("\n");
    case 2: {
      const f = pick(r, ["```", "````", "~~~"]);
      return f + pick(r, ["", "js", "rust"]) + "\n" + times(r, 0, 30, () => "  " + text(r, 1, 50)).join("\n") + "\n" + f;
    }
    case 3: return "| a | b |\n|---|---|\n| " + text(r, 1, 12) + " | " + text(r, 1, 12) + " |";
    case 4: return "> " + text(r, 5, 50);
    default: return r() < 0.3 ? times(r, 20, 80, () => text(r, 10, 60)).join("\n") : text(r, 10, 60);
  }
}
const content = (md) => md.split("\n").filter((l) => l.trim() && !anyFence.test(l));
function balanced(md) {
  let open = null;
  for (const l of md.split("\n")) {
    const m = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(l);
    if (!m) continue;
    if (open === null) open = m[1];
    else if (closes(open, l)) open = null;
  }
  return open === null;
}

check("a long reply comes in pieces that fit, each whole Markdown, nothing lost or moved", (r) => {
  const max = pick(r, [500, 900, 2000]);
  const doc = times(r, 1, 25, () => block(r)).join("\n\n");
  const got = pieces(doc, max);
  return {
    got: {
      over: got.filter((p) => bytes(p) > max),
      open: got.filter((p) => !balanced(p)),
      inside: got.slice(1).filter((p) => !/^\S/.test(p)),
      content: content(got.join("\n\n")),
    },
    want: { over: [], open: [], inside: [], content: content(doc) },
    doc,
  };
});

check("a reply that fits is one piece, as written", (r) => {
  const doc = times(r, 1, 6, () => block(r)).join("\n\n");
  const max = bytes(doc) + int(r, 0, 10);
  return { got: pieces(doc, max), want: [doc], doc };
});

// Bug: a message whose HTML was over 4 KiB was drawn in one text view, which parses that much only
// after its first layout: the row kept one line's height and lay over those after it.
const SYNC = 4096;
// Texts of about n bytes: words, short lines, one word, wide characters, pairs, markup.
const LONG = [
  (r, n) => text(r, n, n),
  (r, n) => Array.from({ length: Math.round(n / 4) }, () => pick(r, ["a", "b c", "", "你好"])).join("\n"),
  (_r, n) => "x".repeat(n),
  (_r, n) => "你好，世界。".repeat(Math.round(n / 18)),
  (_r, n) => "😀".repeat(Math.round(n / 4)),
  (r, n) => Array.from({ length: Math.round(n / 24) }, () => '<b class="x">' + pick(r, WORDS) + "</b> & \"q\"").join(pick(r, [" ", "\n", "  "])),
];
// Around a piece (3,500 bytes) and what is parsed at once, and several pieces long: each kind in each size.
const SIZES = [PIECE - 8, PIECE, 4096, 4097, 9000];
const long = (r) => pick(r, LONG)(r, pick(r, SIZES));
const each = (r, seed) => LONG[seed % LONG.length](r, SIZES[seed % SIZES.length]);
const words = (s) => s.replace(/\s+/g, "");

check("plain text of any length comes in pieces a text view parses at once, as written", (r, seed) => {
  const doc = [each(r, seed), ...times(r, 0, 2, () => pick(r, [long, block])(r))].join("\n\n");
  const got = htmlPieces(doc);
  const shown = got.map((p) => p.slice(3, -4).replace(/<br>/g, "\n").replace(/&nbsp;/g, " ").replace(/&quot;/g, '"').replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&"));
  // A piece starts on a new line: where one line was cut in two, that is the only thing added.
  return {
    got: { over: got.filter((p) => bytes(p) > SYNC).length, empty: got.length > 1 && got.some((p) => /^<p><br>|<br><\/p>$|<p><\/p>/.test(p)), text: words(shown.join("")), fits: got.length > 1 || shown[0] },
    want: { over: 0, empty: false, text: words(doc), fits: got.length > 1 || doc.replace(/\t/g, "    ") },
    doc,
  };
}, LONG.length * SIZES.length);

check("a reply of any length comes in pieces a text view parses at once, each whole Markdown", (r, seed) => {
  const fence = pick(r, ["```", "~~~~"]);
  const code = () => fence + "js\n" + long(r) + pick(r, ["", "\n" + fence]);
  const doc = [each(r, seed), ...times(r, 0, 2, () => pick(r, [long, block])(r)), ...times(r, 0, 1, code)].join("\n\n");
  const got = markdownPieces(doc);
  const plain = (s) => words(s.split("\n").filter((l) => !anyFence.test(l)).join("\n"));
  return {
    got: { over: got.filter((p) => bytes(p) > SYNC).length, open: got.length > 1 && got.some((p) => !balanced(p)), text: plain(got.join("\n")) },
    want: { over: 0, open: false, text: plain(doc) },
    doc,
  };
}, LONG.length * SIZES.length);

// Bug: with no room left between fences that long, the cutting never ended.
test("a code block with a fence as long as a piece is cut as text", () => {
  for (const n of [PIECE - 9, PIECE, 3 * PIECE]) {
    const got = markdownPieces("```" + "x".repeat(n) + "\nhello\n```");
    expect(Math.max(...got.map(bytes))).toBeLessThanOrEqual(PIECE);
    expect(got.join("").split("x").length - 1).toBe(n);
    expect(got.join("\n")).toContain("hello");
  }
});

test("a long table is cut between rows, with its header again", () => {
  const head = "| a | b |\n|---|---|", rows = Array.from({ length: 400 }, (_, i) => "| " + i + " | some words |");
  const got = markdownPieces("Before:\n\n" + head + "\n" + rows.join("\n") + "\n\nAfter.");
  const tables = got.map((p) => p.replace("Before:\n\n", "").replace("\n\nAfter.", ""));
  if (got.length < 3 || !tables.every((p) => p.startsWith(head + "\n") && bytes(p) <= SYNC)) throw new Error(JSON.stringify(got));
  if (tables.map((p) => p.slice(head.length + 1)).join("\n") !== rows.join("\n")) throw new Error("rows lost");
});

test("a long line is cut after a sentence, never inside code or emphasis", () => {
  const got = markdownPieces("Look at `this one` and **that one** there. ".repeat(200).trim());
  if (got.length < 2 || !got.every((p) => /^Look.*there\.$/.test(p))) throw new Error(JSON.stringify(got));
});

check("bytes counts UTF-8", (r) => {
  const s = times(r, 0, 20, () => pick(r, [...WORDS, "\u00e9", "\u{1F600}", "\u0800", "\u07ff", "\t"])).join("");
  return { got: bytes(s), want: new TextEncoder().encode(s).length, doc: s };
});
