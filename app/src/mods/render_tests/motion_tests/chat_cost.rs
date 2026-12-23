//! What the chat costs to draw, in instructions, which the machine's load doesn't change. Everything is real but the
//! service, the window's platform and the text shaper: the mod's script, what it describes, layout and paint.
//!   cargo test --locked --release -p herdr-app chat_cost -- --ignored --nocapture
//! YUZORA_CHAT_MOD=<folder> puts that folder's .js files over the shipped mod's, to compare two of them.
use super::*;

const MAIN: &str = r###"
import { setShared, shared } from "herdr";
import Chat from "./mods/yuzora-chat/main.js";
const words = "the parser reads each row of the screen and joins the wrapped ones before it looks for a rule".split(" ");
const prose = (n, k) => Array.from({ length: n }, (_, i) => words[(i * 7 + k) % words.length]).join(" ");
const reply = (k) => ["## Step " + k, prose(60, k) + ".", ...Array.from({ length: 3 }, (_, i) => "- **item " + i + "**: " + prose(12, k + i)),
  "```ts\n" + Array.from({ length: 4 }, (_, i) => "const v" + i + " = read(rows[" + i + "], { col: " + i * 2 + " });").join("\n") + "\n```"].join("\n\n");
const turn = (k) => [{ k: "user", t: "Turn " + k + ": " + prose(20, k) }, { k: "thinking", t: prose(30, k), t0: 0, t1: 900 },
  { k: "tools", tools: [{ kind: "run", name: "Bash", run: "Running", done: "Ran", detail: "rg -n rows src", s: "ok", t0: 0, t1: 700 }] },
  { k: "assistant", t: reply(k) }].map((e, n) => ({ ...e, i: 4 * k + n }));
export default class Cost extends Chat {
  legacyView() { return true; }
  target() { return "t1"; }
  pane() { return null; }
  isShown() { return true; }
  canSend() { return true; }
  program() { return "claude"; }
  async run(cx) {
    let ms = 0, k = 15;
    const start = Date.now();
    Date.now = () => start + ms;
    const every = (step, act) => { const next = (cx) => { act(cx); cx.timer.after(step, next); }; cx.timer.after(step, next); };
    every(10, () => { ms += 10; });
    this.acx = cx;
    this.chatd = { alive: true, call: async () => ({}), close() {} };
    this.conn = "ready";
    this.shown = true;
    this.want = this.watching = this.inputFor = "t1";
    const entries = Array.from({ length: k }, (_, n) => turn(n)).flat();
    const mode = shared("mode");
    this.apply({ terminal: "t1", session: "s", agent: "claude", model: "bench", working: mode === "working", entries, total: entries.length, usage: { ctx: 53000, window: 200000 } });
    this.redraw(cx);
    this.input.focus();
    setShared("ran", true);
    if (mode === "stream" || mode === "working") every(mode === "stream" ? 4000 : 500, () => {
      const all = turn(k++), send = (entries) => this.arrived({ ev: "entries", entries, total: entries.at(-1).i + 1 });
      send(all.slice(0, 3));
      send(all.slice(3));
    });
  }
}
"###;

fn instructions() -> u64 {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    unsafe {
        libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, usage.as_mut_ptr().cast());
        usage.assume_init().ri_instructions
    }
}

#[gpui::test]
#[ignore = "a measurement"]
fn chat_cost(cx: &mut TestAppContext) {
    shell_init(cx);
    let only = std::env::var("YUZORA_CHAT_COST").unwrap_or("typing,stream,working,idle".into());
    for mode in only.split(',') {
        let staged = Staged::new();
        if let Some(from) = std::env::var_os("YUZORA_CHAT_MOD") {
            for file in std::fs::read_dir(from).unwrap().map(|f| f.unwrap().path()) {
                if file.extension().is_some_and(|e| e == "js") {
                    std::fs::copy(&file, staged.0.join("mods/yuzora-chat").join(file.file_name().unwrap())).unwrap();
                }
            }
        }
        let mut o = Opts::new((900.0, 800.0));
        o.shared.push(("mode", json!(mode)));
        let mounted = instructions();
        let mut rig = Rig::mount(cx, &staged, MAIN, o);
        let wait = |rig: &mut Rig, ms: u64| {
            rig.visual.executor().advance_clock(Duration::from_millis(ms));
            rig.visual.run_until_parked();
        };
        for _ in 0..100 {
            wait(&mut rig, 33);
        }
        assert_eq!(rig.calls.borrow().shared.get("ran"), Some(&json!(true)), "the thread is on show");
        let before = (instructions(), rig.runtime.read_metrics());
        for n in 0..300 {
            if mode == "typing" && n % 3 == 0 {
                rig.visual.simulate_input("a");
            }
            wait(&mut rig, 33);
        }
        let (spent, after) = (instructions() - before.0, rig.runtime.read_metrics());
        println!(
            "{mode}: {:.1} M instructions, {} script renders, {} views built, opened in {:.1}",
            spent as f64 / 1e6,
            after.script_renders() - before.1.script_renders(),
            after.materializations() - before.1.materializations(),
            (before.0 - mounted) as f64 / 1e6
        );
    }
}
