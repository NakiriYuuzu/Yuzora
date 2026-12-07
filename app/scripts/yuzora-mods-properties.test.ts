// Properties of the Yuzora mods' plain helpers, one per bug a fix closed: each draws many inputs from a
// seeded generator and checks what the fix restored for all of them.
// Run: bun test scripts/yuzora-mods-properties.test.ts   (YUZORA_PROP_SEED=<n> for another draw)
import { test, expect } from "bun:test";
import { readFileSync } from "node:fs";

const mods = new URL("../defaults/mods/", import.meta.url);
const read = (path: string) => readFileSync(new URL(path, mods), "utf8");
const grab = (src: string, re: RegExp) => {
  const m = re.exec(src);
  if (!m) throw new Error("not found: " + re);
  return m[0];
};

// mulberry32: small, seeded, the same draw on every machine.
function rng(seed: number) {
  let a = seed >>> 0;
  const next = () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const int = (lo: number, hi: number) => lo + Math.floor(next() * (hi - lo + 1));
  const pick = <T,>(xs: readonly T[]) => xs[int(0, xs.length - 1)];
  const bool = (p = 0.5) => next() < p;
  return { next, int, pick, bool };
}
type Rng = ReturnType<typeof rng>;
const SEED = Number(process.env.YUZORA_PROP_SEED ?? 20261207);

// Runs check on cases inputs; the first failure names the seed, the case and the input.
function forAll<T>(cases: number, gen: (r: Rng) => T, check: (x: T) => void) {
  const r = rng(SEED);
  for (let i = 0; i < cases; i++) {
    const x = gen(r);
    try {
      check(x);
    } catch (e) {
      throw new Error("counterexample (seed " + SEED + ", case " + i + "): " + JSON.stringify(x) + "\n" + String((e as Error)?.message ?? e));
    }
  }
}

// --- d8c2188f: the Database sidebar's counts. A count just under a million read "1000k".
test("a short count is under a thousand of its unit and never shrinks as the count grows", () => {
  const short = new Function(grab(read("yuzora-sidebar-database/main.js"), /^function short\(n\) \{[\s\S]*?\n\}/m) + "\nreturn short;")();
  const value = (s: string) => {
    const m = /^(\d+(?:\.\d)?)([kM]?)$/.exec(s);
    if (!m) throw new Error("not a count: " + s);
    if (Number(m[1]) >= 1000 && m[2]) throw new Error("a thousand of its unit: " + s);
    return Number(m[1]) * (m[2] === "k" ? 1e3 : m[2] === "M" ? 1e6 : 1);
  };
  const edges = [1e3, 1e4, 1e6, 1e7, 1e8];
  forAll(5000, (r) => {
    // Past 999.5M there is no larger unit: those are written in M as they are.
    const n = r.bool(0.7) ? Math.max(0, r.pick(edges) + r.int(-600, 600)) : r.int(0, 999_000_000);
    return [n, n + r.int(1, 2000)];
  }, ([n, m]) => {
    expect(value(short(n))).toBeLessThanOrEqual(value(short(m)));
  });
});

// --- 127d33be: the Git sidebar's line counts. A count just under a million read "1000k".
test("a line count in thousands never says more thousands than there are", () => {
  const count = new Function(grab(read("yuzora-sidebar-git/main.js"), /^const count = .*;$/m) + "\nreturn count;")();
  forAll(5000, (r) => (r.bool(0.6) ? 1e6 - r.int(1, 2000) : r.int(0, 3e6)), (n) => {
    const s = count(n);
    if (n < 100000) return expect(s).toBe(String(n));
    if (n >= 1e6) return expect(s).toBe("999k+");
    const m = /^(\d+)k$/.exec(s);
    expect(m).not.toBeNull();
    const k = Number(m![1]);
    expect(k).toBeLessThan(1000);
    expect(k * 1000).toBeLessThanOrEqual(n);
    expect(n).toBeLessThan((k + 1) * 1000);
  });
});

