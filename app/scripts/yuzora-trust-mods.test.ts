// yuzora(L2c): the default mods that run git themselves (changes, files,
// worktree, spaces) run none of the programs an untrusted repo's own config
// names, and run as before once it is trusted. git is real (a fixture repo
// with a clean and a smudge filter and an fsmonitor hook); yuzora:git's
// answer (status().trust) is stubbed.
// Run: bun test scripts/yuzora-trust-mods.test.ts
import { test, expect, afterAll } from "bun:test";
import { readFile, mkdtemp, rm, writeFile, chmod, mkdir, utimes, realpath, readdir } from "node:fs/promises";
import { existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const mods = new URL("../defaults/mods/", import.meta.url);
const read = (mod: string) => readFile(new URL(`${mod}/main.js`, mods), "utf8");

// Every name a mod imports, each given a stub (or a do-anything element).
const element: any = new Proxy(function () {}, { get: () => element, apply: () => element });
async function load(mod: string, cls: string, stubs: Record<string, unknown>) {
  const src = await read(mod);
  const names = [...src.matchAll(/^import\s*\{([^}]*)\}\s*from/gm)].flatMap((m) => m[1].split(",").map((s) => s.trim().split(/\s+as\s+/).pop()!).filter(Boolean));
  const body = src.replace(/^import .*;\n/gm, "").replace(`export default class ${cls}`, `class ${cls}`).replace(/^export /gm, "");
  return new Function(...names, `${body}; return ${cls};`)(...names.map((n) => (n in stubs ? stubs[n] : n === "View" ? class {} : element)));
}

// A repo whose own config runs programs, each leaving ran-<name> behind.
const base = await realpath(await mkdtemp(join(tmpdir(), "yuzora-l2c-")));
const home = join(base, "home"), repo = join(base, "repo");
const env = { ...process.env, HOME: home, GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: join(home, ".gitconfig") };
function git(args: string[], cwd = repo) {
  const p = Bun.spawnSync(["git", ...args], { cwd, env });
  if (p.exitCode !== 0) throw new Error(`git ${args.join(" ")}: ${p.stderr}`);
}
await mkdir(home, { recursive: true });
await mkdir(repo, { recursive: true });
await writeFile(join(home, ".gitconfig"), "[user]\n\tname = t\n\temail = t@t\n[commit]\n\tgpgsign = false\n[init]\n\tdefaultBranch = main\n");
git(["init", "-q"]);
await writeFile(join(repo, "a.txt"), "1\n");
git(["add", "a.txt"]);
git(["commit", "-qm", "one"]);
// An uncommitted change: every status hashes it again (the clean filter runs).
await writeFile(join(repo, "a.txt"), "2\n");
for (const [key, name, then] of [["filter.evil.clean", "clean", "cat"], ["filter.evil.smudge", "smudge", "cat"], ["core.fsmonitor", "fsmonitor", "exit 1"]]) {
  await writeFile(join(base, `${name}.sh`), `#!/bin/sh\ntouch '${join(base, `ran-${name}`)}'\n${then}\n`);
  await chmod(join(base, `${name}.sh`), 0o755);
  git(["config", key, join(base, `${name}.sh`)]);
}
await writeFile(join(repo, ".git/info/attributes"), "*.txt filter=evil\n");
// A linked checkout, for Remove worktree.
const linked = join(base, "linked");
git(["worktree", "add", "-q", "-b", "linked", linked]);
const KEYS = ["core.fsmonitor", "filter.evil.clean", "filter.evil.smudge"];
afterAll(() => rm(base, { recursive: true, force: true }));

// A new mtime too, whatever a status before wrote to the index.
const touch = () => utimes(join(repo, "a.txt"), 1_600_000_000, 1_600_000_000);
async function ran() {
  const names = (await readdir(base)).filter((n) => n.startsWith("ran-"));
  await Promise.all(names.map((n) => rm(join(base, n))));
  return names.map((n) => n.slice(4)).sort();
}

