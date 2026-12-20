"""The chat mod, made to type while a flag file exists: a key every 100 ms into the composer,
through the same steps as its own change handler. For bench.py's chat-typing scenario only;
it never leaves the bench's copy of the mod.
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
    run = "  async run(cx) {\n    this.acx = cx;\n"
    assert src.count(run) == 1, "run"
    src = src.replace(run, run + """    cx.spawn(async (cx) => {
      const flag = appHome().replace(/[\\/\\\\]home$/, "") + "/typing";
      for (;;) {
        await sleep(cx, 100);
        if ((await readTextFile(flag)) === null) continue;
        const v = this.input.value();
        this.input.set_value(v.length >= 40 ? "" : v + "a");
        this.benchTyped(null, cx);
      }
    });
""")
    # yuzora(chat): the diagram and attachment controls already import both.
    names = re.search(r'import \{([^}]+)\} from "herdr";', src)
    assert names and {"appHome", "readTextFile"} <= {n.strip() for n in names[1].split(",")}, "herdr import"
    return src


if __name__ == "__main__":
    open(sys.argv[2], "w").write(patch(open(sys.argv[1]).read()))
