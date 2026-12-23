import { Popover } from "gpui-base";

// A trigger with a surface over it. Only an open one is a Popover: with one mounted, even closed, the
// chat may not leave its spinners to its root, and each of their steps would build all of it again.
export const popover = (id, corner, open, set, trigger, content) => !open ? trigger.on_click((_e, cx) => set(true, cx))
  : Popover.new(id).anchor(corner).open(true).on_open_change(set).trigger(trigger).content(content());
