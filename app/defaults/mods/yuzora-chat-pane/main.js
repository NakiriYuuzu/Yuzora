// yuzora-chat: the pane header, Herdr's own plus a Chat | Terminal toggle on agents
// whose session the chat can read. The chat draws the same header (header.js).
import { View, div } from "gpui-kit";
import { panes, props, run, setShared, shared, focused } from "herdr";
// header.js is a copy of ../yuzora-chat/header.js (a mod can't import outside its folder);
// scripts/install refuses to install the two when they differ.
import { paneHeader, chattable, chatFaces, setChatFace, chatShown } from "./header.js";

export default class Pane extends View {
  init() { this.hovered = false; }

  render() {
    const pane = props()?.pane;
    const p = panes().find((x) => x.pane === pane);
    if (!p) return div();
    // Only the focused pane's header: with several agents in the tab, each would bring its own
    // chat back and the last one drawn would win.
    if (chatFaces().includes(p.terminal) && p.focused && focused()?.tab === p.tab && !this.restoring) {
      // Back in the tab whose chat was put away: show it again.
      this.restoring = true;
      Promise.resolve().then(() => {
        this.restoring = false;
        if (chatShown() || !chatFaces().includes(p.terminal) || focused()?.tab !== p.tab) return;
        this.hovered = false;
        setShared("yuzora-chat.terminal", p.terminal);
        // What was typed in the terminal meanwhile comes to the chat's composer.
        setShared("yuzora-chat.take", { terminal: p.terminal, at: Date.now() });
        run("layout.select", { stack: "view", child: "chat" });
      });
    }
    return paneHeader(p, {
      face: "terminal",
      hovered: this.hovered,
      chat: chattable(p),
      on: {
        hover: (hovered, cx) => { this.hovered = hovered; cx.notify(); },
        focus: () => run("pane.focus", { pane }),
        face: (face) => {
          if (face !== "chat") return;
          this.hovered = false;
          setChatFace(p.terminal, true);
          setShared("yuzora-chat.terminal", p.terminal);
          setShared("yuzora-chat.take", { terminal: p.terminal, at: Date.now() });
          run("pane.focus", { pane });
          run("layout.select", { stack: "view", child: "chat" });
        },
        split: (direction) => run("pane.split", { direction, pane }),
        zoom: () => run("pane.zoom", { pane }),
        close: () => run("pane.close", { pane }),
      },
    });
  }
}