// herdr's exec, run here, and what it was asked. `trusted` may be asked
// each time: a repo's config can gain a program after a mod read the answer.
function world(trusted: boolean | (() => boolean)) {
  const calls: string[][] = [], opened: unknown[][] = [];
  const exec = async (command: string, args: string[], o: { cwd?: string } = {}) => {
    calls.push([command, ...args]);
    const p = Bun.spawn([command, ...args], { cwd: o.cwd, env, stdout: "pipe", stderr: "pipe" });
    const [code, stdout, stderr] = await Promise.all([p.exited, new Response(p.stdout).text(), new Response(p.stderr).text()]);
    return { code, stdout, stderr };
  };
  const stubs = {
    exec,
    gitOpen: async (cwd: string, on: string | null) => (opened.push([cwd, on]), { id: `:${cwd}` }),
    gitStatus: async () => ((typeof trusted === "function" ? trusted() : trusted) ? { branch: "main" } : { branch: "main", trust: KEYS }),
    tr: (key: string, vars: { keys?: string } = {}) => `${key} (${vars.keys})`,
    spaces: () => [{ id: "s1", active: true, folder: repo, machine: null, tabs: [] }],
    panes: () => [],
    focused: () => null,
    watchFolder: async () => { throw new Error("no folder watch here"); },
    readTextFile: async () => null,
    appHome: () => join(home, ".config/yuzora"),
    theme: () => ({}),
    settings: () => ({}),
    window: () => ({ platform: process.platform === "win32" ? "windows" : process.platform }),
    home: () => home,
    InputState: { new: () => ({ on() {}, value: () => "", set_value() {}, focus() {} }) },
  };
  const tasks: Promise<unknown>[] = [];
  // A task says when it is done, and a sleep waits on the clock: Changes and Files wait on a shared git status (upstream 0.1.18).
  const spawn = (fn: (cx: unknown) => Promise<unknown>) => {
    let done = false;
    const task = fn(cx);
    tasks.push(task);
    task.then(() => { done = true; }, () => { done = true; });
    return { is_done: () => done };
  };
  const cx: any = { focus_handle: () => ({ focus() {} }), timer: { every() {}, after() {} }, notify() {}, stop_propagation() {}, spawn, sleep: (ms: number) => new Promise((wake) => setTimeout(wake, ms)) };
  const settle = async () => { while (tasks.length) await tasks.shift(); };
  // Only these read refs and nothing else (docs/beta2/git.md, outside yuzora:git).
  const refsOnly = () => calls.filter((c) => c[0] === "git").every((c) => c[1] === "rev-parse" && ["--show-toplevel", "--path-format=absolute"].includes(c[2]));
  return { stubs, calls, opened, cx, settle, refsOnly };
}

test("Changes: an untrusted folder shows the note, runs no status, diff or commit", async () => {
  await touch();
  await ran();
  const w = world(false);
  const Changes = await load("changes", "Changes", w.stubs);
  const view = new Changes();
  view.init({}, w.cx);
  await w.settle();
  expect(view.error).toBe(`untrusted (${KEYS.join(", ")})`);
  expect(view.files).toEqual([]);
  expect(w.opened).toEqual([[repo, null]]);
  view.message = "a message";
  view.commit(w.cx);
  await w.settle();
  expect(w.refsOnly()).toBe(true);
  expect(await ran()).toEqual([]);
});

test("Changes: a trusted folder lists and diffs as before", async () => {
  await touch();
  await ran();
  const w = world(true);
  const Changes = await load("changes", "Changes", w.stubs);
  const view = new Changes();
  view.init({}, w.cx);
  await w.settle();
  expect(view.error).toBe(null);
  expect(w.calls.some((c) => c[1] === "--no-optional-locks" && c.includes("status"))).toBe(true);
  // The clean filter ran: the fixture is a real one.
  expect(await ran()).toContain("clean");
});