// --- 933951ce, 8478ef3b, 45d72161: a count of one is said in the singular.
test("every counting helper says one in the singular and any other count in the plural, with its number", () => {
  const helpers: [string, string][] = [];
  for (const mod of ["yuzora-git-log", "yuzora-git-rebase", "yuzora-git-repo", "yuzora-sidebar-git", "yuzora-statusbar", "yuzora-db-query", "yuzora-db-table"]) {
    const src = read(mod + "/main.js");
    const found = [...src.matchAll(/^const (\w+Text) = \(\w+(?:, \w+)?\) => \(\w+ === 1 \?.*\);$/gm)];
    expect(found.length).toBeGreaterThan(0);
    for (const m of found) helpers.push([mod, m[0]]);
  }
  forAll(3000, (r) => ({ at: r.int(0, helpers.length - 1), n: r.pick([0, 1, 1, 2, r.int(3, 1e6)]), i: r.int(1, 50) }), ({ at, n, i }) => {
    const [mod, code] = helpers[at];
    const strings = JSON.parse(read(mod + "/i18n/en.json"));
    const keys: string[] = [];
    const say = new Function("t", code + "\nreturn " + /^const (\w+)/.exec(code)![1] + ";")((key: string, values: Record<string, number> = {}) => {
      keys.push(key);
      expect(strings[key]).toBeString();
      return strings[key].replace(/\{(\w+)\}/g, (_: string, k: string) => String(values[k]));
    });
    const text: string = say.length === 2 ? say(i, n) : say(n);
    expect(text).not.toContain("undefined");
    expect(keys).toHaveLength(1);
    expect(keys[0].endsWith(n === 1 ? "_one" : "_other")).toBe(true);
    if (n !== 1) expect(text).toContain(String(n));
  });
});

// --- b20e8421, c4c79155: a diff pane re-reads when the watcher names its file, however the watcher
// writes it.
function touchesOf() {
  const src = read("yuzora-git-diff/main.js");
  const plain = /^function plain\(p\) \{[\s\S]*?\n\}/m.exec(src)?.[0] ?? "";
  return new Function(grab(src, /^function touches\(paths, spec\) \{[\s\S]*?\n\}/m) + "\n" + plain + "\nreturn touches;")();
}
const pathChars = [..."abcXYZ019-_.", "\u00e9", "\u00c5", "\u00fc", "\u6587"];
function diffPath(r: Rng) {
  const seg = () => {
    let s = "";
    for (let k = r.int(1, 6); k > 0; k--) s += r.pick(pathChars);
    return s === "." || s === ".." || /~\d/.test(s) ? "f" + s.replace(/\./g, "") : s;
  };
  return { path: Array.from({ length: r.int(1, 4) }, seg).join("/"), other: "zz-other/" + seg() };
}
function namesItsFile(spell: (r: Rng, path: string) => string) {
  const touches = touchesOf();
  forAll(3000, (r) => {
    const { path, other } = diffPath(r);
    return { path, w: spell(r, path), other };
  }, ({ path, w, other }) => {
    expect(touches([w], { path })).toBe(true);
    expect(touches([path], { path: w })).toBe(true);
    expect(touches([other], { path })).toBe(false);
  });
}
test("a changed path names the diff's file with `\\` for `/` and in another case", () => {
  namesItsFile((r, path) => {
    const w = path.replaceAll("/", () => (r.bool() ? "\\" : "/"));
    return r.bool() ? w : r.bool() ? w.toUpperCase() : w.toLowerCase();
  });
});
test("a changed path names the diff's file in NFD, with ./ before it or / after it", () => {
  namesItsFile((r, path) => {
    let w = r.bool() ? path.normalize("NFD") : path;
    if (r.bool()) w = "./" + w;
    if (r.bool()) w += "/";
    return w;
  });
});

