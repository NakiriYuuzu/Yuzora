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