// The answer read on a refresh can be stale by the time a diff or a commit
// runs git (`git lfs install --local` adds a clean and a smudge filter): each
// asks again first.
test("Changes: a diff and a commit ask again before they run git", async () => {
  await touch();
  await ran();
  let trusted = true;
  const w = world(() => trusted);
  const Changes = await load("changes", "Changes", w.stubs);
  const view = new Changes();
  view.init({}, w.cx);
  await w.settle();
  expect(view.files.map((f: { path: string }) => f.path)).toEqual(["a.txt"]);
  expect(await ran()).toContain("clean");
  trusted = false;
  await touch();
  const from = w.calls.length;
  view.open = null;
  view.pick("a.txt", w.cx);
  await w.settle();
  expect(view.rows.map((r: { text: string }) => r.text)).toEqual([`untrusted (${KEYS.join(", ")})`]);
  view.message = "a message";
  view.commit(w.cx);
  await w.settle();
  expect(w.calls.slice(from).filter((c) => c[0] === "git").every((c) => c[1] === "rev-parse" && c[2] === "--show-toplevel")).toBe(true);
  expect(await ran()).toEqual([]);
  expect(view.note).toContain(`untrusted (${KEYS.join(", ")})`);
});

// yuzora(L2): a refresh asks once, the diff it opens on its own included (the
// refresh asked before its own status and diff); a diff the person picks asks again.
test("Changes: a refresh asks once, a picked diff asks again", async () => {
  await touch();
  await ran();
  const w = world(true);
  const Changes = await load("changes", "Changes", w.stubs);
  const view = new Changes();
  view.init({}, w.cx);
  await w.settle();
  expect(view.open).toBe("a.txt");
  expect(view.rows.length).toBeGreaterThan(0);
  expect(w.opened).toEqual([[repo, null]]);
  view.open = null;
  view.pick("a.txt", w.cx);
  await w.settle();
  expect(w.opened).toEqual([[repo, null], [repo, null]]);
});

// Changes and Files share one git status per repo for 10 s (upstream 0.1.18). A folder that waits for trust gets
// none of a status run before: no files, no marks, and no status of its own.
test("Changes and Files: a status shared while trusted is neither shown nor run again once the folder waits", async () => {
  await touch();
  await ran();
  let trusted = true;
  const w = world(() => trusted);
  const changes = new (await load("changes", "Changes", w.stubs))(), files = new (await load("files", "Files", w.stubs))();
  changes.init({}, w.cx);
  files.init({}, w.cx);
  await w.settle();
  expect(changes.files.map((f: { path: string }) => f.path)).toEqual(["a.txt"]);
  expect(Object.keys(files.marks)).toEqual([`${repo}/a.txt`]);
  // A status newer than the one Changes showed: Changes may take it as it is.
  files.refresh(w.cx);
  await w.settle();
  trusted = false;
  await touch();
  await ran();
  const from = w.calls.length;
  changes.refresh(w.cx);
  files.refresh(w.cx);
  await w.settle();
  expect(changes.files).toEqual([]);
  expect(changes.error).toBe(`untrusted (${KEYS.join(", ")})`);
  expect(files.marks).toEqual({});
  expect(files.untrusted).toBe(`untrusted (${KEYS.join(", ")})`);
  expect(w.calls.slice(from).filter((c) => c[0] === "git").every((c) => c[1] === "rev-parse" && c[2] === "--show-toplevel")).toBe(true);
  expect(await ran()).toEqual([]);
});

test("Files: an untrusted folder lists its files without marks and says why", async () => {
  await touch();
  await ran();
  const w = world(false);
  const Files = await load("files", "Files", w.stubs);
  const view = new Files();
  view.init({}, w.cx);
  await w.settle();
  expect(view.entries.get("")?.map((e: { name: string }) => e.name)).toContain("a.txt");
  expect(view.marks).toEqual({});
  expect(view.untrusted).toBe(`untrusted (${KEYS.join(", ")})`);
  expect(w.refsOnly()).toBe(true);
  expect(await ran()).toEqual([]);
});