// --- 452e13f3, c71360b1, 2deae4c4: on Linux a remote file goes to xdg-open only when it is plain data
// with a name nothing would run; otherwise the person is told to open it.
const SAFE_MIMES = new Set(["text/plain", "text/markdown", "text/csv", "text/x-log", "application/json", "application/toml", "application/yaml", "application/x-yaml", "inode/x-empty"]);
const RUNS = ["desktop", "sh", "bash", "zsh", "fish", "py", "pl", "rb", "php", "js", "mjs", "html", "htm", "xhtml", "xml", "xsl", "xslt", "svg", "jar", "appimage", "run", "bin", "exe", "msi", "bat", "cmd", "com", "ps1", "vbs", "lnk", "deb", "rpm", "flatpakref"];
test("xdg-open gets a remote file only when it is plain data under a name nothing runs", async () => {
  const src = read("yuzora-sftp/main.js");
  const lists = [/^const PLAIN = .*;$/m, /^const RUNNABLE = .*;$/m].map((re) => re.exec(src)?.[0] ?? "");
  const code = [...lists, grab(src, /^async function openInEditor\(path\) \{[\s\S]*?\n\}/m)].join("\n");
  const mimes = [...SAFE_MIMES, "text/html", "text/xml", "application/xml", "application/xhtml+xml", "image/svg+xml", "application/x-desktop", "application/x-shellscript", "text/x-python", "application/javascript", "text/javascript", "application/x-executable", "application/java-archive", "application/octet-stream", ""];
  const exts = ["txt", "md", "csv", "log", "json", "toml", "yaml", "", ...RUNS];
  const r = rng(SEED);
  for (let i = 0; i < 2000; i++) {
    const platform = r.pick(["linux", "linux", "linux", "macos", "windows", "freebsd"]);
    const ext = r.pick(exts);
    const name = "/home/u/.config/yuzora/tmp/ssh/" + r.pick(["notes", "run", "a.b", "x"]) + (ext ? "." + (r.bool(0.2) ? ext.toUpperCase() : ext) : "");
    const mime = r.pick(mimes);
    const calls: string[][] = [];
    const exec = async (cmd: string, args: string[]) => {
      calls.push([cmd, ...args]);
      return cmd === "xdg-mime" ? { stdout: mime + "\n" } : { stdout: "" };
    };
    const notepad = (p: string) => calls.push(["notepad", p]);
    const open = new Function("window", "exec", "openInNotepad", "notify", "t", code + "\nreturn openInEditor;")(() => ({ platform }), exec, notepad, () => {}, (k: string) => k);
    await open(name);
    const ran = calls.filter((c) => c[0] !== "xdg-mime").map((c) => c[0]);
    const input = JSON.stringify({ seed: SEED, case: i, platform, name, mime, ran });
    if (platform === "macos") expect(ran, input).toEqual(["open"]);
    else if (platform === "windows") expect(ran, input).toEqual(["notepad"]);
    else expect(ran, input).toEqual(SAFE_MIMES.has(mime) && !RUNS.includes(ext) ? ["xdg-open"] : []);
  }
});

// --- 264cd15f: a typed remote folder is created as typed, a name ending in a space included.
test("a typed folder reaches create exactly as typed, and a blank one never does", () => {
  const method = grab(read("yuzora-new-space/main.js"), /\n  submit\(cx\) \{[\s\S]*?\n  \}/);
  const build = new Function("return { " + method.trim() + " };");
  forAll(2000, (r) => {
    const parts = [" ", "  ", "\t", "a", "b c", "~/x", "/srv/p", "文"];
    let s = "";
    for (let k = r.int(0, 5); k > 0; k--) s += r.pick(parts);
    return { s, state: r.pick(["idle", "error", "checking"]) };
  }, ({ s, state }) => {
    const made: string[] = [];
    const view = Object.assign(build(), { input: { value: () => s }, state, create: (f: string) => made.push(f) });
    view.submit({ spawn: (f: (cx: unknown) => unknown) => f({}) });
    expect(made).toEqual(s.trim() && state !== "checking" ? [s] : []);
  });
});

// --- d5b94a88: opening a chunk's edit box and using it unchanged keeps the chunk's lines, blank ones
// included, and whether its last line ends.
test("an edit used unchanged gives back the chunk's lines and its last line's end", () => {
  const source = read("yuzora-git-merge/main.js").replace(/^import [\s\S]*?;\n/gm, "").replace("export default class GitMerge", "class GitMerge");
  const GitMerge = new Function("View", source + "; return GitMerge;")(class {});
  forAll(3000, (r) => {
    const lines = Array.from({ length: r.int(0, 5) }, () => r.pick(["", "", " ", "x", "<<<", "a b"]));
    const ends = r.bool(0.7);
    if (!ends && lines.length && lines[lines.length - 1] === "") lines[lines.length - 1] = "last";
    return { lines, ends };
  }, ({ lines, ends }) => {
    const view = new GitMerge();
    let box = "";
    view.edit = { value: () => box, set_value: (v: string) => { box = v; }, focus() {} };
    view.session = { chunks: [{ index: 0, kind: "conflict", base: ["b"], ours: lines, theirs: ["t"], eol: { base: true, ours: ends, theirs: true } }] };
    view.choices = {};
    const cx = { notify() {}, spawn() {} };
    view.startEdit(0, cx);
    view.useEdit(cx);
    const c = view.session.chunks[0];
    expect(view.resultOf(c)).toEqual(lines);
    if (lines.length) expect(view.endsLine(c)).toBe(ends);
  });
});

