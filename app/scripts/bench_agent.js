// A stand-in agent for bench.py --set chat. Its file name says which: pi.js, claude.js, codex.js or
// agy.js (the chat's sidecar knows `bun <name>.js` as that agent). It reports itself (7501 app=),
// draws its screen with that agent's input box, and writes its transcript where the sidecar looks
// for it: `turns` turns at once, then what the word in the file `phase` says, or `mode` without one:
//   working  a thought, a tool call, its result and a reply every `every` ms
//   stream   the same every 4 s, so the chat types each reply out
//   thinking  a message that nothing answers yet
//   running  one tool call that doesn't end
//   reply    one more reply that nobody asked for (the chat follows its end after a message), then idle
//   idle     nothing
// The same conversation for every agent, so they measure alike.
//   bun <agent>.js <mode> <turns> <every> [phase]
import { appendFileSync, closeSync, mkdirSync, openSync, readFileSync, writeFileSync, writeSync } from "node:fs";
import { basename, dirname } from "node:path";

const kind = basename(import.meta.path).replace(/\.js$/, "");
const [mode = "idle", turns = "300", every = "500", phaseFile = ""] = process.argv.slice(2);
const cwd = process.cwd();
const home = process.env.HOME;
const uuid = crypto.randomUUID();
const now = () => new Date().toISOString();
const line = (o) => JSON.stringify(o) + "\n";

const words = "the parser reads each row of the screen and joins the wrapped ones before it looks for a rule".split(" ");
const prose = (n, k) => Array.from({ length: n }, (_, i) => words[(i * 7 + k) % words.length]).join(" ");
// A reply as agents write them: a heading, prose, a list, code and a table. One that comes while the
// chat watches fits in its thread: the chat opens a taller one at its top and no longer follows the end.
const reply = (k) => k >= Number(turns) ? [
  `## Step ${k}`,
  prose(60, k) + ".",
  ...Array.from({ length: 3 }, (_, i) => `- **item ${i}**: ${prose(12, k + i)}`),
  "```ts\n" + Array.from({ length: 4 }, (_, i) => `const v${i} = read(rows[${i}], { col: ${i * 2} });`).join("\n") + "\n```",
].join("\n\n") : [
  `## Step ${k}`,
  prose(60, k) + ".",
  ...Array.from({ length: 4 }, (_, i) => `- **item ${i}**: ${prose(12, k + i)}`),
  "```ts\n" + Array.from({ length: 12 }, (_, i) => `const v${i} = read(rows[${i}], { col: ${i * 2} }); // ${prose(5, i)}`).join("\n") + "\n```",
  "| file | lines | note |\n| --- | --- | --- |\n" + Array.from({ length: 5 }, (_, i) => `| src/f${i}.ts | ${i * 40} | ${prose(4, i)} |`).join("\n"),
  prose(40, k + 3) + ".",
].join("\n\n");
const asked = (k) => `Turn ${k}: ${prose(20, k)}`;
const thought = (k) => prose(30, k);
const command = (k) => `rg -n "rows" src/f${k % 9}.ts`;
const output = (k) => Array.from({ length: 30 }, (_, i) => `src/f${k % 9}.ts:${i + 1}: ${prose(8, i)}`).join("\n");