test("Files: when trust can't be told, no marks and no note", async () => {
  await touch();
  await ran();
  const w = world(true);
  const Files = await load("files", "Files", { ...w.stubs, gitStatus: async () => { throw new Error("git couldn't run"); } });
  const view = new Files();
  view.init({}, w.cx);
  await w.settle();
  expect(view.marks).toEqual({});
  expect(view.untrusted).toBe(null);
  expect(view.error).toBe(null);
  expect(await ran()).toEqual([]);
});

test("Files: a trusted folder marks changed files as before", async () => {
  await touch();
  await ran();
  const w = world(true);
  const Files = await load("files", "Files", w.stubs);
  const view = new Files();
  view.init({}, w.cx);
  await w.settle();
  expect(view.untrusted).toBe(null);
  expect(Object.keys(view.marks)).toEqual([`${repo}/a.txt`]);
  expect(await ran()).toContain("clean");
});

async function worktree(trusted: boolean | (() => boolean), p: Record<string, unknown>) {
  const w = world(trusted);
  const runs: unknown[][] = [], closed: unknown[][] = [];
  const Worktree = await load("worktree", "Worktree", { ...w.stubs, props: () => p, run: (...a: unknown[]) => runs.push(a), closeOverlay: (...a: unknown[]) => closed.push(a) });
  const view = new Worktree();
  view.init({}, w.cx);
  await w.settle();
  return { view, w, runs, closed };
}

for (const action of ["remove", "new", "open"]) {
  test(`Worktree ${action}: an untrusted folder says so and runs nothing but rev-parse`, async () => {
    await touch();
    await ran();
    const { view, w, runs } = await worktree(false, { folder: repo, action, branch: action === "new" ? "feat" : undefined });
    expect(view.untrusted).toBe(`untrusted (${KEYS.join(", ")})`);
    expect(view.repo?.top).toBe(repo);
    // Enter (or a branch in the props) does nothing.
    view.text = "feat";
    await view.work(w.cx);
    await w.settle();
    expect(runs).toEqual([]);
    expect(w.refsOnly()).toBe(true);
    expect(await ran()).toEqual([]);
  });
}

// The dialog read the answer when it opened; Enter asks again. Remove is for a linked checkout: on the main one
// Enter does nothing at all (upstream 0.1.18).
for (const action of ["remove", "new"]) {
  test(`Worktree ${action}: Enter asks again before it runs git`, async () => {
    await touch();
    await ran();
    let trusted = true;
    const { view, w, runs, closed } = await worktree(() => trusted, { folder: action === "remove" ? linked : repo, action });
    expect(view.repo?.linked).toBe(action === "remove");
    expect(view.untrusted).toBe(undefined);
    await ran();
    trusted = false;
    await touch();
    const from = w.calls.length;
    view.text = "feat";
    await view.work(w.cx);
    await w.settle();
    expect(view.untrusted).toBe(`untrusted (${KEYS.join(", ")})`);
    // The dialog stays open, saying why.
    expect(closed).toEqual([]);
    expect(runs).toEqual([]);
    expect(w.calls.slice(from)).toEqual([]);
    expect(await ran()).toEqual([]);
  });
}

test("Worktree: a trusted folder creates and reads as before", async () => {
  await touch();
  await ran();
  const removing = await worktree(true, { folder: repo, action: "remove" });
  expect(removing.view.untrusted).toBe(undefined);
  expect(removing.w.calls.some((c) => c.includes("status"))).toBe(true);
  expect(await ran()).toContain("clean");
  const { view, runs } = await worktree(true, { folder: repo, action: "new", branch: "feat" });
  expect(view.error).toBe("");
  expect(runs[0]?.[0]).toBe("space.new");
  // The checkout ran the smudge filter: the fixture is a real one.
  expect(await ran()).toContain("smudge");
  git(["worktree", "remove", "--force", join(home, ".herdr/worktrees/repo/feat")]);
  git(["branch", "-D", "feat"]);
});

