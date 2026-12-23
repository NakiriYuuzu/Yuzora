// The picker delegates to the running CLI. Never substitute a model list
// inferred from a different terminal or a provider account on this computer.
export function effortCommand(agent) {
  switch (agent) {
    case "claude": case "agy": return "/effort";
    case "pi": return "/thinking";
    case "codex": return "/model";
    default: return null;
  }
}

export function selectorKind(prompt) {
  if (!prompt?.options?.length) return null;
  if (prompt.selector === "model") return "Model";
  if (prompt.selector === "effort") return "Reasoning effort";
  return null;
}

// ---- choosing a model and an effort ----

export const LEVEL_HINT = {
  minimal: "Skips reasoning almost entirely. Lowest latency.",
  low: "Answers right away. Best for quick edits and lookups.",
  medium: "Thinks briefly first. A good default for most work.",
  high: "Thinks longer on hard problems. Slower, uses more tokens.",
  xhigh: "Thinks at length. For long, hard work.",
  max: "No limit on thinking. For the hardest tasks only.",
};
const LONG = { xhigh: "Extra high" };
const SHORT = { minimal: "Min", medium: "Med", xhigh: "X-High", ultracode: "Ultra" };

// "claude-haiku-4-5-20251001", as a transcript has it, is "Haiku 4.5" in Claude Code's own list.
// pi's list has the provider behind the name, "gpt-6 [openai]", and its footer doesn't.
export function modelName(model) {
  const name = String(model ?? "").replace(/ \[[^\]]+\]$/, "");
  const [, family, major, minor, rest] = name.match(/^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?(\D.*)?$/) ?? [];
  return family ? levelName(family) + " " + major + (minor ? "." + minor : "") + (rest ?? "") : name;
}

export function levelName(level, short) {
  const key = String(level ?? "").toLowerCase();
  return (short ? SHORT : LONG)[key] || key.charAt(0).toUpperCase() + key.slice(1);
}

export const sameLevel = (a, b) => String(a ?? "").toLowerCase() === String(b ?? "").toLowerCase();
export const levelIndex = (levels, level) => levels.findIndex((l) => sameLevel(l, level));

// The level to keep when the model changes: the same one, or the same place along the new track.
export function carryEffort(level, from, to) {
  if (!to?.length) return null;
  const same = levelIndex(to, level);
  if (same >= 0) return to[same];
  const at = levelIndex(from ?? [], level);
  if (at < 0) return null;
  return to[from.length > 1 ? Math.round(at / (from.length - 1) * (to.length - 1)) : 0];
}