// --- 4d30d2e3, 35a80e5e: the repo picker's keys.
type PickerCase = { list: { root: string }[]; loaded: boolean; pinned: boolean; current: string | null; keys: string[] };
function pickerRuns(gen: (r: Rng, list: { root: string }[]) => Omit<PickerCase, "list" | "keys">, check: (c: PickerCase, key: string, picked: boolean, arrowed: boolean) => void) {
  const src = read("yuzora-sidebar-git/main.js");
  const method = (name: string) => grab(src, new RegExp("\\n  " + name + "\\([^)]*\\) \\{[\\s\\S]*?\\n  \\}\\n")).trim();
  const build = new Function("props", "closeOverlay", "return { " + method("pickAt") + ", " + method("pickKey") + " };");
  forAll(3000, (r) => {
    const list = Array.from({ length: r.int(0, 4) }, (_, i) => ({ root: "/r/" + i }));
    const keys = Array.from({ length: r.int(1, 6) }, () => r.pick(["down", "up", "enter", "escape", "a"]));
    return { list, keys, ...gen(r, list) };
  }, (c) => {
    const picks: (string | null)[] = [];
    const view: any = Object.assign(build(() => ({ overlay: 1 }), () => {}), {
      picker: { pinned: c.pinned, current: c.current }, found: c.loaded ? { repos: c.list } : null, hi: undefined,
      pick: (root: string | null) => picks.push(root),
    });
    let arrowed = false;
    for (const key of c.keys) {
      const before = picks.length;
      view.pickKey({ key }, { stop_propagation() {}, notify() {} }, c.loaded ? c.list : []);
      if (key === "down" || key === "up") arrowed = true;
      check(c, key, picks.length > before, arrowed);
    }
  });
}
test("no key picks a repo before the picker's list has loaded", () => {
  pickerRuns((r, list) => {
    const pinned = r.bool();
    return { loaded: false, pinned, current: pinned && list.length ? list[0].root : null };
  }, (_c, _key, picked) => expect(picked).toBe(false));
});
test("Enter before any arrow leaves a pinned repo the list lacks pinned", () => {
  pickerRuns(() => ({ loaded: true, pinned: true, current: "/r/elsewhere" }), (_c, key, picked, arrowed) => {
    if (key === "enter" && !arrowed) expect(picked).toBe(false);
  });
});