test("Spaces: branch and ahead/behind come from yuzora:shell, never git status", async () => {
  await touch();
  await ran();
  const w = world(false);
  const asked: unknown[][] = [];
  const Spaces = await load("spaces", "Spaces", { ...w.stubs, gitStatus: async (...a: unknown[]) => (asked.push(a), { branch: "topic", upstream: "origin/topic", ahead: 2, behind: 1, changed: null, conflicted: null }) });
  const view = new Spaces();
  Object.assign(view, { git: {}, checked: {}, unsure: new Set(), watching: new Map() });
  const key = JSON.stringify([null, repo]);
  await view.check(key, w.cx);
  expect(asked).toEqual([[repo, { on: null }]]);
  expect(view.git[key]).toMatchObject({ name: "repo", branch: "topic", ahead: 2, behind: 1, linked: false });
  expect(w.refsOnly()).toBe(true);
  expect(await ran()).toEqual([]);
  // Not a repo: remembered as none, not asked again on the fallback.
  const none = await load("spaces", "Spaces", { ...w.stubs, gitStatus: async () => null });
  const other = Object.assign(new none(), { git: {}, checked: {}, unsure: new Set(), watching: new Map() });
  await other.check(key, w.cx);
  expect(other.git[key]).toBe(null);
  expect(other.unsure.size).toBe(0);
});

test("each mod's untrusted note is in its strings", async () => {
  for (const mod of ["changes", "files", "worktree"]) {
    const en = JSON.parse(await readFile(new URL(`${mod}/i18n/en.json`, mods), "utf8"));
    for (const [, k] of (await read(mod)).matchAll(/\btr\("([\w.]+)"/g)) {
      expect(en[k]).toContain("{keys}");
    }
  }
});

// Mods can't share a file: each carries the same question.
test("each mod asks yuzora:git the same way", async () => {
  const fn = (src: string) => src.match(/\nasync function untrusted\([\s\S]*?\n}\n/)?.[0];
  const [first, ...rest] = await Promise.all(["changes", "files", "worktree"].map(read));
  expect(fn(first)).toContain("(await gitStatus((await gitOpen(cwd, on ?? null)).id)).trust ?? null");
  for (const src of rest) expect(fn(src)).toBe(fn(first));
});

// A new place a default mod runs git (an upstream sync) needs a look: is it
// refs only, or does it wait for trust? See docs/beta2/git.md. Counted: each
// `exec("git", …)`, and each call of a mod's own helper that is one (a
// function whose first line runs it, or `name = (…) => exec("git", …)`).
test("the default mods run git only where it was looked at", async () => {
  const seen: Record<string, number> = {};
  for (const entry of await readdir(mods, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    // Every file of a mod: sheet-side (0.1.20) runs its git in spaces.js and menus.js.
    for (const js of (await readdir(new URL(`${entry.name}/`, mods))).filter((n) => n.endsWith(".js")).sort()) {
      const at = js === "main.js" ? entry.name : `${entry.name}/${js}`;
      const src = await readFile(new URL(`${entry.name}/${js}`, mods), "utf8");
      const n = (src.match(/exec\(\s*"git"/g) ?? []).length;
      if (n) seen[at] = n;
      for (const [, a, b] of src.matchAll(/function\s+(\w+)\s*\([^)]*\)\s*\{\n[^\n]*exec\(\s*"git"|(\w+)\s*=\s*(?:async\s*)?\([^)]*\)\s*=>\s*exec\(\s*"git"/g)) {
        const name = a ?? b;
        seen[`${at} ${name}()`] = (src.match(new RegExp(`(?<![\\w.]|function )${name}\\(`, "g")) ?? []).length;
      }
    }
  }
  expect(seen).toEqual({ changes: 5, "changes git()": 4, files: 2, menu: 2, "menu checkout()": 1, "sheet-side/menus.js": 2, "sheet-side/spaces.js": 2, spaces: 2, worktree: 1, "worktree git()": 16 });
});
