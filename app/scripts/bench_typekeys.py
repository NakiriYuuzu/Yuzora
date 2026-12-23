"""The chat mod, driven by the word in a file: "type" puts a key every 100 ms into the composer,
through the same steps as its own change handler, and "up" keeps the thread scrolled up. It also
times each opening of the chat, from the switch to Chat until the thread is drawn at its end, into
open-<terminal>.json beside that file. For bench.py's chat scenarios only; it never leaves the
bench's copy of the mod.
  bench_typekeys.py <main.js in> <main.js out>"""
import re, sys


def patch(src: str) -> str:
    # The change handler, kept so the bench can run it after each key.
    head = '    this.input.on("change", (_e, cx) => {\n'
    assert src.count(head) == 1, "change handler"
    i = src.index(head)
    end = src.index("\n    });\n", i) + len("\n    });\n")
    body = src[i + len(head):end - len("    });\n")]
    src = src[:i] + "    const typed = (_e, cx) => {\n" + body + "    };\n" \
        + '    this.input.on("change", typed);\n    this.benchTyped = typed;\n' + src[end:]

    def once(old, new):
        nonlocal src
        assert src.count(old) == 1, old
        src = src.replace(old, new)

    once("  async run(cx) {\n    this.acx = cx;\n", """  async run(cx) {
    this.acx = cx;
    cx.spawn(async (cx) => {
      const root = appHome().replace(/[\\/\\\\]home$/, "");
      for (;;) {
        const what = (await readTextFile(root + "/drive"))?.trim();
        if (this.benchOpened) {
          await writeTextFile(appHome() + "/open-" + this.want + ".json", JSON.stringify(this.benchOpened));
          this.benchOpened = null;
        }
        // Again until it holds: a key typed just before keeps the thread at its end.
        if (what === "up" && this.atBottom()) { this.follow = false; this.scroll.scroll_to_item(3, "top"); this.threadCx?.notify(); }
        await sleep(cx, what === "type" ? 100 : 400);
        if (what !== "type") continue;
        const v = this.input.value();
        this.input.set_value(v.length >= 40 ? "" : v + "a");
        this.benchTyped(null, cx);
      }
    });
""")
    once("  toChat() {\n", "  toChat() {\n    this.benchAt = Date.now();\n")
    once("  thread(t) {\n", """  thread(t) {
    const drawn = this.benchThread(t);
    if (this.benchAt && this.revealed && this.entries.length) {
      const at = this.benchAt, entries = this.entries.length, total = this.state?.total;
      this.benchAt = 0;
      // Once this frame is out.
      sleep(this.threadCx, 0).then(() => { this.benchOpened = { ms: Date.now() - at, entries, total }; });
    }
    return drawn;
  }
  benchThread(t) {
""")
    # yuzora(chat): the diagram and attachment controls already import both.
    names = re.search(r'import \{([^}]+)\} from "herdr";', src)
    assert names and {"appHome", "readTextFile"} <= {n.strip() for n in names[1].split(",")}, "herdr import"
    if "writeTextFile" not in names[1]:
        src = src[:names.start(1)] + " writeTextFile," + src[names.start(1):]
    return src


if __name__ == "__main__":
    open(sys.argv[2], "w").write(patch(open(sys.argv[1]).read()))