// Each agent's transcript: where it is, how it starts, a turn the person asked, and the work in it: up to
// its tool call (call), and from the call's result on (done).
const agents = {
  pi() {
    const dir = `${home}/.pi/agent/sessions/--${cwd.replace(/^[/\\]/, "").replace(/[/\\:]/g, "-")}--`;
    const started = new Date(Date.now() + 1000);
    const msg = (message) => line({ type: "message", id: "m", parentId: "p", timestamp: now(), message });
    const usage = { input: 1200, output: 400, cacheRead: 52000, cacheWrite: 0, totalTokens: 53600 };
    return {
      file: `${dir}/${started.toISOString().replace(/[:.]/g, "-")}_bench.jsonl`,
      // The session starts after the process does: wait for the time in its name.
      wait: started - Date.now() + 50,
      head: () => line({ type: "session", version: 3, id: "bench", timestamp: started.toISOString(), cwd }) +
        line({ type: "model_change", id: "a", provider: "bench", modelId: "bench-model" }),
      user: (k) => msg({ role: "user", content: [{ type: "text", text: asked(k) }] }),
      call: (k) =>
        msg({ role: "assistant", content: [
          { type: "thinking", thinking: thought(k) },
          { type: "toolCall", id: `c${k}`, name: "bash", arguments: { command: command(k) } }],
          model: "bench-model", usage, stopReason: "toolUse" }),
      done: (k) =>
        msg({ role: "toolResult", toolCallId: `c${k}`, toolName: "bash", content: [{ type: "text", text: output(k) }], isError: false }) +
        msg({ role: "assistant", content: [{ type: "text", text: reply(k) }], model: "bench-model", usage, stopReason: "stop" }),
    };
  },
  claude() {
    // The running Claude names its conversation in sessions/<pid>.json.
    mkdirSync(`${home}/.claude/sessions`, { recursive: true });
    writeFileSync(`${home}/.claude/sessions/${process.pid}.json`, JSON.stringify({ pid: process.pid, sessionId: uuid, cwd, startedAt: Date.now() }));
    const at = (type, message, extra = {}) => line({ parentUuid: null, isSidechain: false, type, message, uuid: crypto.randomUUID(),
      timestamp: now(), sessionId: uuid, version: "2.1.339", cwd, ...extra });
    const said = (content, stop) => at("assistant", { model: "claude-bench", id: "msg_" + crypto.randomUUID(), type: "message",
      role: "assistant", content, stop_reason: stop,
      usage: { input_tokens: 1200, cache_creation_input_tokens: 372, cache_read_input_tokens: 52000, output_tokens: 400 } });
    return {
      file: `${home}/.claude/projects/${cwd.replace(/[^A-Za-z0-9]/g, "-")}/${uuid}.jsonl`,
      head: () => line({ type: "permission-mode", permissionMode: "default", sessionId: uuid }),
      user: (k) => at("user", { role: "user", content: asked(k) }, { origin: { kind: "human" } }),
      call: (k) =>
        said([{ type: "thinking", thinking: thought(k), signature: "x" }], "tool_use") +
        said([{ type: "tool_use", id: `toolu_${k}`, name: "Bash", input: { command: command(k), description: "Search the rows" } }], "tool_use"),
      done: (k) =>
        at("user", { role: "user", content: [{ tool_use_id: `toolu_${k}`, type: "tool_result", content: output(k), is_error: false }] }) +
        said([{ type: "text", text: reply(k) }], "end_turn"),
    };
  },
  codex() {
    const d = new Date();
    const day = `${d.getFullYear()}/${String(d.getMonth() + 1).padStart(2, "0")}/${String(d.getDate()).padStart(2, "0")}`;
    const at = (type, payload) => line({ timestamp: now(), type, payload });
    const passthrough = (kinds) => ({ turn_id: "t", content_item_kinds: kinds });
    return {
      file: `${home}/.codex/sessions/${day}/rollout-${d.toISOString().slice(0, 19).replace(/:/g, "-")}-${uuid}.jsonl`,
      // Codex keeps its rollout open: that is how the sidecar finds it.
      open: true,
      head: () => at("session_meta", { id: uuid, session_id: uuid, cwd, cli_version: "0.174.0" }),
      user: (k) =>
        at("event_msg", { type: "task_started", turn_id: `t${k}`, model_context_window: 428000 }) +
        at("turn_context", { turn_id: `t${k}`, cwd, model: "codex-bench" }) +
        at("response_item", { type: "message", role: "user", content: [{ type: "input_text", text: asked(k) }],
          internal_chat_message_metadata_passthrough: passthrough(["user.text"]) }),
      call: (k) =>
        at("response_item", { type: "reasoning", summary: [{ type: "summary_text", text: thought(k) }], encrypted_content: "x" }) +
        at("response_item", { type: "custom_tool_call", status: "completed", call_id: `call_${k}`, name: "exec",
          input: `text(await tools.exec_command({cmd:${JSON.stringify(command(k))},max_output_tokens:2000}));` }),
      done: (k) =>
        at("response_item", { type: "custom_tool_call_output", call_id: `call_${k}`, output: [
          { type: "input_text", text: "Script completed\nWall time 0.2 seconds\nOutput:\n" }, { type: "input_text", text: output(k) }] }) +
        at("response_item", { type: "message", role: "assistant", phase: "final_answer", content: [{ type: "output_text", text: reply(k), annotations: [] }] }) +
        at("event_msg", { type: "token_count", info: { last_token_usage: { input_tokens: 52000, cached_input_tokens: 48000, output_tokens: 400,
          total_tokens: 52400 }, model_context_window: 428000 } }) +
        at("event_msg", { type: "task_complete", turn_id: `t${k}`, last_agent_message: "done" }),
    };
  },
  agy() {
    let step = 0;
    const at = (o) => line({ step_index: step++, created_at: now(), ...o });
    return {
      file: `${home}/.gemini/antigravity-cli/brain/${uuid}/.system_generated/logs/transcript_full.jsonl`,
      // agy keeps its conversation's files open: that is how the sidecar finds it.
      open: true,
      head: () => "",
      user: (k) => at({ type: "USER_INPUT", source: "USER_EXPLICIT", status: "DONE",
        content: `<USER_REQUEST>\n${asked(k)}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nlocal time\n</ADDITIONAL_METADATA>` }),
      call: (k) =>
        at({ type: "PLANNER_RESPONSE", source: "MODEL", thinking: thought(k), tool_calls: [{ name: "run_command", args: { CommandLine: command(k) } }] }),
      done: (k) =>
        at({ type: "RUN_COMMAND", source: "MODEL", status: "DONE", content: output(k) }) +
        at({ type: "PLANNER_RESPONSE", source: "MODEL", model: "agy-bench", input_tokens: 1200, cache_read_tokens: 52000, output_tokens: 400, content: reply(k) }),
    };
  },
};
const agent = agents[kind]?.();
if (!agent) throw new Error(`no stand-in for ${kind}: name the script pi.js, claude.js, codex.js or agy.js`);

