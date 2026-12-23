// The chat's modules without GPUI, for its tests: an element here accepts only the methods
// gpui-kit.d.ts declares, and refuses to be used twice, as herdr-shell does.
import { existsSync, readFileSync } from "node:fs";

const typings = readFileSync(new URL("../api/gpui-kit.d.ts", import.meta.url), "utf8");
export const methods = new Set([...typings.matchAll(/^    (\w+)<Self extends Element/gm)].map((m) => m[1]));
export type El = { tag: string; args: any[]; kids: any[]; on: Record<string, any>; props: Record<string, any>; used?: boolean };
const nodes = new WeakMap<object, El>();
const use = (kid: any) => {
  const n = nodes.get(kid);
  if (!n) return kid;
  if (n.used) throw Error("used twice: " + n.tag);
  n.used = true;
  return n;
};
export function element(tag: string, ...args: any[]): any {
  const node: El = { tag, args, kids: [], on: {}, props: {} };
  const el: any = new Proxy({}, { get: (_t, name: string) => {
    if (name === "when") return (cond: any, build: any) => { if (cond) build(el); return el; };
    if (!methods.has(name)) throw Error("no such method: " + name);
    return (...a: any[]) => {
      if (name === "child" || name === "content" || name === "trigger") node.kids.push(use(a[0]));
      else if (name === "children") node.kids.push(...[...a[0]].map(use));
      else if (name.startsWith("on_")) node.on[name === "on_action" ? "action:" + a[0] : name] = a.at(-1);
      else if (name === "hover") a[0](element("style"));
      else node.props[name] = a.length > 1 ? a : a[0];
      if (node.props.max_h !== undefined && "overflow_y_scrollbar" in node.props) throw Error("a max_h with overflow_y_scrollbar never scrolls: use scrollArea");
      return el;
    };
  } });
  nodes.set(el, node);
  return el;
}
export const all = (n: any): El[] => n?.kids ? [n, ...n.kids.flatMap(all)] : [];
export const tree = (el: any) => all(use(el));
export const words = (list: El[]) => list.flatMap((n) => [...n.kids.filter((k) => typeof k === "string"), ...(n.tag === "Shimmer" ? [n.args[1].text] : [])]);
export const by = (list: El[], id: string) => list.find((n) => n.props.id === id);

// The cards of a test about something else take input at once (Gate in ai-question.js).
export const openGate = (asks: any) => { asks.gate.up = asks.gate.open = asks.gate.click = () => true; };

// The app's zoom. A test that changes it puts it back.
export const zoom = { now: 1 };

// A thread's rows, in order (thread.js).
export const rowsOf = (list: any): any[] => [list.head, ...list.blocks, list.tail].flatMap((b) => b.rows);

export const state = () => {
  const on: Record<string, any> = {};
  let text = "";
  return { focused: 0, on: (e: string, f: any) => { on[e] = f; }, emit: (e: string) => on[e]?.({}, cx), value: () => text,
    set_value: (s: string) => { text = s; }, focus() { this.focused++; } };
};
// Time stands still until a test lets some of it pass: holds, delays and ways back run in their order.
let now = 0, waits: { at: number; f: () => void }[] = [];
const after = (ms: number, f: () => void) => { waits.push({ at: now + ms, f }); };
export const settle = async () => { for (let i = 0; i < 20; i++) await Promise.resolve(); };
export async function pass(ms: number) {
  const until = now + ms;
  await settle();
  for (;;) {
    const next = waits.filter((w) => w.at <= until).sort((a, b) => a.at - b.at)[0];
    if (!next) break;
    waits = waits.filter((w) => w !== next);
    now = next.at;
    next.f();
    await settle();
  }
  now = until;
}
export const cx: any = { notify() {}, stop_propagation() {}, focus_handle: () => ({ focus() {} }), timer: { after: (ms: number, f: any) => after(ms, () => f(cx)) } };
const make = (tag: string) => ({ new: (...a: any[]) => element(tag, ...a) });
// Read and run here rather than imported: a module mock would reach the other test files too.
const modules: Record<string, any> = {
  "gpui-kit": { div: () => element("div"), svg: (p: string) => {
    if (!existsSync(new URL("../defaults/mods/yuzora-chat/" + p.replace(/^.*?(?=icons\/)/, ""), import.meta.url))) throw Error("no such icon: " + p);
    return element("svg", p);
  }, image: (p: string) => element("image", p) },
  "gpui-base": { h_flex: () => element("h"), v_flex: () => element("v"), Input: make("Input"), TextView: { markdown: (id: string, s: string) => element("md", id).child(s), html: (id: string, s: string) => element("html", id).child(s) }, Textarea: make("Textarea"), Popover: make("Popover"), Popup: { new: (id: string, trigger: any) => element("Popup", id).child(trigger) },
    Scrollbar: { vertical: (id: string) => element("Scrollbar", id) }, InputState: { new: state },
    TextareaState: { new: () => ({ ...state(), set_auto_grow() {}, set_selected_range() {}, selected_range() { const n = this.value().length; return { start: n, end: n }; } }) }, ScrollHandle: { new: () => ({ scroll_to_item(i: number) { this.to = i; }, offset: () => ({ x: 0, y: 0 }), viewport_size: () => ({ width: 0, height: 0 }), content_size: () => ({ width: 0, height: 0 }) } as any) } },
  "herdr": { settings: () => ({ zoom: zoom.now, font_family: "Mono" }), run: null, terminals: null, terminalRows: null },
  "yuzora:core": { motion: () => ({}) },
  "yuzora:chat": Object.fromEntries(["ChatImage", "Spark", "Orbit", "Pulse", "Shimmer", "Chevron"].map((n) => [n, make(n)])),
  "./chatd.js": { sleep: (_cx: any, ms: number) => new Promise<void>((resolve) => after(ms, resolve)) },
};
export function load(name: string): any {
  if (modules[name]) return modules[name];
  const js = readFileSync(new URL("../defaults/mods/yuzora-chat/" + name, import.meta.url), "utf8");
  const names = [...js.matchAll(/^export (?:async )?(?:function|const|class) (\w+)/gm)].map((m) => m[1]);
  const body = js.replace(/^import \{([^}]*)\} from "([^"]+)";$/gm, (_m, list, from) => {
    const missing = list.split(",").map((s: string) => s.trim().split(" as ")[0]).filter((n: string) => !(n in load(from)));
    if (missing.length) throw Error(name + " imports " + missing + " from " + from);
    return "const {" + list.replace(/ as /g, ": ") + "} = load(" + JSON.stringify(from) + ");";
  }).replace(/^export /gm, "");
  return modules[name] = new Function("load", body + "\nreturn {" + names + "};")(load);
}