// --- ea069137, 743501f4: what the Files sidebar says when a change fails. The cause comes first, in one toast line,
// without the call's name or a path's folders; a remote rename's own answers each get their sentence.
function failureReason() {
  const dir = "yuzora-sidebar-files/";
  const en = JSON.parse(read(dir + "i18n/en.json"));
  const t = (key: string, vars: Record<string, string> = {}) =>
    String(key.split(".").reduce((o: any, k) => o?.[k], en)).replace(/\{(\w+)\}/g, (_: string, k: string) => vars[k]);
  const code = read(dir + "failure.js").replace(/^import [\s\S]*?;\n/gm, "").replace(/^export (?=function|const)/gm, "");
  const { reason, LIMIT } = new Function("t", code + "\nreturn { reason, LIMIT };")(t);
  return { reason, LIMIT, t } as { reason: (e: unknown, at?: object) => string; LIMIT: number; t: typeof t };
}
const dirName = (r: Rng) => r.pick(["srv", "home", "tmp", "projects", "a b", "文件", "very-long-folder-name-for-a-path"]);
const filePath = (r: Rng) => "/" + Array.from({ length: r.int(1, 6) }, () => dirName(r)).join("/") + "/" + r.pick(["notes.txt", "x", "report.final.md"]);
test("a failed change is told in one toast line, without the call's name or the folders of a path", () => {
  const { reason, LIMIT } = failureReason();
  const causes = ["File exists (os error 17)", "Permission denied (os error 13)", "No space left on device (os error 28)", "Read-only file system (os error 30)", "No such file or directory (os error 2)", "File name too long (os error 63)", "Not a directory (os error 20)", "something odd happened"];
  forAll(3000, (r) => {
    const call = r.pick(["createFile", "createFolder", "rename", "trash", "list"]);
    const message = "\`yuzora:files." + call + "\`: cannot " + r.pick(["create", "rename", "list"]) + " " + filePath(r) + ": " + r.pick(causes);
    return { message, kind: r.pick(["new-file", "new-folder", "rename", "trash", "list", "copy"]), name: r.pick(["notes.txt", "x", "a-name-that-is-rather-long.txt"]), machine: r.pick([null, "lab", "a-machine-with-a-long-name"]) };
  }, ({ message, kind, name, machine }) => {
    const said = reason(new Error(message), { kind, name, machine });
    expect(said.length).toBeLessThanOrEqual(LIMIT);
    expect(said).not.toContain("yuzora:files");
    expect(said).not.toMatch(/\/(srv|home|tmp|projects)\//);
  });
});
test("a remote rename's answers say no rename, a copy, or a name left behind, whatever paths are around them", () => {
  const { reason, t } = failureReason();
  const answers: [string, string][] = [
    ["cannot rename {p}: Invalid cross-device link", "no_rename"],
    ["mv: cannot move '{p}' to '{q}': Cross-device link", "no_rename"],
    ["{p} was copied instead of renamed", "copied"],
    ["the old name {p} is left in place", "left"],
  ];
  forAll(2000, (r) => {
    const [form, key] = r.pick(answers);
    return { message: "\`yuzora:files.rename\`: " + form.replace("{p}", filePath(r)).replace("{q}", filePath(r)), key, machine: r.pick([null, "lab"]) };
  }, ({ message, key, machine }) => {
    expect(reason(new Error(message), { kind: "rename", name: "x", machine })).toBe(t("reason." + key).slice(0, 40));
  });
});

// --- 936c7f63: a pane someone named shows that name in its header, whatever runs in it.
test("a named pane's header shows its name, whatever runs in it", () => {
  const src = read("yuzora-shell-pane/main.js");
  const describe = new Function(grab(src, /^const base = .*;$/m) + "\n" + grab(src, /^export function describe\(p, tools, acp\) \{[\s\S]*?\n\}/m).replace(/^export /, "") + "\nreturn describe;")();
  const tools = [{ mod: "yuzora-editor", label: "Editor", icon: "e.svg" }];
  forAll(3000, (r) => {
    const named = r.bool();
    const word = () => r.pick(["", "zsh", "claude", "Editor", "notes", "名前", "build 2"]);
    const p: Record<string, unknown> = r.bool(0.4)
      ? { mod: r.pick(["yuzora-editor", "yuzora-other"]), title: word() || undefined }
      : { program: r.bool(0.8) ? { name: word(), agent: r.bool(), shell: r.bool(), icon: null } : undefined, title: word() || undefined, cwd: "/r/x", branch: "main" };
    if (named) p.name = r.pick(["api", "logs", "名前", "a b"]);
    return p;
  }, (p) => {
    if (p.name) expect(describe(p, tools).name).toBe(p.name);
  });
});

// --- ec90f8ed: the Files sidebar's path helpers. On Windows (C:\…, \\server\…) both slashes separate and a drive's
// root keeps its slash; anywhere else a \ is part of a name.
test("a path's parent and base split it at its last separator, which is \\ only in a Windows path", () => {
  const code = read("yuzora-sidebar-files/paths.js").replace(/^export /gm, "");
  const { join, parent, base } = new Function(code + "\nreturn { join, parent, base };")();
  const name = (r: Rng) => {
    let s = "";
    for (let k = r.int(1, 5); k > 0; k--) s += r.pick([..."ab.Z9 _-", "\u6587"]);
    return s;
  };
  forAll(3000, (r) => {
    if (r.bool()) {
      // Unix: a name may hold a backslash.
      const dir = "/" + Array.from({ length: r.int(0, 3) }, () => name(r) + (r.bool(0.3) ? "\\x" : "")).join("/");
      const leaf = name(r) + (r.bool(0.5) ? "\\" + name(r) : "");
      return { path: join(dir, leaf), dir: dir === "/" ? "/" : dir, leaf };
    }
    const root = r.pick(["C:", "d:", "\\\\server\\share"]);
    const parts = Array.from({ length: r.int(1, 4) }, () => name(r));
    const sep = () => r.pick(["\\", "/"]);
    const leaf = parts.pop()!;
    const dir = parts.length ? root + sep() + parts.join(sep()) : root.length === 2 ? root + "\\" : root;
    return { path: (dir.endsWith("\\") ? dir : dir + sep()) + leaf, dir, leaf };
  }, ({ path, dir, leaf }) => {
    expect(base(path)).toBe(leaf);
    expect(parent(path)).toBe(dir);
  });
});