const out = (s) => process.stdout.write(s);
// The screen as that agent draws it: what was said, its status row while it works, its input box and
// the rows under it, on the last rows of the pane.
const SPIN = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏", STARS = "·✢✳✶✻✽";
const looks = {
  claude: (w) => ({ status: (n) => `${STARS[n % 6]} Crafting… (${Math.floor(n / 10)}s · ↓ ${n} tokens)`,
    box: ["", "─".repeat(w), "❯ ", "─".repeat(w), "  ⏵⏵ auto mode on (shift+tab to cycle)"], at: 2 }),
  codex: () => ({ status: (n) => `• Working (${Math.floor(n / 10)}s • esc to interrupt)`,
    box: ["", "", "› Ask Codex to do anything", "", "  codex-bench low · Context 88% left"], at: 2 }),
  pi: (w) => ({ status: (n) => ` ${SPIN[n % 10]} Working...`,
    box: ["", "─".repeat(w), "", "─".repeat(w), "~/work", "13.4%/400k (auto)" + "bench-model • low".padStart(w - 17)], at: 2 }),
  agy: (w) => ({ status: (n) => `${SPIN[n % 10]} Working...`,
    box: ["", "─".repeat(w), "> ", "─".repeat(w), "? for shortcuts" + "auto · Gemini Bench · low".padStart(w - 15)], at: 2 }),
};
let ticks = 0, busy = false;
// One write a frame: a read never finds half a screen.
const draw = (all) => {
  const w = process.stdout.columns || 100, h = process.stdout.rows || 40;
  const { status, box, at } = looks[kind](w), top = h - box.length;
  const row = `\x1b[${top};1H\x1b[2K${busy ? status(ticks) : ""}`;
  const rest = box.map((l, i) => `\x1b[${top + 1 + i};1H\x1b[2K${l}`).join("");
  out((all ? `\x1b[H\x1b[2J${kind} bench session` + rest : "") + row + `\x1b[${top + 1 + at};3H`);
};
process.stdout.on("resize", () => draw(true));
const say = (working) => {
  busy = working;
  out(`\x1b]7501;state=${working ? "working" : "idle"}:app=${kind === "agy" ? "antigravity" : kind}\x1b\\`);
  draw(true);
};
say(mode !== "idle");

if (agent.wait > 0) await Bun.sleep(agent.wait);
mkdirSync(dirname(agent.file), { recursive: true });
let fd = null;
const write = (s) => (fd === null ? appendFileSync(agent.file, s) : writeSync(fd, s));
writeFileSync(agent.file, agent.head());
if (agent.open) fd = openSync(agent.file, "a");
const work = (k) => agent.call(k) + agent.done(k);
for (let k = 0; k < Number(turns); k += 50) {
  let chunk = "";
  for (let j = k; j < Math.min(k + 50, Number(turns)); j++) chunk += agent.user(j) + work(j);
  write(chunk);
}
process.on("exit", () => fd !== null && closeSync(fd));

let k = Number(turns), phase = "idle", wrote = 0, asking = -1;
setInterval(() => {
  if (busy) { ticks++; draw(false); }
  let next = mode;
  try { next = readFileSync(phaseFile, "utf8").trim() || mode; } catch {}
  if (next !== phase) {
    if (phase === "running") write(agent.done(k++));
    phase = next;
    wrote = 0;
    if (phase === "thinking") write(agent.user(asking = k));
    if (phase === "running") write((asking === k ? "" : agent.user(k)) + agent.call(k));
    if (phase === "reply") write(work(k++));
    say(!["idle", "reply"].includes(phase));
  }
  const pace = { working: Number(every), stream: 4000 }[phase];
  if (!pace || Date.now() - wrote < pace) return;
  write(work(k++));
  wrote = Date.now();
}, 100);
