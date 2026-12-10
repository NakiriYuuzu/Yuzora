// defaults/mods/yuzora-chat/chatd.js turns the sidecar's lines into strings itself:
// Buffer read no bytes from a Uint8Array on Windows, so every line came out empty and the
// chat stayed on "Starting the chat service…".
import { expect, mock, test } from "bun:test";

// The chat's tests mock herdr alike: bun keeps one module for them all, with the exports of
// the mock it took first.
mock.module("herdr", () => ({ appHome: () => "", hc: () => {}, window: () => null, run: () => {}, terminals: () => [], terminalRows: () => null }));
mock.module("yuzora:core", () => ({ programs: () => ({}), version: () => "" }));
mock.module("yuzora:chat", () => ({ serveHere: () => ({}) }));
const { Chatd, utf8 } = await import("../defaults/mods/yuzora-chat/chatd.js");

const encode = (s: string) => new TextEncoder().encode(s);

test("decodes what UTF-8 encodes, across the 8192-byte pieces it is built from", () => {
  const texts = [
    "",
    '{"hello":"yzc/1","version":"0.1.8"}',
    "中文 é 😀 \u0000 \t \"quoted\" \\ é",
    // A three- and a four-byte character straddling 8192 and 16384.
    "a".repeat(8191) + "中" + "b".repeat(8190) + "😀" + "c",
    "你好🙂".repeat(5000),
  ];
  for (const text of texts) expect(utf8(encode(text))).toBe(text);
});

test("decodes a view into a larger buffer", () => {
  const all = encode('xx{"a":"中文"}yy');
  expect(utf8(all.subarray(2, all.length - 2))).toBe('{"a":"中文"}');
});

test("line() returns each line however the reads split it", async () => {
  const lines = ['{"hello":"yzc/1"}', '{"id":1,"text":"中文 😀 é"}', '{"ev":"live"}'];
  const bytes = encode(lines.map((l) => l + "\n").join(""));
  for (let cut = 1; cut < bytes.length; cut++) {
    const reads = [bytes.slice(0, cut), bytes.slice(cut)];
    const c = new Chatd();
    c.sock = { read: async () => reads.shift() ?? null };
    const got = [];
    for (let m = await c.line(); m; m = await c.line()) got.push(m);
    expect(got).toEqual(lines.map((l) => JSON.parse(l)));
  }
});
