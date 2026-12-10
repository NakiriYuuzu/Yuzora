// The connection to yuzora-chatd. Starts it under herdr-core when it isn't running (a child
// of this Yuzora executable, crates/yuzora-chat; on Windows, inside the app, which says where
// it listens), then keeps one socket: requests answer by id, everything else is an event.
import net from "net";
import * as fs from "fs/promises";
import { appHome, hc, window } from "herdr";
import { programs, version } from "yuzora:core";
import { serveHere } from "yuzora:chat";

const PROTOCOL = "yzc/1";
// What a read says when it gave up waiting (herdr-shell's net: 30 s), not when the connection failed.
const QUIET = /^socket read failed: timed out$/;

export const sleep = (cx, ms) => new Promise((resolve) => cx.timer.after(ms, () => resolve()));

export function hash(s) {
  let h = 5381;
  for (const c of s) h = ((h * 33) ^ c.charCodeAt(0)) >>> 0;
  return h;
}

// The pieces of one line, as one array.
function join(parts) {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

// A line's UTF-8 as a string. Not Buffer: on Windows it reads no bytes from a Uint8Array
// (quickjs-jit's Windows bindings declare size_t as 32 bits), so every line came out empty.
export function utf8(bytes) {
  let latin1 = "";
  for (let i = 0; i < bytes.length; i += 8192) latin1 += String.fromCharCode.apply(null, bytes.subarray(i, i + 8192));
  return decodeURIComponent(escape(latin1));
}

export class Chatd {
  constructor() {
    this.sock = null;
    this.buf = new Uint8Array(0);
    this.held = [];
    this.next = 0;
    this.waiting = new Map();
    this.alive = false;
  }

  dir() { return appHome() + "/yuzora-chat"; }

  async info() {
    try { return JSON.parse(await fs.readFile(this.dir() + "/chatd.json", "utf8")); } catch { return null; }
  }

  // The next line the sidecar sent, as JSON; null when it closed. buf is what is left of
  // the last read; a line longer than a read waits in held, and is joined once it ends,
  // so each byte is copied and searched once however long the line.
  async line() {
    for (;;) {
      const nl = this.buf.indexOf(10);
      if (nl >= 0) {
        let bytes = this.buf.subarray(0, nl);
        if (this.held.length) {
          bytes = join([...this.held, bytes]);
          this.held = [];
        }
        this.buf = this.buf.subarray(nl + 1);
        try { return JSON.parse(utf8(bytes)); } catch { continue; }
      }
      if (this.buf.length) this.held.push(this.buf);
      const chunk = await this.read();
      if (!chunk) return null;
      this.buf = chunk;
    }
  }

  // The next read; null when the sidecar closed. The sidecar sends nothing while the agents
  // are idle, so a read that gives up waiting is a quiet connection, not a closed one: read
  // again. Taken as closed, the chat reconnected every 30 s, blanking the thread, scrolling it
  // to the end and, put away, taking the keyboard from the terminal. Hello keeps the time limit.
  async read() {
    for (;;) {
      try {
        return await this.sock.read(1 << 16);
      } catch (e) {
        if (!this.alive || !QUIET.test(String(e?.message ?? e))) throw e;
      }
    }
  }

  async connect(info) {
    const sock = await net.connect("127.0.0.1", info.port);
    this.sock = sock;
    this.buf = new Uint8Array(0);
    this.held = [];
    await sock.write(JSON.stringify({ hello: PROTOCOL, token: info.token }) + "\n");
    const hello = await this.line();
    if (!hello || hello.hello !== PROTOCOL) { sock.close(); this.sock = null; throw new Error("the chat service refused the connection"); }
  }

  async start() {
    const { app, hc: core } = programs();
    if (!app) throw new Error("couldn't find the Yuzora executable");
    // One sidecar per app home: Herdr and Yuzora on the same core each start their own.
    const name = "yuzora-chatd-" + hash(appHome()).toString(16);
    await fs.mkdir(this.dir(), { recursive: true });
    await hc(["kill", name]).catch(() => {});
    await hc(["rm", name]).catch(() => {});
    // Without a core of its own to name, the sidecar looks for hc as the app does.
    const r = await hc(["run", "--bg", "--json", "--no-parent", "--name", name, "--label", "app=yuzora-chat",
      "--cwd", appHome(), "--", app, "--yuzora-chatd", ...(core ? ["--hc", core] : []), "--state", this.dir(),
      "--idle-exit", "600"]);
    if (r.code !== 0) {
      const why = (r.stderr || r.stdout || "").trim();
      throw new Error("couldn't start the chat service" + (why ? ": " + why : ` (hc run exited ${r.code})`));
    }
  }

  // Connects, starting the sidecar if needed; then reads until it closes, handing events to onEvent.
  async open(cx, onEvent, onClose) {
    if (window()?.platform === "windows") {
      // It runs inside the app (a child would open a console window, and herdr-core may run
      // in WSL, out of a Windows program's reach), which says where: chatd.json may be another run's.
      await this.connect(serveHere());
    } else {
      let info = await this.info();
      let ok = false;
      // One from another version of Yuzora (before an update) is replaced.
      if (info && info.version === version()) { try { await this.connect(info); ok = true; } catch {} }
      if (!ok) {
        const before = info?.token;
        await this.start();
        let why = "";
        for (let i = 0; i < 50 && !ok; i++) {
          await sleep(cx, 100);
          info = await this.info();
          if (!info || info.token === before) continue;
          try { await this.connect(info); ok = true; } catch (e) { why = e?.message ?? String(e); }
        }
        if (!ok) throw new Error("the chat service didn't answer" + (why ? ": " + why : ""));
      }
    }
    this.alive = true;
    cx.spawn(async () => {
      for (;;) {
        const msg = await this.line().catch(() => null);
        if (!msg) break;
        const w = msg.id != null ? this.waiting.get(msg.id) : null;
        if (w) { this.waiting.delete(msg.id); w(msg); } else onEvent(msg);
      }
      this.alive = false;
      try { this.sock?.close(); } catch {}
      this.sock = null;
      for (const w of this.waiting.values()) w({ error: "the chat service closed" });
      this.waiting.clear();
      onClose();
    });
  }

  call(op, params = {}) {
    if (!this.alive) return Promise.resolve({ error: "not connected" });
    const id = ++this.next;
    return new Promise((resolve) => {
      this.waiting.set(id, resolve);
      this.sock.write(JSON.stringify({ id, op, ...params }) + "\n").catch(() => {
        this.waiting.delete(id);
        resolve({ error: "the chat service closed" });
      });
    });
  }
}
