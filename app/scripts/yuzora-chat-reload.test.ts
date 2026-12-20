import { expect, mock, test } from "bun:test";

mock.module("yuzora:chat", () => ({ serveHere: () => ({}) }));
const { Chatd } = await import("../defaults/mods/yuzora-chat/chatd.js");

test("an event delivered to a retired view closes that socket without waking it", async () => {
  const chat = new Chatd();
  let task, closed = 0, wake = 0;
  chat.connect = async () => { chat.sock = { close: () => closed++ }; };
  chat.line = async () => ({ ev: "live" });
  const cx = { spawn: (run: () => Promise<void>) => { task = run(); } };
  await chat.open(cx, () => {
    throw new TypeError("this cx belongs to a build of the script that was reloaded or closed");
  }, () => wake++);
  await task;
  expect([closed, wake, chat.alive, chat.sock]).toEqual([1, 0, false, null]);
});