// Every word typed is somewhere in the model's name or description.
export function filterModels(models, query) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return models.filter((m) => {
    const text = (m.label + " " + (m.desc ?? "")).toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

// share: how far along the track the pointer is, 0 to 1.
export const trackIndex = (share, n) => Math.max(0, Math.min(n - 1, Math.floor(share * n)));

// Whose mark a model wears. Null: its first letter.
export function brandOf(label, agent) {
  if (/claude|opus|sonnet|haiku|fable/i.test(label)) return "claude";
  if (/gemini/i.test(label)) return "gemini";
  if (/gpt|codex|\bo\d/i.test(label)) return "codex";
  return agent === "claude" || agent === "codex" ? agent : null;
}

// ---- answering ----

// Heights for areas that share `room`: each gets its floor first, in order, then what it holds; those
// that hold more share what is left by weight. A want not known yet is Infinity.
export function shareRoom(room, wants, weights, floors = []) {
  const all = Math.max(0, room), sum = (list) => list.reduce((n, h) => n + h, 0);
  if (sum(wants) <= all) return wants;
  let rest = all;
  const least = wants.map((w, i) => {
    const n = Math.min(w, floors[i] ?? 0, rest);
    rest -= n;
    return n;
  });
  const at = (level) => wants.map((w, i) => Math.min(w, Math.max(least[i], level * weights[i])));
  let low = 0, high = all / Math.min(...weights);
  for (let i = 0; i < 40; i++) {
    const mid = (low + high) / 2;
    if (sum(at(mid)) > all) high = mid;
    else low = mid;
  }
  return at(low).map((h) => Math.floor(h + 1e-3));
}

// The rooms of a card's areas, [{want, weight, floor}], beside its `fixed` parts. Null when not even
// the floors fit: the card then scrolls as a whole.
export function cardRooms(room, fixed, areas) {
  const floors = areas.map((a) => Math.min(a.want, a.floor));
  if (floors.reduce((n, f) => n + f, 0) > room - fixed) return null;
  return shareRoom(room - fixed, areas.map((a) => a.want), areas.map((a) => a.weight), floors);
}

const LIST_MARK = /^\s*(?:[-*+•>]|#{1,6}|\d+[.)])\s+/;
const SENTENCE = /(?<=[。！？][」』”’）*_]*)(?![」』”’）*_])|(?<=[.!?]["'”’)*_]*)\s+(?=[^\p{Ll}\s])/u;

// The sentence that asks: the last one that ends in a question mark, else the last one of all.
export function askLine(q) {
  const said = [];
  for (const block of String(q ?? "").replace(/^\s*(\x60{3}|~~~)[^]*?^\s*\1.*$/gm, "\n\n").split(/\n\s*\n/)) {
    const lines = [];
    for (const line of block.split("\n").map((l) => l.trim()).filter(Boolean)) {
      // A line that only wraps goes on with the sentence before it.
      if (!lines.length || LIST_MARK.test(line) || /[:：.!?。！？]$/.test(lines.at(-1))) lines.push(line.replace(LIST_MARK, ""));
      else lines[lines.length - 1] += " " + line;
    }
    said.push(...lines.flatMap((l) => l.split(SENTENCE)).map((s) => s.trim()).filter(Boolean));
  }
  return said.findLast((s) => /[?？]["'”’」』）)*_\x60]*$/.test(s)) ?? said.at(-1) ?? "";
}

// Text without the marks of inline code and bold. "src/**" is a path, not bold.
export const plainMarks = (text) => String(text ?? "").replace(/(\x60+)([^\x60]+)\1|(?<![\w/*.\\])\*\*(?=\S)([^*]+)(?<=\S)\*\*(?![\w/*])/g, (_m, _tick, code, bold) => code ?? bold);

export const optionOf = (o) => typeof o === "string" ? { label: o } : o;

// The number on option i: the CLI's own where it has any, else its place.
export const numberOf = (options, i) => options.some((o) => o.n != null) ? options[i].n ?? null : i + 1;

// The option a digit key picks, or -1.
export const optionAt = (options, digit) => options.findIndex((_o, i) => numberOf(options, i) === digit);

// Choices that each need a row of their own: a longer answer ("Yes, and don't ask again for …"), or a narrow pane.
export const asRows = (options, width) => (width || 680) < 380 || options.some((o) => optionOf(o).label.length > 38);

// What choosing option i of a dialog does.
export function actOf(prompt, i) {
  const o = prompt.options[i];
  if (!o) return null;
  if (o.role === "other") return { write: true };
  if (["submit", "next", "done"].includes(o.role)) return { submit: true };
  return prompt.multi && !o.role ? { toggle: i } : { pick: i };
}

// Whether a typed line can answer this dialog. One asked in the conversation takes any message.
export const takesText = (prompt) => Boolean(prompt) && !prompt.stuck && (prompt.kind === "question" || prompt.kind === "approval") &&
  (prompt.via === "message" || Boolean(prompt.typing) || !prompt.options.length || prompt.options.some((o) => o.role === "other"));

// Whether q is question p read again: the CLI shows one of the two only in part, and that part is in the other.
export function sameQuestion(p, q) {
  if (p?.kind !== "question" || q?.kind !== "question" || !(p.cut || q.cut)) return false;
  const [a, b] = [p, q].map((x) => (x.q ?? "").replace(/\s+/g, " ").trim());
  const rest = (x) => JSON.stringify([x.wire, x.header || "", x.multi || false, x.page?.at, x.page?.total, x.options.map((o) => [o.role || o.label, o.n])]);
  return Boolean(a && b) && (a.includes(b) || b.includes(a)) && rest(p) === rest(q);
}

// The option a written answer goes to: the one its field is open under, else the CLI's own-answer row. -1: none.
export const writesTo = (prompt) => prompt.typing && prompt.options[prompt.sel] ? prompt.sel : prompt.options.findIndex((o) => o.role === "other");

const DENIES = /^(?:no|deny|don['’]?t|do not|cancel|reject|decline|refuse|block|abort|stop|skip|exit|quit|never)\b/i;
// Anything that isn't plainly a no counts as a yes.
const grants = (o) => o.role === "other" ? /^(?:yes|allow|approve|accept|proceed|run)\b/i.test(o.label) : o.role !== "cancel" && !DENIES.test(o.label);

// Whether the person would allow something the card doesn't show in full.
export function unseen(prompt, act) {
  if (prompt.kind !== "approval" || (!prompt.cut && (prompt.detail || prompt.q || "").trim())) return false;
  if (act.cancel || act.page) return false;
  const o = prompt.options[act.pick ?? act.on ?? (act.text !== undefined || act.write ? writesTo(prompt) : -1)];
  return !o || grants(o);
}

const lines = (n) => n + " more line" + (n === 1 ? "" : "s");

// What the card has to say of a request or question the CLI shows only in part. Null: all of it is here.
export function cutNote(prompt) {
  const approval = prompt.kind === "approval", { cut } = prompt;
  if (!cut) return approval && unseen(prompt, { submit: true }) ? "What this asks to do can't be read here. Look at it in the terminal before you allow it." : null;
  const parts = ["above", "below"].filter((k) => cut[k] > 0).map((k, i) => (i ? cut[k] : lines(cut[k])) + " " + k);
  const what = parts.length ? "The terminal has " + parts.join(" and ") + "." : "Part of this " + (approval ? "request" : "question") + " is only in the terminal.";
  return approval ? what + " Read all of it there before you allow it." : what;
}

// The options the CLI has out of view, {above, below}: a number, true when it isn't known, or 0. Null: none.
export function hiddenOptions(prompt) {
  const { above, below } = prompt.more && typeof prompt.more === "object" ? prompt.more : prompt;
  return prompt.more && (above || below) ? { above: above || 0, below: below || 0 } : null;
}

// The questions a review page can't be sent without. pi's questionnaire ignores Enter until all have an answer.
export function openQuestions(prompt) {
  const names = prompt.page?.review && /^Unanswered: (.+)$/m.exec(prompt.detail ?? "")?.[1].split(/,\s*/);
  return names?.length ? "Answer " + [names.slice(0, -1).join(", "), names.at(-1)].filter(Boolean).join(" and ") + " first." : null;
}

// ---- several questions in one message ----

const answered = (a) => Boolean(a?.text || a?.picks.length);
const titleOf = (q, i) => q.header || "Question " + (i + 1);

// Question `at` of a dialog that asks several at once, as a dialog of its own. `answers`: {picks, text} by question.
export function pageOf(prompt, at, answers) {
  const q = prompt.questions[at], mine = answers[at], total = prompt.questions.length, text = mine?.text ?? "";
  const options = (q.options ?? []).map((o, i) => ({ ...optionOf(o), checked: Boolean(mine?.picks.includes(i)) }));
  if (options.length) options.push({ label: "Type your own answer", role: "other", desc: text, checked: Boolean(text) });
  return { ...prompt, id: prompt.id + "#" + at, wire: prompt.id, q: q.q, header: q.header, multi: q.multi,
    options, sel: mine?.picks[0] ?? 0, typing: options.length ? null : { text },
    page: { at, total, tabs: prompt.questions.map((x, i) => ({ label: titleOf(x, i), done: answered(answers[i]) })) } };
}

// The one message that answers them all, a line each; `open`: the questions without an answer yet.
export function answersOf(prompt, answers) {
  const { questions } = prompt, open = questions.map((_q, i) => i).filter((i) => !answered(answers[i]));
  const said = (q, a) => [...(a?.picks ?? []).toSorted((x, y) => x - y).map((i) => optionOf(q.options[i]).label), a?.text].filter(Boolean).join(", ");
  return { open, text: questions.map((q, i) => (q.header || askLine(q.q)) + ": " + said(q, answers[i])).join("\n") };
}

const WIDE = /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6]|\p{Extended_Pictographic}/u;

// Text in `room` columns, with an ellipsis when it has more.
export function clip(text, room) {
  let left = room;
  const out = [];
  for (const c of text) {
    left -= WIDE.test(c) ? 2 : 1;
    if (left < 0) return out.slice(0, -1).join("").trimEnd() + "…";
    out.push(c);
  }
  return text;
}

// The ticks as the person left them, until the CLI shows the same. A row it doesn't draw (null) says nothing.
export function mergeTicks(options, ticks) {
  for (const [i, on] of [...ticks]) if (options[i]?.checked !== null && Boolean(options[i]?.checked) === on) ticks.delete(i);
  return ticks;
}

// The CLI only exposes its visible page. Clip it around the live cursor,
// keeping indices relative to that page so a click selects the exact row.
export function modelWindow(p, height) {
  const room = Math.min(385, (height || 720) - 225) - 44 - (p.note ? 24 : 0);
  const count = Math.min(p.options.length, Math.max(1, Math.floor(room / 47)));
  const start = Math.max(0, Math.min(p.sel - Math.floor(count / 2), p.options.length - count));
  return { start, count };
}

// pi reports an absolute position. For a CLI that only shows an arrow at
// the edge, discover one more row before going farther to avoid wrapping.
export function modelStep(p, delta) {
  const down = delta > 0;
  const limit = p.position ? (down ? p.total - p.position : p.position - 1)
    : down ? p.options.length - p.sel - 1 + (p.below ? 1 : 0) : p.sel + (p.above ? 1 : 0);
  return Math.sign(delta) * Math.min(Math.abs(delta), limit, 8);
}

// The same UTF-16 offsets that TextareaState and String.slice use. A skill
// can occur inside a sentence and may be namespaced by a plugin.
export function skillAt(value, cursor) {
  const match = /(?:^|\s)\$([a-zA-Z_][a-zA-Z0-9_.:-]*|)$/.exec(value.slice(0, cursor));
  if (!match) return null;
  const end = cursor + /^[a-zA-Z0-9_.:-]*/.exec(value.slice(cursor))[0].length;
  return { start: cursor - match[1].length - 1, end, query: match[1].toLowerCase() };
}

export function skillChoices(skills, query) {
  const ranked = [[], [], []];
  for (const { name, desc } of skills) {
    const lower = name.toLowerCase();
    const rank = lower.startsWith(query) ? 0 : lower.includes(query) ? 1 : desc?.toLowerCase().includes(query) ? 2 : -1;
    if (rank < 0) continue;
    ranked[rank].push({ label: "$" + name, desc, kind: "skill", insert: "$" + name + " " });
  }
  return ranked.flat();
}

export const isPicture = (file) => /\.(png|jpe?g|webp|gif|bmp|tiff?|ico|svg)$/i.test(file.name);

// Paste these paths one at a time so that the CLI attaches the image
// itself. pi takes a file path inline, just like its own paste command.
export function pastedImage(file, agent) {
  return ["claude", "codex", "agy"].includes(agent) && /\.(png|jpe?g|webp|gif)$/i.test(file.name);
}

export function addFiles(previous, paths) {
  const files = [...previous];
  for (const path of paths ?? []) {
    if (typeof path !== "string" || !/^(?:\/|[A-Za-z]:[\\/]|\\\\)/.test(path) || /[\x00-\x1f\x7f-\x9f]/.test(path)) {
      throw Error("Choose a file with an absolute path and no control characters.");
    }
    if (files.some((f) => f.path === path)) continue;
    if (files.length === 8) throw Error("Attach up to eight files at a time.");
    files.push({ path, name: path.split(/[\\/]/).pop() });
  }
  return files;
}

// Paths use the agent's own @ convention. The person can also include
// a small UTF-8 file directly, including when the agent runs elsewhere.
export function fileContent(text) {
  if (text == null || /[\x00-\x08\x0b-\x1f\x7f-\x9f]/.test(text.replace(/\r\n?/g, "\n"))) {
    throw Error("This file cannot be attached as text.");
  }
  if (encodeURIComponent(text).replace(/%../g, "x").length > 16 * 1024) throw Error("Text attachments must be 16 KB or smaller.");
  return text.replace(/\r\n?/g, "\n");
}

export function messageWithFiles(text, files, remote, agent) {
  const inputs = files.map((f) => {
    if (f.text !== undefined) {
      const fence = "\x60".repeat(Math.max(3, ...[...f.text.matchAll(/\x60+/g)].map((s) => s[0].length + 1)));
      return "File " + f.name + "\n" + fence + "\n" + f.text + "\n" + fence;
    }
    if (remote) throw Error("Local paths aren't available on this machine. Include the text or use @ to select a remote file.");
    if (isPicture(f) && agent === "pi") return f.path;
    return "@" + (/[\s"]/.test(f.path) ? JSON.stringify(f.path) : f.path);
  });
  return [...inputs, text].filter(Boolean).join("\n");
}
