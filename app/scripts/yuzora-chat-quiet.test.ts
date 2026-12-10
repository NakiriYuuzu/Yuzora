// defaults/mods/yuzora-chat/chatd.js keeps its connection through a quiet sidecar: herdr-shell's
// net gives up a read after 30 s, and the sidecar sends nothing while the agents are idle. Taken
// as closed, the chat reconnected every 30 s (#323): the thread blanked and jumped to its end.
import { expect, mock, test } from "bun:test";
import { readFile } from "node:fs/promises";

// The chat's tests mock herdr alike: bun keeps one module for them all, with the exports of
// the mock it took first.
mock.module("herdr", () => ({ appHome: () => "", hc: () => {}, window: () => null, run: () => {}, terminals: () => [], terminalRows: () => null }));
mock.module("yuzora:core", () => ({ programs: () => ({}), version: () => "" }));
mock.module("yuzora:chat", () => ({ serveHere: () => ({}) }));
const { Chatd } = await import("../defaults/mods/yuzora-chat/chatd.js");

const encode = (s: string) => new TextEncoder().encode(s);
const quiet = () => new Error("socket read failed: timed out");

// A socket whose reads give each step in turn: bytes, null (closed) or an error to throw.
function socket(steps: (Uint8Array | null | Error)[]) {
  return {
    read: async () => {
      const s = steps.shift();
      if (s instanceof Error) throw s;
      return s ?? null;
    },
  };
}

test("a read that gives up waiting doesn't end the connection", async () => {
  const c = new Chatd();
  c.alive = true;
  c.sock = socket([quiet(), encode('{"ev":'), quiet(), quiet(), encode('"live"}\n'), null]);
  expect(await c.line()).toEqual({ ev: "live" });
  expect(await c.line()).toBeNull();
});

test("before hello, a read that gives up still fails", async () => {
  const c = new Chatd();
  c.sock = socket([quiet()]);
  await expect(c.line()).rejects.toThrow("timed out");
});

test("a failed connection still ends it", async () => {
  for (const message of ["socket read failed: Connection reset by peer (os error 54)", "socket read failed: Operation timed out (os error 60)"]) {
    const c = new Chatd();
    c.alive = true;
    c.sock = socket([new Error(message)]);
    await expect(c.line()).rejects.toThrow(message);
  }
});

// chatd.js knows a read that gave up waiting by its message, which net.rs words: its timer ends
// the read with io::ErrorKind::TimedOut, which Rust writes as "timed out", in "socket read failed:
// …". Reworded in an upstream sync, the chat would take it for a failure and reconnect every 30 s.
test("net.rs still words a read that gave up as chatd.js reads it", async () => {
  const net = await readFile(new URL("../crates/herdr-shell/src/engine/quickjs/standard/net.rs", import.meta.url), "utf8");
  expect(net).toContain("Err(io::ErrorKind::TimedOut.into())");
  expect(net).toContain('format!("socket read failed: {error}")');
});
