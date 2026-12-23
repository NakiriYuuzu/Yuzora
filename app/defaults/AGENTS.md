# Herdr app

<!-- Written by the Herdr app on every start. Edits here are overwritten. -->

If `AGENTS.local.md` is in this folder, read it too: the person's own notes
on their setup (what they changed and how they like it). Herdr never writes
or replaces it; put lasting notes about this machine's setup there.

This folder is **the Herdr app's whole interface, as files**. The Herdr app
is a desktop app for terminals and coding agents, and it redraws itself from
these files while it runs: change a layout, a key or a panel here and the
window follows within a second. Shipped layouts and mods are Herdr's:
change settings for look, or clone before editing structure/code (see Layouts).
When someone asks for something ("a sidebar
of my PRs", "give ctrl+1 back to the shell", "make it warmer", "move the
agents list to the right"), you do it by editing these files or writing a
mod. Nothing in the default interface is special: the spaces sidebar, the
agents list, the tab bar, menus, dialogs and notifications are built
from the same parts you have.

## Two programs

- **`herdr-app`**, the window: spaces, tabs, layouts, panels.
- **herdr-core (`hc`)**, which runs every terminal and agent. They keep
  running when the window closes or updates. You can use `hc` yourself:
  start a terminal, read its screen, send it text, wait for an agent
  (`hc --help`). The Herdr app is one client of it.

`herdr-app` controls this app; `hc` controls herdr-core.

## What you can and can't do

You can: rearrange and restyle the whole window (layouts), rebind any key,
write panels (mods) that list, filter and act on spaces, tabs, agents
and terminals, open dialogs, popups and floating blocks, show a live
terminal inside a block, run any app command, run programs (`exec`) and
fetch URLs, keep state per mod or shared between mods, animate natively.

You can't: use HTML, CSS, a web view, Node APIs or `setTimeout`; draw
outside your block except through overlays; change how a terminal itself
draws text; read or change other mods' code at run time.

## What mods are written in

Mods use **gpui-kit** (its gpui-shell): JavaScript that describes **GPUI**
elements, a native GPU UI (`div()`, flex, children,
`.on_click`). There's no DOM: the script describes, Rust draws. Background:
https://gpui-kit.com. The Herdr app carries its own copy with additions
(`frames`, `loop`), so **the type files here are the truth**:
`gpui-kit.d.ts` for elements and `herdr.d.ts` for the app's data and
commands. They're rewritten on every start to match this version.

## Changing things safely

- Edits apply at once. If a file is invalid, the app keeps the last good
  version and writes why to `<name>.error` (`layout.error`, `keys.error`,
  `settings.error`, `programs.error`). Check after every edit.
- `herdr-app check <mod folder>` loads a mod once and checks its initial
  description and eager native elements, including virtual lists and motion.
  It does not lay out the mod or run deferred rows, nested renders, or later
  async states. Never call a mod done without a passing check; also try it
  in the app.
- **Escape hatch:** `ctrl-alt-shift-escape` always works: it sets the shown
  layout and `keys.json` aside (`*.reset-<time>`) and goes back to the
  default `main` layout. Nothing can rebind it.

## Seeing the window

`herdr-app shot [file.png]` saves the current window frame as a PNG
and prints its absolute path (default: `herdr-shot.png` in your current
folder). Use it when debugging mod UIs: inspect spacing, colors, terminal
images, overlays, popups and floats. It captures the app, not the desktop,
at the window’s physical pixel size, even when covered or minimized. No
screen-recording permission is needed. Herdr must be running; before its
first frame or during GPU recovery it reports an error instead of a PNG.
`HERDR_APP_HOME` selects which running window to ask, as with `status`.

## The files

| File | What it decides | Applied |
|---|---|---|
| `layouts/<name>.json` | the window and its whole look: blocks, theme, fonts, backgrounds, pane frames; one file per layout (`main`, `terminals`, `win98`, any you add) | live |
| `keys.json` | what every key does | live |
| `settings.json` | the person: zoom, sounds, fonts, layout options, worktree directory | live |
| `mods/<name>/` | panels: small JavaScript programs | live (hot reload) |
| `AGENTS.local.md` | the person's notes on their setup, for agents | never written by Herdr |
| `programs.json` | how programs show (name, icon, tile), on top of the built-in table | live |
| `icons/` | the shipped program icons | written by Herdr (put your own elsewhere) |
| `frame/` | the app's own screens (welcome, ...) | rewritten by Herdr on every start: don't edit, it won't stick |
| `view.json` | this screen's selected space/tab/pane, zoom, settled tabs, recent spaces and seen attention | written by Herdr |
| `shared.json`, `data/`, `seen.json`, `installed.json`, `window.json`, `windows.json` | mod state, bookkeeping, where the window was (size, maximized), mods' windows (spots, kept ones) | written by Herdr |

Shared state is saved atomically in the background, with the latest change winning.
If `shared.json` is invalid, Herdr logs a warning and keeps it as
`shared.json.corrupt-<time>` before starting empty.
`herdr-app check` uses empty shared state in memory and leaves this file untouched.

## The model: spaces, tabs, terminals

Every layout shows the same world; a layout may show less, never a
different one. Each machine keeps its spaces, tabs and splits in its core's
`herdr-app` document. Connected screens share that layout and live terminals,
not their focus, zoom or attention. Use commands to change structure; there
is no `spaces.json`. On simultaneous edits the newest accepted document wins
(no merging); structural commands fail while that machine's layout is unavailable.
Mod pane props are stored as given, never machine-qualified. Space order is local
machine first, then machines by name; `space.move` stays inside its machine's block.
In the expanded Spaces sidebar, drag a space to reorder it within its machine;
the highlighted line shows where it will land.

- A **space** is a place to work, on one machine: this one, or another
  from `hc machine ls` (`spaces()[i].machine`). Herdr leaves out machines
  added with `--temp` (an agent's short-lived sandbox): no spaces, not in
  `machines()`, and mods listing machines skip `temporary`. Names work as in Herdr:
  a space nobody named is called after where its first terminal is now
  (its repo, else its folder, `~` at home) and follows it; once named
  (`space.rename`), the name stays; renaming to "" goes back.
  `spaces()[i].named` says which. Where a space is now is its terminals'
  live folders (`panes()[i].cwd`), not the folder it was made in: new
  tabs start where its focused pane is, and the default mods take a
  space's repo from its first terminal.
  If starting in an inherited folder fails, new spaces, tabs and splits retry in
  that machine's home. Explicit invalid folders still fail.
- A **tab** is a piece of work in a space: its terminals and how they're
  split right and down. One nobody named is called by its place (1, 2,
  ...), as in Herdr; `tab.rename` names it ("fix login"). A space
  has one or more; closing the last one closes the space (it stays in
  `recent`).
  The + menu opens agents in unnamed tabs. The tab bar follows the
  agent and shows the shell again after exit. Double-click a tab to set its name.
- A tab can be **settled** (`tab.settle`): put away on this screen, still running;
  `settled` on each tab. The shipped layouts don't use it (they list every
  tab); a mod that does can hide or fold settled tabs. Showing one, or an
  agent in it needing the user, brings it back.
- A **pane** is a terminal on screen, or a **mod** beside them (a markdown
  viewer, a board, a git panel): `pane.split {direction, mod, props}`. A
  mod pane splits, zooms, closes and gets a header like any pane, keeps
  the keyboard when clicked, and is saved with its tab; its `props` tell
  it what to show (a file, a folder). Closing a terminal pane ends its
  terminal, and a program exiting closes its pane, even if Herdr was closed.
  Terminal panes are kept by their machine's core (`keep: true`). A lost
  terminal (core crash, reboot, logout) gets a shell in its last folder,
  with the same address; its original command is never run again. Splits
  and mod panes stay. An exited or killed terminal is closed, not restarted.
  Focus, zoom, recent spaces, settled tabs and seen attention stay on this screen.
- Every terminal is a core terminal. Herdr labels the ones it starts with
  `herdr.space=<id>` and `herdr.tab=<id>`. **A terminal with those
  labels shows up there**, even one you start yourself:
  `hc run --keep --label herdr.space=<id> --label herdr.tab=<id> -- claude`.
  Labels use ids local to that machine; remote ids shown by the app have a
  `<machine>/` prefix (strip it when writing labels on that machine). Adoption
  also enables core keep; `terminal.park` removes the pane and disables keep.
  When a core change is needed, `terminal.keep` / `terminal.park` acknowledge
  with `pending: true`, then apply after the machine replies; failures show a toast.
  Normal quit waits for pending terminal changes and layout writes; remote waits are bounded.
  An id Herdr doesn't know becomes a new space or tab (unnamed: Herdr's names).
  Terminals without the labels (another app's) stay out of Herdr's
  screens, and so do other machines' terminals, unless Herdr started them
  for a space on that machine.
- **Agents** are terminals whose program reports a status (OSC 7501):
  `working`, `blocked`, `idle`, or `done` = finished while the user wasn't
  looking (it becomes `idle` once they look). A space's and a tab's
  status is the most urgent of its agents: blocked > done > working > idle.
- **Sub-agents** are terminals an agent started with `hc run`: the core
  records the starter as `parent` (see `terminals()`). Parent addresses use
  the app's machine names, or a bare ID for this computer, when they can be
  mapped; otherwise they stay as the core reported them. They belong to their
  parent's tab without a pane; the default sidebar shows them,
  `terminal.peek` opens one, `terminal.keep` gives one a pane.
  When the shown space is on another machine, the peek's Keep button uses the
  nearest ancestor's space on the terminal's machine, or the first space there
  if no ancestor has a pane there. Keep is hidden if that machine has no space.
  Ctrl-click (Cmd-click on macOS) a live terminal address in terminal text to
  peek at it. Bare addresses refer to the machine of the terminal showing them;
  use `machine/address` for another machine. Names and non-live addresses aren't links.
- **Agent navigation order** belongs to the mods. A mod displaying agents calls
  `setAgentOrder(list.map(a => a.address))` on render so `agent.next`,
  `agent.prev` and `agent.select {index}` (1 = first) use that order. Herdr
  keeps the last published order until the next call or app restart,
  skips agents that are gone, and appends unlisted agents in model order.

## Layouts: `layouts/<name>.json`

Each file is one whole window. <!-- yuzora(L1): -->`layout.switch` cycles through them (no
key is bound to it by default, and the command palette has no "Next layout":
in Yuzora it would leave for Herdr's own layout)<!-- /yuzora(L1) -->, `layout.switch {name}` picks one; `shared("layout")` is the
shown one's name. The default is `main` ("Herdr"). Its active tab joins
the terminal surface, with Files and Changes beside the panes when open.
`sheet-side` groups spaces by machine and shows agents and their helpers.
`sheet-tabs` shows tabs, opens the new-tab menu and remembers the Files or
Changes panel per space. The welcome sets which panels are available in
shared `"workspace.panels"`. `sheet-pane` draws pane headers. There is no
status row; the agent count sits in the Agents heading (with how many need
you when agents are grouped by space), and pane headers
show their folder's git branch.

<!-- yuzora(chat): -->
In the `yuzora-chat` layout each Claude Code, Antigravity, Codex or pi pane
has its own Chat and Terminal buttons. Focus a pane before running
`yuzora-chat.chat`, `yuzora-chat.terminal` or `yuzora-chat.toggle`. These
commands keep the terminal running and leave the other panes alone.
The built-in layout uses the `yuzora-chat` pane header with `chatPane: true`.
It has no window-wide `view` stack. Model and effort options come from
the running agent and are chosen in one panel, from the model name. Scroll,
use the arrows or press Page Up / Page Down in the list. Click or press Enter
to confirm. In pi, Tab switches scope when available.
The agent's questions, requests and menus show as cards. Answer with a click,
the number, or the arrows and Enter. Enter in an empty message box approves
nothing by itself, and a new card takes no answer for half a second. When part
of a request can't be shown, the options that allow it are off: make the pane
taller, or answer in Terminal. A screen the chat doesn't know shows as it is
with keys, a text field and Open the terminal. Leave login to Terminal.
In Codex, type `$` to search skills. A group of tool calls takes one line.
Click it for the calls, and a call for its arguments and output.
Click a picture in Chat or in the attachment strip to open its preview.
Use Fit, 1:1 or the zoom buttons, then Esc to return to the same draft.
<!-- /yuzora(chat) -->

Under Settings > Look, Pane gaps sets the space between split panes
(off, 4, 8 or 12), and Sidebar button chooses whether the button folds
the sidebar to a rail or hides it. Space marks shows each space as a
color dot or as a colored square with its first letter or leading emoji,
also on the rail. Helpers sets whether an agent's helpers start shown or
folded; a person's own fold per agent is kept across restarts, and a
helper that needs you always shows. These choices are saved under
`settings.json`'s `layouts.main` as `pane_gaps`, `sidebar_button`,
`space_marks` and `helpers`. The sidebar remembers its size, and machine
groups remember their folds. The Idle section remembers whether it is
open. Other agent groups fold for the current session.

Herdr also ships `terminals` ("Terminals", with tabs in the title bar and
a space picker) and `win98` ("Herdr 98", a desktop in the `win98` mod).
Add a layout by writing a new file. The Files panel supports Windows folder paths with spaces,
parentheses and apostrophes, and preserves Unicode file and folder names
(including Chinese). Directory links expand as folders; their contents load
only when expanded. For either panel, put `bare` in the layout block's
`content.props`. For example,
`"content": { "mod": "files", "props": { "bare": true } }` drops the
panel's border, rounded corners and background so the layout's surface
shows through. It uses a 32 pt header without a line beneath it.

Personal layouts can also use the shipped `spaces`, `agents`, `tabs`,
`pane`, `workspace-chrome`, and `workspace-status` mods.

**Herdr's own layouts and mods are read-only.** They are replaced whole
on every start. Use settings.json for look (fonts, sizes, theme, colors,
sounds), where the layout leaves them unset. Herdr (main) has no look of
its own, so your settings decide it; Herdr 98 and Terminals bring their own
look. The theme picker overrides any layout. To change a shipped layout's
look beyond that, or its structure/code, clone it and edit the clone:

```sh
herdr-app do layout.clone '{"name":"main","as":"my-layout"}'
herdr-app do mod.clone '{"name":"files","as":"my-files"}'
```

`layout.clone` (Duplicate layout in the palette) copies the layout, its
clicks and its saved options, then switches to the clone. Without `as`,
Herdr picks the next free name starting at `<name>-copy`. An explicit name
must be free of both an existing layout and saved choices. If Herdr
finds saved choices but cannot copy them, the duplicate starts at defaults
and Herdr shows a notice. Automatic rescue copies also carry saved options.
A cloned layout records `cloned_from: {name, version}` and keeps its mod
references. Clones are yours and never updated.

`mod.clone` (Duplicate mod in the palette) defaults to `<name>-copy` and
refuses an existing destination. It rewrites its own `mods/<name>/` asset
paths and self-opening overlay names to the new name. Point your layout's
`content.mod` to the clone to change its code.

If you edit a shipped file anyway, the next start moves it to
`<name>-edited` (a mod folder or layout JSON; a number is added if taken),
copies its layout clicks, restores Herdr's version and shows a toast.
No-longer-shipped things go if
untouched, otherwise they stay.

Clicks (sizes, shown/hidden, stack child, floating spots, theme picks,
background, text size, pane header height and border/focus look) live
in `layouts/.state/` and survive restarts. Don't edit those files.
A deliberate layout-file edit beats a click on that field.
`layout.reset {name}` resets a shipped layout and its clicks, keeping its
previous file aside as `<name>.json.old-<time>`.

A layout is a tree of nodes. Four types:

- `block`: shows content. `"content"` is `{ "mod": "<folder>", "props": {...} }`,
  `{ "terminal": "t7" }`, `{ "tab": "active" }` (the shown tab's
  terminals as it arranges them), or `{ "agent": "focused" }`. An agent block
  shows one terminal at full size. It shows the agent chosen by `agent.focus`,
  `agent.select`, `agent.next` or `agent.prev`. Otherwise it shows the focused
  pane's agent or the first agent in navigation order.
- `row` / `column`: children side by side / stacked.
- `stack`: shows one child (`"active": "<child id>"`), with an optional
  `"header"` (a mod that draws tabs, or `"tabs"` for a plain built-in strip).

Properties any node can have:
- `id` (unique; commands use it), `size`: `{ "px": 240 }` or `{ "weight": 2 }`
  (shares of what fixed siblings leave), `min` / `max` (px), `hidden`.
- Paint: `background` (a color; `{ "gradient": ["#2a6cbd", "#0b2a57"], "angle": 165 }`;
  or `{ "image": "backgrounds/sky.jpg", "fit": "cover" | "contain" }`, a path in
  the home folder), `border` (`{ "width": 1, "color": "border" }`), `radius`,
  `shadow` (`"sm" | "md" | "lg"`), `focus` (`{ "border": {...} }` when the
  focused pane is inside).
- Rows, columns and stacks can use `"corners": { "radii": [11, 11, 11, 11], "outside": "chrome" }`.
  Give top-left, top-right, bottom-right and bottom-left radii in px, capped at
  13 before zoom and half the shorter side after zoom. Supply the opaque color
  of the desk behind the corners. Program backgrounds and the unfocused veil
  follow the cut, as do square pane frames along a shared container edge.
  Keep mod backgrounds square where they reach these corners so the curve
  cuts them once. Corners stay off if the cut would touch an inset outline,
  overlap a rounded pane frame, or overlap a descendant with its own radius,
  visible border, visible focus border or shadow. The tab block's pane style
  counts even with no tab or when there is no frame. Any translucent line in
  that style needs an opaque solid frame background. Corners are ignored in
  overlays, under a rounded ancestor, or inside another declaration in effect.
  They are also ignored with blur or a translucent window background, an
  unknown or translucent outside color, or the declaring container's own
  radius, visible border, visible focus border or shadow. Zero radii,
  zero-width lines and fully transparent lines do not count as looks.
  A focus border still counts if its width differs from the resting border.
  Only `sm`, `md` and `lg` count as shadows.
  Pane-drop previews stay square. The curve can trim the scrollbar at the end
  of its track. Hit testing stays rectangular, so leave controls inset.
- `padding`: space inside the node's edge, px: `16` or `[vertical, horizontal]`.
- row/column: `gap` (px between children), `divider` (`{ "width": 1, "color": "border" }`),
  `resizable` (default true: drag the boundary). This applies to that row/column only.
  On a resizable boundary, the divider's optional `hover` color shows while the pointer
  is over it and `active` while dragging (default: `hover`), e.g.
  `{ "width": 1, "color": "#00000000", "hover": "accent" }` shows a line only then.
- `movable` (default true): panes can be dragged by the app's top-center grip within a split tab.
  Unlike `resizable`, it inherits: the nearest explicit ancestor wins, through the
  tab tree and then the layout's tab block and its ancestors. Root `"movable": false`
  opts the layout out. Composition terminal blocks aren't tab panes and never drag.
  Center drop swaps panes; an edge drop places beside it. Escape or dropping outside
  another pane cancels. Zoomed tabs and one-pane tabs don't drag. The grip appears
  on top-edge hover, regardless of the header's position or presence. Only the grip
  starts dragging; header mods don't need drag handlers. `panes()` exposes `movable`.
- `floating`: blocks over this node (below).
- `window_drag: true`: dragging the node moves the window, a double-click
  maximizes it. A mod's own control inside opts out by stopping the press:
  `.on_mouse_down("left", (_e, cx) => cx.stop_propagation())`.
- Root only: `"titlebar": "none"` hides the system title bar so the layout
  draws its own (a bar mod in a `window_drag` block). macOS keeps its window
  buttons over the layout at `"traffic_lights": [x, y]` (px); leave them
  room. Where the system draws no buttons (`window().buttons`, Linux and
  Windows), the bar draws them with `window.minimize`, `window.maximize`, `window.close`.
  Windows' shipped tab bar and system strip use vector window icons, with a
  restore icon when maximized, rather than font glyphs.
- Root only: `"window_blur": true` blurs what's behind the window where the
  system can (macOS, Windows, some Wayland compositors). Colors with alpha
  then show the desktop through frosted glass: make `background` and
  `canvas` transparent and give the sidebar a translucent `chrome`
  (`"#0b102466"`). Nodes with solid colors stay solid.
- Root only: `"title"` is the name Settings shows for this layout (else its file name).
- Root only: `"preview": "layouts/<name>.svg"` (or png): the picture the
  settings screen shows for this layout. Draw one when you make a layout;
  without it the person sees a plain frame. New layouts and `themes/*.json`
  show up in settings by themselves.
- Root only: `"terminal_menu": "my-menu"` chooses the mod for terminal
  right-clicks (including Shift+right-click). Omit it for the shipped `menu`;
  an unknown mod logs a warning and falls back to `menu`. Clone a shipped
  layout before changing this field. Other menus are unchanged.
- Root only: `"link_handlers": ["my-browser", "my-viewer"]` chooses which mods
  handle Ctrl-clicks (Cmd-clicks on macOS) in terminals, in order. Clone a
  shipped layout before adding link handlers.
- Root only: `"toast": "my-toast"` chooses the mod that shows notifications
  (Herdr's own and every `notify()`), in place of the shipped `toast`; an
  unknown mod logs a warning and falls back to `toast`. It gets the same
  `props()`: `{title, body, level, icon, action, timeout, overlay}` (`timeout`
  is optional). A mod that hands them to the system instead
  (`exec("notify-send", ...)`) closes itself at once
  with `closeOverlay(props().overlay)`.
- Colors are theme names (`border`, `accent`, `surface`, ...) or `#rrggbb[aa]`.

A personal terminal menu replaces the whole menu; it doesn't merge items.
Create `mods/my-menu/main.js` and `mod.json` (e.g.
`{"place":"none","overlay":{"width":280,"height":100}}`), then set the layout root's
`"terminal_menu": "my-menu"`. It opens as a pointer popup, default 220×260 px;
its `mod.json` overlay width/height override those defaults. It gets
`props()` = `{tab: "pane", target: {pane, terminal}, overlay}`. Always use
`target.terminal` or `target.pane` in actions, not the focused terminal:
right-clicking a different terminal must act on the one clicked. A terminal
shown outside a tab (a layout terminal block, a window) has no pane:
`target.pane` is its block's id, not in `panes()`, so leave out pane items
there, as the shipped menu does. For example:

```js
import { View, div } from "gpui-kit";
import { props, run, closeOverlay } from "herdr";
export default class MyMenu extends View {
  render() {
    return div().id("split-target").child("Split this pane").on_click(() => {
      const {target, overlay} = props();
      closeOverlay(overlay);
      run("pane.split", {pane: target.pane, direction: "right"});
    });
  }
}
```

### Layout options

Add an `options` object at the root of the layout. While the layout is active,
its options appear in file order in the layout's card at the top of Settings > Look.

```json
{
  "options": {
    "compact": { "kind": "switch", "label": "Compact labels", "default": false },
    "detail": {
      "kind": "choice",
      "label": "Details",
      "description": "How much detail the panel shows.",
      "default": "short",
      "choices": [
        { "value": "short", "label": "Short" },
        { "value": "full", "label": "Full" }
      ]
    }
  }
}
```

Keys match `^[a-z_][a-z0-9_]*$`. The key `__proto__` is reserved. Labels
must be nonempty. Switch defaults are booleans. Choices need
two to six distinct, nonempty string values, each with a label, and a
default matching one value. Each option can have a description.
A malformed declaration of a supported kind is a layout error. Unknown
fields are ignored. An unknown kind is skipped and reported in
`layout.error` while the rest of the layout loads.

Mods can read `layoutOptions()` in `render` to get the active layout’s
values. For example, `layoutOptions().compact === true` checks the switch
above. Mods that read the values re-render when they change and keep their
instance state. Only supported declared keys are returned. `layout().options`
keeps the declarations in file order. A layout with no options
returns an empty object.

An option can apply `set` to existing nodes by id. A switch uses `"on"`
and may also give `"off"` an entry. A choice uses its declared values.
Values with no entry use the layout and its saved clicks.

```json
"set": {
  "4": {
    "main": { "content": { "pane": { "gap": 4 } } },
    "meter": { "hidden": true }
  }
}
```

A patch can change visibility, size and limits, gap, padding, divider,
background, border, focus, shadow, radius, corners, and font and terminal
metrics. A tab block can set look fields of its existing `content.pane`,
including `corners`, and look fields of its existing pane header. Each
field replaces its old value. Use `null` to clear an optional field. The
layout reader rejects unknown or ambiguous node ids,
undeclared values, invalid field values, theme changes, and changes to
structure or block content.

The selected value takes effect at once. Its fields win over saved clicks
while it is selected. Show, hide, toggle, and resize commands reject
changes to fields currently set by an option. Affected dividers cannot
be dragged.
Choose a value that leaves a field alone to use the saved click again.
If several selected options set the same field, the last one in file order
wins. Changing options writes their values to settings.json. The layout file
and click state stay separate. `layout()` shows the layout as written
with your clicks. Options that change the layout are not applied in it.
Pass that tree to `layout.set` to edit it as usual. On a personal layout,
`layout.set` writes saved clicks into the file, so a saved Show can make
a missing mod required. Read `layoutOptions()` for the selected choices.

Settings shows which positions need a missing mod. Unavailable positions
cannot be selected. The app uses an available default or another available
position. An optional block can stay hidden until its mod is installed,
even if a Show click was saved. Commands to show, hide or toggle a block
whose mod is missing report the missing mod. The saved click and option
preference return when the mod returns. `layoutOptions()` still reports
the preference.
Older versions that support options but ignore `set` keep the original
controls and show the authored fields. They still count hidden blocks
with absent mods as missing and may fall back to the default layout.

### The look: on the layout, cascading

A layout's own look wins; settings.json fills what it leaves unset.
The theme picker overrides both. These go
on any node, and the nearest node up the tree wins, so the root sets the
layout's look and a block can differ:

```json
{ "id": "root", "type": "row", "theme": "graphite", "colors": { "accent": "#a7b4c6" },
  "font": "Geist Mono", "font_size": 15, "ui_font": "Geist",
  "terminal_padding": [10, 6], "terminal_opacity": 1, ... }
```

- `theme`: `graphite`, `ink`, `moss` (dark), `paper` (light), or the name
  of a file in `themes/`; or one for each appearance:
  `"theme": { "light": "paper", "dark": "graphite" }` follows the system's
  light or dark mode (or the person's `appearance`). `app.theme {name}`
  sets the half of the name's lightness. A layout without a theme shows
  settings.json's theme, else graphite or paper. `colors` overrides any theme color by name (see
  `theme()` below), for terminals and panels alike: overrides apply in
  both appearances, so name theme colors (`chrome`, `canvas`) rather than
  writing hex when a layout should work light and dark.
- `themes/<name>.json`: `{ "background", "foreground", "selection",
  "cursor"?, "ansi": [16 colors], "colors"?: {...} }`, all `#rrggbb`; panel
  colors are derived from these, `colors` overrides them. Herdr ships
  `atom-one-dark`. The original unedited Atom One Dark and Win98 theme files
  are upgraded to readable terminal colors; edited theme files are kept.
  A theme named like a layout (`themes/win98.json`) is
  that layout's own: Settings offers it only there.
- `terminal_line_height`: row height multiplier (default 1, clamped to 0.8..2).
  Text stays centred; joining characters, cursors and images follow the rows.
- `terminal_cell_width`: column width multiplier (default 1, clamped to 0.8..2),
  like Ghostty's `adjust-cell-width` as a percentage (`-5%` is 0.95). Glyphs
  are placed in their cells as Ghostty places them.
- `terminal_padding`: space around the terminal grid, in pixels at zoom 1.
  In tab panes with a square frame, full-screen programs on the alternate
  screen fill the padding with the terminal's default background unless one
  single color covers at least 80% of the visible cells. That color stays
  while it covers at least 70% of the visible cells or 80% of the perimeter.
  A different color reaches the padding when it forms a full-width top or
  bottom bar or a full-height sidebar. A short colored accent can interrupt
  that band. Tabs and pills that occupy only part of an edge stay in the grid.
  A terminal also displayed in an agent block keeps its existing padding colors.
- `terminal_scroll_speed`: wheel and trackpad multiplier (default 1, clamped
  to 0.1..5), including mouse reports to programs. Small moves accumulate.
- `font` / `font_size`: the terminals', the Files preview's and the Changes
  diff's (px at zoom 1); `ui_font`: the mods' (their text sizes are their own,
  in px, and follow zoom). Optional: without them a layout uses settings.json's,
  else Herdr's (JetBrains Mono 14, Geist).
  Herdr (main) leaves these unset; Terminals sets text size 15, and Herdr 98
  brings its own fonts.
  JetBrains Mono, Geist Mono and Geist ship with Herdr; any installed font
  works (a terminal font the machine lacks falls back to JetBrains Mono).
  A layout brings its own fonts: `.ttf`/`.otf` files in a mod's `fonts/`
  folder (or the home's `fonts/`) load at start and on the next look change,
  so a layout and its mod folder travel together (Herdr 98's do: its pixel
  fonts are in `mods/win98/fonts/`).
- `font_weight` (100..900): the terminals' text weight. Default 500
  (Medium); 400 is Regular, 300 Light, using the family's nearest face.
- `font_weight_bold` (100..900): bold terminal weight (default 700), using the nearest face.
- `pane_scrollbars` in settings.json (default `true`): show terminal scrollback
  with a slim thumb and track. Drag the thumb or click the track to jump there.
  With little or no terminal padding, the hit lane overlays the last 8px;
  terminal columns do not change. Hidden in alternate-screen programs.
- `terminal_opacity` (0..1): below 1, the background behind a terminal
  (a pane frame's, the layout's gradient) shows through its text.
- Switching layouts switches the look. The theme menu changes the shown
  layout's root `theme`.
- Today only the root's look applies; a block's own look is coming.

### Pane frames

The tab block says how each pane of the shown tab is wrapped:

```json
{ "tab": "active",
  "pane": { "gap": 6, "radius": 6, "background": "surface",
            "border": { "width": 1, "color": "border" }, "focus": { "width": 1, "color": "accent" },
            "header": { "content": { "mod": "pane" }, "height": 30, "position": "top", "reveal": "always" },
            "lone": false } }
```

- The look applies to every pane; `focus` replaces the border while the
  pane has the keyboard; `gap` is the space between panes.
- For rounded panes with a gap, give the tab block a solid `"background": "chrome"`
  and its pane style `"gap": 6, "corners": { "radii": [11, 11, 11, 11], "outside": "chrome" }`.
  Use the actual tab block background for `outside`, since that is what shows
  in the gap and behind the cut. The four radii and their limits are the same
  as for containers. The border, focus line, terminal padding, opted-in
  header and veil follow the curve when drawn. With `lone: false`, the only
  pane still rounds its content so splitting, zooming or switching tabs
  keeps the same shape. Its frame, header and program-background padding
  keep their usual rules. An empty tab has no pane to round.
  Keep header and pane mod backgrounds square where they reach the curve.
  The cut can trim the end of the scrollbar. Hit testing stays rectangular.
  Pane-drop previews stay square and grips can draw across the curve in
  narrow panes.
  Pane corners are ignored if the tab block's background isn't a matching
  opaque solid color, a node in the tab tree can change the backdrop or has
  its own corners, radius, visible border, focus border or shadow, or the
  pane frame has `radius` or a shadow. A translucent border or focus line
  needs an opaque solid frame background. Blur,
  a translucent window background and a rounded ancestor also disable the cut.
  A container cover in effect takes precedence throughout its subtree,
  including if an overlapping outline prevents the container's cut at paint time.
- `veil`: 0 to 1 (`"veil": 0.4`). Panes other than the tab's selected one
  fade by that much: the terminal's background colour (the theme's
  `background`, ignoring its alpha) is drawn over them at that opacity, so
  their text fades and the look follows the theme. With `terminal_opacity`
  below 1 it also covers what shows through the terminal. A dialog or input
  taking the keyboard doesn't veil the selected pane, and a zoomed tab isn't
  veiled. Clicks go through it.
- `header`: a mod drawn on each pane, one copy per pane, with
  `props().pane` and `props().terminal`. It reads its live facts from
  `panes()` (title, folder, branch, agent status, focused, zoomed, scroll)
  and its buttons run pane commands with that pane (`pane.split`, `pane.zoom`,
  `pane.close`). `scroll` is `{ total, offset, len, from_bottom }` for a
  terminal pane's history viewport (`from_bottom` is 0 at the end; `scroll`
  is null on the alternate screen). Reads get current numbers. Mods refresh
  only on transitions between the end, history, and the alternate screen;
  scrolling and output within one of those states do not refresh them just
  because the numbers changed. Set `"program_background": true` on a header to
  paint the program's resolved solid background under the mod on the
  alternate screen. This works on square tab panes and panes using
  `pane.corners` with a square underlying frame. The mod can choose contrasting text with
  `panes().find(p => p.pane === props().pane)?.program_background`, a live
  `#rrggbb` color including the pane's veil. It is null when the header did
  not opt in or the pane uses its usual fill. The header uses a program-set
  default color only when default-background cells are the color that covers
  the screen under the `terminal_padding` rule and the terminal is opaque.
  On a mixed screen where no color wins, `program_background` is null.
  Keep an opted-in header mod's content inside its header row.
  The mod's own background still draws over the app's fill. `position`: `top` or
  `bottom`; `reveal: "hover"` shows it only while the pointer is on the pane,
  drawn over the terminal so the terminal never resizes. The shipped `pane`
  mod keeps its divider on the terminal-facing edge and reads the frame
  position from `layout()`.
- `lone: true` frames a tab's only pane too (default: only when split).
  Set `"focus_lone": false` in the pane frame to keep the regular border
  when the tab has one pane or a pane is zoomed. The header and the rest
  of the frame still show. By default the focus line shows whenever a
  framed pane has the keyboard.
- Each layout has its own, so one can stay bare while another makes
  every pane a card.

### Floating blocks

```json
"floating": [ { "id": "board", "content": { "mod": "board" }, "edge": "left", "align": "center", "peek": 52 } ]
```

A floating block sits over its node, `edge` (`top`, `right`, `bottom`,
`left`) and `align` along it (`start`, `center`, `end`), 12 px in. It sizes
to its content (render nothing to hide it). People drag it anywhere; on
release it springs to the nearest edge and third, and Herdr saves the new
spot. Clicks and hovers on it never reach what's underneath.

`peek` (side edges only) makes it a drawer: only that many px next to the
edge show until it's hovered, then the rest slides out; it slides back a
moment after the pointer leaves. The mod draws one full layout and never
changes it on hover (that's what keeps it smooth): put what should peek
(status, icons) on the edge side of each row.

Herdr draws the frame around a floating mod (theme background, border,
rounded corners, shadow; accent border while dragged), like a dialog's,
with 5 px above and below. The mod draws only its content, no panel: on a
side, rows can run edge to edge. It reads `placement()`:
`{ edge, align, vertical, hovered, dragging }`. Lay out vertically when
`vertical` (left/right edges), horizontally otherwise; on the right edge,
mirror rows so their edge side is on the right.

A small layout using the retained sidebar and tab mods:

```json
{ "id": "root", "type": "row", "divider": { "width": 1, "color": "border" },
  "children": [
    { "id": "sidebar", "type": "column", "size": { "px": 240 }, "min": 40, "max": 480,
      "divider": { "width": 1, "color": "border" },
      "children": [
        { "id": "spaces", "type": "block", "content": { "mod": "spaces" } },
        { "id": "agents", "type": "block", "content": { "mod": "agents" } } ] },
    { "id": "work", "type": "column",
      "children": [
        { "id": "tabs", "type": "block", "size": { "px": 30 }, "content": { "mod": "tabs" } },
        { "id": "main", "type": "block", "content": { "tab": "active",
          "pane": { "gap": 6, "radius": 6, "border": { "width": 1, "color": "border" },
                    "focus": { "width": 1, "color": "accent" } } } } ] } ] }
```

Sidebar on the right: swap the two children of `root`. No sidebar: set
`"hidden": true` on `sidebar` (the user can toggle it: `ctrl-shift-b`).
Narrower than 160px, the sidebar mods draw a compact rail; folding resizes
`sidebar` to 44 (76 on macOS, room for the traffic lights). On macOS,
the tabs also leave room for the window buttons when the sidebar is narrower.

### Layouts and mods other people made

People share layouts at herdr.dev/layouts and mods at herdr.dev/mods. Each
is a folder laid out like this home: a layout has `layouts/<name>.json` and
the `mods/<name>/` it needs; a mod is a piece for the person's own window,
so it has only `mods/<name>/` and maybe a `keys.json` with the keys it
expects. Both have a `RECIPE.md` (the brief to build it from scratch) and a
`preview.png`. The files are one build of the recipe. Asked to add one
(`herdr.dev/layouts/<owner>/<name>`, `herdr.dev/mods/<owner>/<name>`, or a
folder on GitHub):

1. Read the recipe and every file before writing anything. Before adding,
   tell the person if a mod reaches the network, runs programs (`exec`,
   `hc`) or reads files outside its own folder.
2. Copy the layout file to `layouts/` and each mod folder to `mods/`. Leave
   the recipe and preview out. Never overwrite: if a name is taken (yours
   or Herdr's), rename the new one: its file or folder, the `mod` names in
   the layout, and the mod's own `mods/<name>/` paths.
3. Fit it to this setup only where its assumptions don't hold (a missing
   program, a name clash) or the person asks. If the files don't work on
   this version, or the person wants it different, build it from the
   recipe instead.
4. A mod's `keys.json`: merge it into the person's. Add its sections and
   keys, and ask before replacing a key they already use.
5. `herdr-app check` each mod; for a layout, then `layout.switch {name}`.
   The person's own layout stays as it was; <!-- yuzora(L1): -->`layout.switch {name}` (or Settings > Mods & Templates > Layouts)<!-- /yuzora(L1) -->
   switches back, and deleting the files removes it.

To share one: put that folder in a public GitHub repo (one folder each if
there are several), write its `RECIPE.md`, save a screenshot of it as
`preview.png` and add the repo topic `herdr-layout` for a layout or
`herdr-mod` for a mod. It shows up at herdr.dev/layouts or herdr.dev/mods
within the hour.

A `RECIPE.md` is a brief: another agent with an empty folder builds the
layout or mod from it. Write it from the real files, in this order:

1. `# Name`, one paragraph of what the person sees, `![Name](preview.png)`.
2. **What you see:** the regions top to bottom or left to right, their
   sizes, colors and type; what each one shows.
3. **How it behaves:** every agent status (working, blocked, done, idle)
   and how it looks; what clicks, keys and hovers do; what moves.
4. **Built from:** the layout's node tree and blocks, each mod and its
   `props` roles, the shipped mods it uses, the `herdr` functions and
   commands it calls, any programs it runs, its art.
5. **Watch out:** what tripped the build up and what a fresh build would
   get wrong; limits (sizes, counts); controls that do nothing yet; what
   it assumes about the setup.
6. **Done when:** checks that prove a build works, each one something the
   build really does.

The person and what they see come first; code only in Built from and
Watch out. Exact over vague (`#ab7748`, 29px, `agent.focus`), and nothing
the build doesn't do.

## Keys: `keys.json`

On upgrade, an untouched keys file from an earlier release gets the current
shortcuts. Any edit, even whitespace, keeps the entire file as yours; new default
shortcuts must then be added by hand.

```json
{
  "global":   { "ctrl-shift-t": "tab.new", "ctrl-shift-o": "pane.split:right", "alt-1": "space.select:1" },
  "terminal": { "ctrl-shift-c": "terminal.copy", "ctrl-left": "send:\u001bb", "ctrl-1": "terminal" },
  "layout:terminals": { "ctrl-shift-pagedown": "space.next", "ctrl-shift-pageup": "space.prev" },
  "mod:editor": { "ctrl-s": "editor.save" }
}
```

- Sections: `global`, `layout:<name>` (while `layouts/<name>.json` shows),
  `terminal` (a terminal has focus), `mod:<name>`. The more specific section
  wins: `layout:terminals` over `global`, `terminal` over both.
- An action is a command (`name`, or `name:value`: the value fills the
  command's first argument), `send:<text>` (types into the terminal),
  `<mod>.<command>` (delivered to that mod's `nextCommand()`), or `terminal`
  (the program gets the key).
- Named, typed command arguments use an object instead of a string:
  `"ctrl-shift-r": {"command": "layout.resize", "args": {"id": "sidebar", "px": 240}}`.
  `command` names an app command; `args` is an object (optional, defaults to `{}`).
  It can pass several arguments, numbers, booleans, arrays or nested objects.
  String actions keep their literal first-argument shorthand, including numeric
  indexes. `agent.select:2` selects the second agent in navigation order.
  `space.new:{work}` names a space `{work}`, and `space.new:{}` names it `{}`.
  Invalid binding objects or rejected arguments show an error toast when pressed;
  the key does not go to the terminal program.
- Plain ctrl+letters go to the program unless bound. Programs rely on
  ctrl+c, ctrl+d, ctrl+l, ctrl+r, ctrl+w, ctrl+a, ctrl+e, ctrl+u, ctrl+k,
  ctrl+z and ctrl+[ (Escape); ctrl+alt is AltGr on Windows; option+digits
  and letters type characters on many Mac keyboards (`[`, `@`). Don't pick
  these on your own. If the person asks for one, bind it and tell them what
  it takes from typing.
- Windows AltGr and dead-key compositions type text in terminals. macOS
  dead keys compose accents through native text input; Option keeps its
  keyboard-layout characters rather than acting as Alt.
- On macOS, shifted punctuation shortcuts accept both spellings from the
  current layout: `cmd-shift-]` and `cmd-}` match the same US-layout keypress.
  Existing `keys.json` files don't need to change.
- The macOS menu bar runs the same commands and shows the key that keys.json
  binds to each (string actions only). Rebinding updates the menus live.
- Terminal keys honor the program's negotiated Kitty mode, including on Windows.
- Windows terminal Escape stays separate from the following key.
- Search: `ctrl-shift-f` (Cmd-F on macOS) opens a find bar inside the focused terminal;
  Enter/Shift-Enter moves through matches and Escape closes it while the find field
  has focus. Clicking the terminal puts typing, including Escape, back in the program;
  the bar and its matches stay.
  Each terminal keeps its own query, and reopening selects it so typing replaces it. Search covers the screen and scrollback without replacing text selection.

## Commands

The one way to change anything; keys, mods (`run(name, args)`), menus and
you use the same list. `herdr-app commands` prints every one with its arguments
(which are required) and what it does. Unknown argument names are errors and list
valid names; they never fall back to the current target. For example, closing a
space uses `herdr-app do space.close --id <id> --confirmed true`, not `--space`.
Target IDs (`id`, `pane`, `space`, `terminal`) must be strings. Other non-null
types are rejected before a current-target default applies; null means omitted.
The main ones:

- Spaces: `space.new {name?, folder?, tab?, argv?, task?, machine?, focus?}`
  (machine: another machine from `hc machine ls`; omitted: the focused space's
  machine for keys and clicks, this computer for scripts; `""`: this computer.
  The space lives there, its tabs and splits stay there, and `spaces()` gives
  each space's `machine`, null here. Without folder, its terminals start in
  the focused terminal's folder when that terminal is on the same machine,
  else in that machine's home),
  `space.close {id?, confirmed?}`, `space.rename {id?, name}` ("": Herdr's name again),
  `space.move {id, index}`, `space.select {index | id}`, `space.next`, `space.prev`.
  With no `argv`, the target core chooses that machine's default shell (PowerShell 7 when available on Windows).
- Tabs: `tab.new {name?, space?, folder?, argv?, task?, focus?}` (argv: an
  agent to run, task: its first message). Agents run in your interactive
  shell (including fish), which stays open after the agent exits. A terminal
  that exits with a nonzero code within two seconds of launch shows an error
  toast with its exit code and last output lines. Or `tab.new {name?, space?, mod,
  props?, focus?}` for a tab whose only pane is a mod (a file, a board; split a shell
  in beside it like any tab), `tab.close {id?, confirmed?}` (closing the last tab
  closes its space and asks first unless confirmed),
  `tab.rename {id?, name}` ("": its number again), `tab.move {id?, index | by}` (by: places left (-) or right (+), skipping settled tabs as `tab.next` does, wrapping),
  `tab.select {index | id}`, `tab.next`, `tab.prev`,
  `tab.settle {id?}`, `tab.unsettle {id?}` (index, next and prev
  skip settled tabs).
- New spaces and tabs are shown at once. `focus: false` on `space.new` or
  `tab.new` keeps the shown space and the target space's selected tab (with no
  space shown, the new space is shown), for work the person looks at later;
  such tabs go last in their space, in the order made. `focus` is a boolean.
- Panes: `pane.split {direction: "right" | "down", pane?, argv? | mod?, props?}` (a new
  terminal, or a mod pane), `pane.close {pane?}`,
  `pane.zoom {pane?}`, `pane.focus {pane | terminal}`, `pane.go {direction}`,
  `pane.swap {pane?, direction | target}`, `pane.rename {pane?, name}` ("": unnamed
  again; `panes()[i].name`, kept with its tab), `pane.resize {direction, pane?, px?}` (moves
  the nearest border along that axis by px, default 40, as a drag would; a keyboard
  resize mode is a mod that runs it on h/j/k/l).
  `pane.zoom` also makes the pane its tab's focused one (the tab isn't
  selected); on the zoomed pane it unzooms and focus stays. A tab with one
  pane doesn't zoom, and a zoom ends when its tab is back to one pane.
  `pane.go` prefers the most recently focused pane along the nearest edge in that
  direction; unvisited panes fall back to overlap, then top/left layout order.
  `pane.go` also reaches visible mods whose `mod.json` says `"focusable": true`, and
  starts from that mod while it holds the keyboard.
  `pane.swap {direction}` uses geometry only. Focus history lasts until the window closes.
  `pane.swap {target}` trades the places of `pane` (default: the focused one) and
  `target`, another pane of the same tab; give `direction` or `target`, not both.
  A swap moves panes, not focus: the focused pane stays focused in its new place.
  `pane.focus {terminal}` prefers the first visible layout terminal block showing that
  address, then its model pane. Clicking a terminal block focuses it too.
  While a layout terminal block is focused, implicit split/close/zoom/go/swap and
  `terminal.show` fail, as do `terminal.open`/`terminal.keep` with place right/down.
  They never act on the terminal's source pane. An explicit `pane` still targets that
  model pane; composition edits belong to the mod (edit its layout instead).
  Closing panes, tabs or spaces ends the terminals in them. Core ends dependent
  children and keeps children started with `--outlive-parent` running.
  On cores older than 0.1.13, Herdr ends hidden children too, stopping at
  children with a pane or `herdr.space` label.
- Terminals: `terminal.open {argv?, folder?, place?, name?}` (`folder` sets the
  starting directory for tabs and right/down splits, with or without `argv`),
  `terminal.kill {terminal}` (ends the sub-agent tree, stopping at children with a
  pane or `herdr.space` label; core still applies parent-lifetime rules),
  `terminal.keep {terminal, place?}`, `terminal.park {terminal}`,
  `terminal.peek {terminal}` (peek over the tab, with keep-as-tab and close),
  `terminal.show {terminal?, pane?}`, `terminal.search` (screen and scrollback;
  find bar state stays with that terminal), `terminal.select_all {terminal?}` (selects the whole
  screen and scrollback for copying; only the alternate screen in vim and similar apps;
  Cmd+A on macOS, no default on Linux/Windows), `terminal.copy`, `terminal.paste` (copied
  files, such as Finder's or a clipboard manager's image, as if dropped; an image
  alone as `terminal.paste_image` pastes it), `terminal.paste_image` (Ctrl+V: an
  image, into a terminal on another machine: copied there, its path pasted; on
  Windows, clipboard text is pasted; otherwise Ctrl+V goes to the program, which
  reads the clipboard itself). TIFF and BMP clipboard
  images are converted to PNG before sending,
  `terminal.send_key {keys, terminal?}` (one key in keys.json syntax, defaulting to
  the focused terminal; requires an attached view and uses the terminal's current
  keyboard mode and typing connection),
  <!-- yuzora(chat): -->`terminal.send_text {text, terminal?}` (pastes text into the program's
  input as a person's paste does, without Enter; text with a line break needs a program
  that takes bracketed paste)<!-- /yuzora(chat) -->,
  `terminal.right_click {to: "program" | "menu", terminal?}` (where right-clicks go
  when the program takes the mouse; kept as its label `herdr.right-click=program`;
  Shift+right-click is always Herdr's menu),
  `terminal.scroll {lines | pages | to: "top" | "bottom", terminal?}` (moves Herdr's view of the
  history, not the program: negative lines or pages go up, toward history; pages may be
  fractional, one page is the terminal's rows; on the alternate screen, such as vim or less,
  there is no history, so nothing moves),
  `terminal.select {terminal?, at?: {row, col} | "cursor", to?: {row, col}, mode?: "cell" | "word" | "line"}`
  replaces the selection, starting at the program's cursor by default.
  With `to`, the view follows the exact moving end. Line mode with `to` covers whole screen
  rows, including blank and soft-wrapped rows. Without `to`, word and line still act like
  double and triple click.
  `terminal.adjust_selection {terminal?, direction}` (left, right, up, down, page_up, page_down,
  home, end, line_start, line_end; moves the selection's end and follows it in the view;
  fails with no selection), `terminal.clear_selection {terminal?}`.
  These default to the focused terminal, like scroll, and add no default keys or copy mode.
  `terminal.copy` copies the focused terminal's selection. `terminals()` and `focused()` expose
  `selection: {start: {row, col}, end: {row, col}} | null` when the selection changes.
  Start at the cursor with `terminal.select`; use `selection.end` as a copy-mode cursor.
  Cells are zero-based; rows count from the oldest retained history through the active screen,
  so output doesn't move an existing position unless history is pruned or reflowed.
  Selection endpoints are inclusive: start is the anchor, end is the moving end, even when reversed.
  Selection is null when absent or when no terminal view is attached.
  `terminal.pin {terminal, pinned}` (pins an agent to the top of the agent lists;
  kept on the terminal as `herdr.pinned`, so every Herdr client shows it, and
  gone when the terminal ends; read it as `agents()` `pinned`). Copy, paste, paste-image and implicit
  right-click targeting follow keyboard focus, including peek and floating terminals;
  with no terminal holding keyboard focus, they use the focused pane or block.
  Dragging a text selection past the terminal's top or bottom scrolls while held;
  releasing stops it. Programs that track the mouse still get their mouse events
  (hold Shift to select text instead). A drag stays with the terminal where it
  started, including its release outside the pane; other panes don't receive it.
  Shift+click with a selection moves its end to the clicked cell, keeping its start.
  Terminals display Kitty graphics, including Unicode placeholder images used by
  programs such as yazi; partial images and scrolling follow the placeholder cells.
- Agents: `agent.next`, `agent.prev`, `agent.select {index}`, `agent.focus {terminal}`.
- Layout: `layout.switch {name?}`, `layout.toggle {id}`, `layout.show {id}`, `layout.hide {id}`,
  `layout.resize {id, px | weight}`, `layout.select {stack, child}`, `layout.set {layout}`
  (personal tree edits; on shipped layouts only click/look fields change),
  `layout.reset {name?}` (reset a shipped layout and its clicks),
  `layout.clone {name, as?}` (duplicate, then switch; default `<name>-copy`).
- App: `mod.clone {name, as?}` (duplicate; default `<name>-copy`), `mod.open {name}` (again: closes it), `overlay.close {id?}`, `app.help` (again: closes it), `app.palette` (again: closes it), `app.settings {section?}`
  (sections: `look`, `machines`, `alerts`, `updates`, `privacy`, and `keyboard` on macOS; Machines lists, updates, renames and removes ssh machines; settings edit the same files you do).
  `app.check_updates` (check on demand, including when automatic checks are off), `app.download_update` (stage a release reported by `updates().app.available`), `app.update_core` (a newer herdr-core of this generation, terminals kept;
  never one a package manager owns), `app.welcome`, `app.whats_new`, `app.feedback {message?, from?}` (from `"person"` or `"agent"`; opens a review window, where the person can paste up to 3 screenshots; never sends until the person clicks Send), `app.reset`,
  `app.theme {name}`, `app.zoom_in`, `app.zoom_out`, `app.zoom_reset`,
  `app.update` (restart into a downloaded update),
  `app.restart` (save layout documents and restart without requiring an update;
  terminals keep running).
  Add machine lists all named ssh-config hosts in a scrollable list. Machines
  that need a password, a new host key or herdr-core installed show what to run
  in your own terminal; the picker updates once it is added. Other machines are
  added quietly. Update remote cores older than 0.1.13 from Settings → Machines so children started there end with their parent by default.
  If a Linux server reports that programs stop at logout, its
  added card warns that agents stop when you disconnect and offers the administrator's
  `sudo loginctl enable-linger -- <user>` command with Copy. A warning mark in
  Settings > Machines and the sidebar opens that card; it clears automatically
  after the administrator enables lingering. Older cores show no warning.
  Login guidance includes Copy. A machine that needs a login shows
  `hc machine login <name>` with Copy in Settings > Machines, its sidebar group,
  the welcome screen and the failed New space toast. If a remote machine was rebuilt
  or replaced and a different core answers there, its sidebar offers Connect:
  explicitly forget the old identity and pair again with the same name and target.
  Other unreachable machines don't offer this.
- Window: `window.minimize`, `window.maximize` (or back), `window.close`.
- macOS: `app.quit`, `app.hide`, `app.hide_others`, `app.show_all`.

When the user runs a command without a required name (a key, a click), Herdr
asks them. **You never get a dialog**: pass every required argument, or the
command says what's missing.

From a shell:

```sh
herdr-app do tab.new --name "fix login" --argv '["claude"]' --task "look at the login bug"
herdr-app do pane.split:right
herdr-app ls          # spaces, their tabs and terminals (sub-agents under their parent)
herdr-app status      # what's on screen: layout, focus, overlays, zoom, errors from files and mods
herdr-app commands    # every command and its arguments
```

`herdr-app do` prints what the command made (`{ "space", "tab",
"terminal" }`, `{ "pane", "terminal" }`) or `{ "error": "..." }` and exits 1.

## The person: `settings.json`

What's about the user, never a look:

```json
{ "zoom": 1, "sounds": { "enabled": true } }
```

- `layouts` holds choices made in Settings > Look, under
  `layouts.<layout name>.<option key>`. A chosen value is saved even if it
  equals the declared default. Unknown keys and outdated values stay in
  the file. Missing or invalid choices use the layout’s declared defaults.
  Updating, resetting or re-syncing the layout keeps these settings.
- `zoom` scales the whole app: terminals, mods, the layout's px sizes
  (0.5 to 3; the zoom keys change it). Write sizes as designed at zoom 1.
- `sounds`: `{ "enabled": true, "done": "<file>", "blocked": "<file>" }`.
  When an agent needs the person, or finishes while they aren't looking at
  it, Herdr plays a sound and (unless they're looking) posts a toast that
  goes there when clicked. `done` / `blocked` replace the bundled MP3s
  (path absolute or relative to `~/.config/herdr-app`). Changes apply live,
  including the Play buttons in Settings > Alerts.
- `core`: the herdr-core binary to use, when it isn't where Herdr looks
  (PATH, the login shell's PATH, `~/.local/bin`, Homebrew, mise, Nix,
  cargo). Read at start.
- `wsl`: Windows only. Choose the distro for **This computer** in Settings → Machines,
  then Restart (or run `app.restart`). The app and `appHome()` stay on Windows.
  Setup can install `hc` in the distro or continue without WSL. Herdr keeps the
  distro running after the window closes and releases it when you switch environments.
- `worktrees`: `{ "directory": "~/Developer/worktrees" }` sets where the shipped
  New worktree dialog creates checkouts: `<directory>/<repo>/<branch>` (branch
  slashes become dashes). Default: `~/.herdr/worktrees`. Use an absolute path or
  `~` / `~/...`; Windows paths work too. The setting lives in this app's
  settings.json; the path and `~` refer to the space's machine, including remote
  spaces. Read when New worktree opens; existing checkouts are not moved, and
  Open / Remove worktree still use Git's checkout list. No mod clones needed.
  The app does not read the TUI's config.toml; set its `[worktrees] directory`
  to the same place if both should create checkouts together.
- `terminal_line_height` (default 1, 0.8..2), `terminal_cell_width`
  (default 1, 0.8..2) and `terminal_scroll_speed` (default 1, 0.1..5):
  terminal row height, column width and wheel/trackpad speed, used where the
  layout leaves them unset.
- `font`, `font_size`, `font_weight`, `font_weight_bold`, `ui_font`: used where
  the layout doesn't set its own. Herdr (main) leaves these unset. Bigger panels: `zoom`.
- `font_ligatures`: programming ligatures are off by default; set `true` to
  enable them in terminal fonts such as JetBrains Mono and Fira Code. The cursor
  and background changes (including selections) break ligatures so individual cells stay clear.
- `terminal_rtl` reorders right-to-left text in terminal panes. Off by default.
  Programs that already reorder RTL text, such as terminal Emacs, will show it
  reversed. RTL columns separated by spaces can swap, and some Arabic letters
  may stay disconnected.
- `theme`: a theme name or `{light, dark}`; used where the layout sets none.
  The theme picker overrides any layout and stays on that layout.
- `colors`: theme color overrides (`{"accent":"#ff8800"}`), with the same
  precedence as fonts.
- `appearance`: `"light"` or `"dark"` always; absent, the system's. A layout
  with a light and a dark theme shows the matching one.
- `updates`: `"auto"` (default) checks hourly, downloads and stages app updates,
  and installs them on quit, on Restart to update, or on the next launch after
  a crash. The first launch after the swap updates herdr-core within the same
  generation and keeps its terminals running. `"notify"` checks hourly and
  offers Download when an app update is available. `"off"` checks only on
  Check now or `app.check_updates`. In both modes, choose Download and then Restart
  to update. Core updates are manual. A nonempty `HERDR_APP_NO_UPDATE` value
  other than `0` or `false` overrides the setting and disables in-app updates.
  On macOS, Finder and Dock launches don’t inherit shell environment variables.
  Set `"updates": "off"` in `settings.json` for GUI installs, including Homebrew casks.
  Package-managed cores stay with their package manager; Settings shows available releases.
  A core update error can be dismissed with its × or `overlay.close {id:"core-update-error"}`
  until the error changes or the update recovers.
  Settings → Updates keeps app and core actions together;
  its What's new button opens the waiting update's release range, or this
  version's notes, in the What's new window. Reading never clears the waiting-update dot.
  Rare spotlight releases open What’s new after restart, once; otherwise a
  quiet Updated pill lasts for that launch. A build from source never updates.
  Curated notes come from the bundled root `CHANGELOG.md`; remote notes and
  media are optional. `update-notes.json` records the last successful app
  version and presented spotlights; `update-notes-cache.md` caches remote
  notes; `update-notes-media/` caches HTTPS images (including animated WebP clips),
  referenced below its item in the changelog as `![label](https://...)`.
  Each version uses `### New` with `- **Headline.** detail` highlights and
  `### Fixed` with short bullet items. Unsectioned bullets are plain items.
  Notes expose `items` with `headline`, `detail`, `fixed`, and cached `media`
  objects (`path`, pixel `width`, pixel `height`). Highlights use matching cards:
  edge-to-edge media at its original aspect ratio, then headline and detail.
  For local release-media previews only, launch with
  `HERDR_NOTES_MEDIA_DIR=/var/tmp/herdr-notes-media`: URLs under
  `https://media.herdr.dev/<version>/<scene>.webp` use that directory's
  `<version>/<scene>.webp` instead of downloading. Without the variable,
  media uses the normal HTTPS cache.
  Mods use `updates().notes` and `presentUpdateNotes([version])` only
  for spotlight entries actually shown expanded, not collapsed headlines.
  macOS releases require Apple Silicon; Intel Macs must build from source.
  Keep signed macOS bundles unchanged: don't edit their Info.plist or
  re-sign them. On launch, an installed macOS bundle creates or repairs its
  own `~/.local/bin/herdr-app` symlink, leaving personal files and other
  apps' links alone. Disk-image and translocated launches don't create it.
  Finder launches load the login shell's PATH, with the usual install
  folders as a fallback.
- `option_as_alt`: macOS only, `"auto"` (default), `"on"`, `"off"`, `"left"`, or `"right"`.
  Available in Settings → Keyboard.
  `"auto"` sends Option as Alt on US, US International, ABC and ABC-India;
  other layouts keep native Option text and dead keys. `"on"` enables terminal
  Alt shortcuts (including Option+E without composition); `"off"` keeps native
  Option input on every layout. `"left"` / `"right"` makes only that Option
  key act as Alt; the other types characters. Changes apply immediately, including layout
  switches. Linux and Windows are unchanged.
- `minimum_contrast`: terminal text contrast ratio, `1` (default) leaves
  program colors unchanged. Set it to `1.6` to enable the previous readability
  adjustment, or another number from `1` to `21`. Text below that ratio is
  replaced with near-white or near-black, whichever contrasts more with its
  background; this is a threshold, not a guaranteed resulting ratio.
  Box/block, Powerline and sprite glyph colors are never adjusted.
  Changes apply immediately, including text already on screen.
- `clipboard_write`: `false` blocks terminal programs from writing the local
  clipboard (default `true`, including remote terminals attached in this window).
  OSC 52 accepts base64 UTF-8 text up to 1 MiB: `c` writes the system clipboard,
  `p` writes Linux primary selection. `s` is ignored; cut buffers `0`–`7`
  are treated as the system clipboard.
  Clipboard reads (`?`) are never allowed.
- `copy_on_select`: copy a mouse selection to the clipboard on release (default
  `true`). Set `false` to leave the clipboard untouched while keeping the selection
  visible; `terminal.copy` (Cmd+C/Ctrl+Shift+C) still copies it. Where Linux
  supports PRIMARY, terminal selections set it independently of this setting
  and middle-click pastes it. On Wayland without PRIMARY support, middle-click
  pastes clipboard text. Middle-click pastes the clipboard on Windows and does
  nothing on macOS. Programs that capture the mouse still receive middle-clicks.
  Hold Shift while dragging in programs that capture the mouse.
- `pane_scrollbars`: `false` hides the scroll position thumb at a terminal
  pane's right edge (default `true`). It shows only when the pane has
  scrollback — never on the alternate screen (editors, pagers) — and
  drags to move through it.
- `telemetry`: `false` stops anonymous usage data and deletes what wasn't
  sent (on when absent; Settings → Privacy shows each report word for
  word, and `telemetry()` in mods). Once a day the app sends counts:
  version, OS, which known agents ran, how many spaces, tabs and
  terminals, which layouts, shipped mods and commands were used. Never
  terminal content, names of files, folders, spaces or the person's own
  mods; nothing from herdr-core. `DO_NOT_TRACK=1` or `HERDR_TELEMETRY=0`
  turns it off for one run. A build from source never sends.

## Programs: `programs.json`

Every pane, agent and terminal carries `program`: its name, icon and tile,
from one table, so every mod shows the same, and the app's own toasts
("Kiro finished") use the same names. An agent's own report wins;
else the program the terminal runs (an interpreter shows what it runs:
`node .../vite` is Vite, `npx vitest` is Vitest); shells are `shell`,
anything unlisted is `program` with a color of its own. The built-in table
has 124 programs (agents, editors, runtimes, tools, databases, infra);
`programs.json` here adds to it or changes entries field by field:

```json
{ "programs": {
    "lazygit": { "name": "Git", "tile": "#f05032" },
    "mytool": { "name": "My Tool", "icon": "my-icons/mytool.svg", "tint": true,
                "tile": "#334155", "color": "#ffffff", "match": ["mytool-dev"] } },
  "shells": ["xonsh"], "interpreters": ["pipx"] }
```

- `icon`: a path in the home folder. `tint: true` for a one-color glyph
  (drawn in `color` on a tile, or the text color), false for a picture.
- `match`: other process names (or agents' `app` names) for the entry.
- `run`: how to start it (`["agent"]` for Cursor), for agents people start
  from a menu: `knownAgents()` lists the entries with one, and whether this
  machine (or another) has them installed. For example, override
  `"claude": { "run": ["my-claude"] }` or add
  `"claude-alt": { "name": "Claude (alt)", "icon": "icons/claude.svg", "run": ["my-claude-alt"] }`
  inside `programs`. Use programs or shell functions, not aliases (the launcher
  does not expand them). On macOS both checks and the menu launcher load login profiles before
  running the agent and leaves an interactive login shell when it ends.
  Codex starts as `codex --no-daemon`: a shared Codex daemon would make later
  sessions use the first terminal's identity and stop with it.
  An explicit key still wins over another entry's `match`, so a personal
  `"python3": { "name": "…" }` keeps its name; only the generic `agent`
  fallback yields to a `match` (Cursor's process is `agent`).
  On remote Unix machines, both the installed-agent check and launcher load
  that user's login/interactive shell for sh, bash, zsh, dash, ksh and fish, so
  its PATH includes shell-configured tools. Other shells keep the sh launcher.
  Local Linux launches keep interactive non-login shells. Local and remote checks
  include functions in bash and zsh; fish checks find executables only. Installation
  checks are cached for up to a minute; changing the commands checks again.
  Invalid JSON is reported in `programs.error` (a valid file has no error).
- It follows what runs in the terminal now (lazygit, nvim), else what it
  started with.

## Mods: `mods/<name>/`

```
~/.config/herdr-app/mods/<name>/
  main.js       the mod's view, if it has one
  link.js       the terminal link handler, if it has one
  mod.json      where it first appears: { "place": "right" | "left" | "top" | "bottom" | "none", "size": 320 }
  *.js, *.svg   more modules ("./ui.js"), its own icons
```

- `"focusable": true` in `mod.json` lets `pane.go` give a shown copy the keyboard.
  It gets `"focus"` from `nextCommand()`: focus your own handle then
  (`this.handle.focus()`) and handle keys with `on_key_down`. The copy gets `"focus"`
  again after a popup over it closes. Leave with `run("pane.go", {direction})`.
  Without this opt-in, navigation and clicks stay unchanged.

- `"palette"` in `mod.json` adds entries each time the command palette opens.
  For example, `"palette": [{ "title": "TUI sessions", "command": "mod.open", "args": { "name": "tui-sessions" }, "words": "agents" }]`.
  Use an app command with its required arguments in `args`, or this mod's own
  `<mod>.<command>` with no arguments. A mod command needs a shown copy listening
  with `nextCommand()`. Use `mod.open {name}` to open a mod as an overlay, or
  `tab.new {mod, props}` to open one with props. `group` defaults to "Mod"
  ("Recent" is reserved). `words` is an optional string of search terms.
  Malformed entries and duplicate command and argument pairs are skipped.

- The first time Herdr sees a folder, it docks one copy per `mod.json` into
  the shown layout (`"none"`: only where a layout or another mod puts it).
  After that, the layouts decide. Saving any file reloads every copy in place
  (not files the app writes: `jsconfig.json`, `.d.ts`, hidden ones,
  `node_modules`). The old build's tasks and timers stop: a loop ends at its
  next `cx` use. A broken save keeps the old version running and shows in
  `herdr-app status`; its top-level code has already run, so keep side effects
  on `globalThis` out of the module's top level.
- A copy starts the first time it shows, then stays alive while its block is in
  the layout, shown or not (a hidden column, the other child of a stack, a pane
  in another tab or behind a zoom): switching back finds it as it was. Its
  timers keep running while hidden, so poll gently. Another layout starts its
  mods fresh (pane mods belong to their tab and stay); a block removed or given
  another mod or props starts over. `<mod>.<command>` reaches shown copies only.
- Images and SVGs are referenced from `~/.config/herdr-app`:
  `image("mods/<name>/logo.svg")` (full color), `svg("mods/<name>/icon.svg")`
  (tinted with the text color). Saving an asset under `mods/` updates every
  mod showing it, including images that were missing or invalid on first load.
- Read the default layout's `sheet-side`, `sheet-tabs` and `sheet-pane`
  as examples of sidebar, tab and pane header mods.
  The shipped `spaces`, `agents`, `tabs`, `pane`, `workspace-chrome`,
  and `workspace-status` are available for personal layouts. Other examples
  include `menu`, `prompt`, `confirm`, `help`, `toast`, Terminals'
  `picker`, `peek`, and `worktree` (git worktrees as spaces: the space menu's and the + menu's New worktree,
  Open worktree (the repo's checkouts, filtered; one already shown is gone
  to) and Remove worktree open it as a dialog with props `{space, folder?,
  action: "new" | "open" | "remove"}` (the repo: folder, else where the
  space's first terminal is), or with `{branch, tab?, argv?}` to make one at once with
  that first tab; checkouts go to
  `<worktrees.directory>/<repo>/<branch>` on the space's machine (default
  `~/.herdr/worktrees`; see settings.json above); the
  default sidebar nests worktree spaces under their repo's and shows each
  space's repo, branch, ahead/behind and uncommitted changes). Shipped mods
  are Herdr's; duplicate with `mod.clone` before editing.

### Terminal link handlers

In `mod.json`, declare what the mod can open:

```json
{"place":"none","link_handlers":[{"kind":"file","pattern":"(?i)\\.png$"}]}
```

Herdr offers the same URLs and paths it detects for native clicks, including
recognized paths that are missing or remote. Rules use Rust regex search.
File rules match decoded `file:` paths, and URL rules match the full URI.
Each mod gets the link kind from its first matching rule. Plain paths use the
native diagnostic suffix fallback. Bare filenames and backslash paths are skipped.
The first time a mod has link rules on a personal layout, Herdr adds it to
that layout. Edit `link_handlers` to reorder or remove it.

Export `handleLink(click)` from `link.js` (it can be async). It receives
`{link, source}` and can import the usual functions from `"herdr"`. The source
names the clicked terminal and its machine, cwd, pane, tab and space.
`link.raw` keeps the original text or the OSC 8 destination. `link.path` is
null for remote, unresolved or non-UTF-8 paths. Plain paths can carry a
`:line` or `:line:column` suffix, exposed as optional 1-based `link.line` and
`link.column`. Line ranges (`:5-12`, `#L5-L12`, `#L5-12`) and anchors (`#L5`)
set `link.line` to the first line. A column needs a valid line. Herdr keeps a
verified literal filename intact and can report coordinates even when
`link.path` is null.
File URIs have no coordinates. Herdr can verify their local paths when the
host is empty or `localhost`. With WSL active, verified guest files give the
handler a Linux path, even if Windows opens the file. A link handler starts
without opening a view and shares `localStorage` with views of the same mod
with null props.
Return `"handled"` when done or `"pass"` to try the next matching mod.
If all pass, a local terminal uses the usual opener target. A matched file
from a remote terminal has no opener target. A handler has 30 seconds to
answer. A load or handler error stops the click, shows a toast and appears in
`herdr-app status`.

### Check before you finish

```sh
herdr-app check ~/.config/herdr-app/mods/<name>
```

Loads and renders the mod's view if it has one. It validates link rules.
For mods with link rules and standalone link mods, it verifies that `link.js`
exports `handleLink` without running the module or its imports. It exits
nonzero with the exact error. Run it after every change.

`init()` runs for real during a check. Import `checking` from `"herdr"` and
use `if (checking()) return;` before starting helpers or writing files.
`checking()` is true throughout a check and false in a live window.
`exec`, `hc` and `writeTextFile` still run during checks and warn when called.

### A mod

```js
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { exec, spaces, theme, run } from "herdr";

export default class Branches extends View {
  init(_props, cx) {
    this.branch = {};
    cx.timer.every(3000, (cx) => this.refresh(cx));
    this.refresh(cx);
  }

  refresh(cx) {
    cx.spawn(async (cx) => {
      for (const p of spaces()) {
        // on: a space on another machine runs git there.
        const r = await exec("git", ["branch", "--show-current"], { cwd: p.folder, on: p.machine });
        this.branch[p.id] = r.stdout.trim();
      }
      cx.notify();
    });
  }

  render(cx) {
    const t = theme();
    return v_flex().size_full().bg(t.surface).p(10).gap(4).text_size(13).children(
      spaces().map((p) =>
        h_flex().id(`b-${p.id}`).gap(8).hover((s) => s.bg(t.raised))
          .on_click(() => run("space.select", { id: p.id }))
          .child(div().text_color(p.active ? t.foreground : t.muted).child(p.name))
          .child(div().text_color(t.dim).child(this.branch[p.id] ?? ""))));
  }
}
```

Rules:
- `main.js` default-exports a class extending `View`. `init(props, cx)` runs
  once; `render(cx)` describes the UI and runs again after `cx.notify()` and
  whenever Herdr's live data changes (spaces, agents, terminals, focus,
  theme, shared state). Don't poll those.
- Module code runs once per source version and is shared by copies, even after all
  copies close. Keep instance state and host calls in constructor/init, not module
  scope. Each copy gets its own instance and tasks. Views with the same mod
  and props share live `localStorage` values.
- **Never keep a `cx` and use it later.** Every callback gets its own:
  `on_click((event, cx) => …)`, `cx.spawn(async (cx) => …)`,
  `cx.timer.every(ms, (cx) => …)`.
- No `setTimeout`/`setInterval` (use `cx.timer`), no top-level `await` (use
  `cx.spawn` in `init`). Anything slow goes through `exec` or `fetch`.
- Size: put `.id("root").on_size_change((size, cx) => { this.size = size; cx.notify(); })`
  on the root `div()`, `h_flex()` or `v_flex()`. It reports `{width, height}`
  in logical pixels after the first layout and whenever the size changes,
  even with the pointer elsewhere. It does not change `props()`.
- Cleanup: an optional `async close(cx)` on the exported `View` gets one final
  call when its pane, tab, layout-owned slot or overlay goes, and on app quit.
  It is not called for a hidden copy or an inactive tab. Start cleanup inside
  `close()`; don't await work started earlier. Await cleanup directly,
  for example `async close(cx) { await exec("hc", ["kill", this.browser]); }`.
  Closing stays responsive: cleanup has at most 250 ms (shared across copies
  on quit), then unfinished tasks are cancelled. On quit, use `exec(...)` and
  `run("terminal.kill", { terminal: address })`: those go out before the event
  loop stops; other commands may not run. An `exec` already started keeps
  running; don't start new long-lived work in `close`. This is best-effort,
  not a guarantee after a crash or forced termination.
- Use `theme()` colors so the mod follows the user's theme.
- **Animate natively, never with a timer.** Every redraw of a mod redraws
  the whole window, so `cx.timer.every(90, () => cx.notify())` for a
  spinner costs real battery. Use `.frames(["⠋", "⠙", …], 90)` (shows
  each string in turn as the element's text), `svg(arc).spin(900)` (turns
  an icon once every 900 ms: a ring spinner, e.g.
  `mods/workspace-chrome/spinner.svg`), or `.loop("opacity", { from:
  0.4, to: 1, period: 1200 })` (also width, height, left, top), and
  `.transition(...)` for changes: they run without your script and stop
  when not shown. Timers are for data (a clock, a fetch), and only as often
  as what they show changes. Mod timers keep running while the window is
  hidden. To pause a stream or poll, check `window()?.visible` in the timer
  and stop when it turns false. Read it in `render` and restart when true.
  `window()` is null when there is no window (`herdr-app check`), so use `?.`.
  See `herdr.d.ts` for what each platform reports.
- **Keep a costly part out of frequent redraws.** A view that redraws often
  (a text field) beside one that is costly to draw (a long list of messages)
  redraws both. Make the costly part a nested view, `cx.new(Class, props)`
  in `init`, and mount it with `.child(entity.cached())` in an element with
  a size: it is drawn again only when it changes, which is when it renders
  after `cx.notify(entity)`, `entity.set_props(...)` or its own
  `cx.notify()`, when host state (`theme()`, `panes()`, …) changes, or when
  its size does. Notify it whenever what it shows of the mod's own state
  changes, including state it reads from its parent.

### UI

Chained builders with GPUI's snake_case names: `div()`, `h_flex()`,
`v_flex()`; `.size_full()`, `.flex_1()`, `.gap(n)`, `.p(n)`, `.px(n)`,
`.w(n)`, `.h(n)`, `.items_center()`, `.justify_between()`,
`.overflow_y_scrollbar()`; `.child("text")`, `.text_size(n)`, `.font_semibold()`,
`.truncate()`, `.text_color(c)`; `.bg(c)`, `.border(1)`, `.border_color(c)`,
`.rounded(n)`; `.id("unique")` then `.on_click(...)`, `.on_mouse_down("right", ...)`,
`.hover((s) => s.bg(c))`, `.on_scroll_wheel(...)`, `.on_pinch(...)`. Mouse buttons are `left`,
`right`, `middle`, `back` and `forward`; the last two are the mouse's side buttons. Keyboard: `this.h = cx.focus_handle()`
in init, `.track_focus(this.h).on_key_down((e, cx) => …)`, `this.h.focus()`.
`ScrollHandle` from `gpui-base` scrolls a plain `overflow_*_scroll()` or
`overflow_*_scrollbar()` area from code. Create `this.scroll = ScrollHandle.new()`
in `init`, attach `.track_scroll(this.scroll)`, then call
`this.scroll.scroll_to_item(index)` to reveal a zero-based direct child with
only the movement needed. Requests run once after layout; visible children stay put.
It also says where the area is, as does a virtual list's `VirtualListScrollHandle`:
`offset()` (`{x, y}`, counted up from 0 at the start), `content_size()` and
`viewport_size()` (`{width, height}`). They are in the px you write, whatever the
zoom, and are the last layout's: all zero before the first frame, kept while the
area is hidden, and a `scroll_to_*` request shows in them once it has run, not
right away. `content_size()` includes padding and is never smaller than the viewport.
The area is at the end when `offset().y + viewport_size().height >= content_size().height - 1`.
Event positions and `on_size_change` sizes are window px: divide them by
`settings().zoom` before mixing them with these. `list` and `uniform_list` take no handle.
Lazy lists: `list` and `uniform_list` come from `gpui-kit`, where `div` is;
`v_virtual_list` and `h_virtual_list` come from `gpui-base`. They need a
definite height from their container: a `flex_1()` chain with no explicit
`h(n)` anywhere lays out at zero and draws nothing. `track_scroll` works on a
plain scroll area and the virtual-list pair; `list` and `uniform_list` keep
their own position, so pair a `Scrollbar` of the same id instead.
`.on_drop((event, cx) => …)` on a plain layout element receives external files as
`event.paths` (absolute paths). The feedback form accepts dropped images with
the same limits, previews and removal as picked images.
`.id("file-row").drag_paths([absolutePath], { on: machine })` makes a plain layout
element a file/folder drag source for terminals. Omit `on` (or use null)
for local paths; remote paths retain their source machine. Ordinary clicks
still work; dropping outside a terminal cancels without pasting.
A terminal on the source machine receives quoted paths without Enter.
Local files dropped onto a remote terminal are copied there like an OS file
drop; local folders and remote paths dropped onto another machine are refused.
Paths containing control characters are rejected, including clipboard files.
`.on_hover((hovered, cx) => …)` reports pointer entry and exit on buttons
and other interactive controls too.
`.on_mouse_move` and `.on_mouse_up` fire only over the element. For a drag that
should keep following the pointer once it leaves (dragging a tab off the bar),
use `.on_window_mouse_move((e, cx) => …)` and `.on_window_mouse_up("left", (e, cx) => …)`
on a plain layout element. They observe moves and matching releases in the
window, including over terminals, without affecting normal event handling.
Positions are in window pixels, with `local_position` relative to the
element's box. Track a left drag while `pressed_button === "left"`. If it
ends outside the window without a release event, cancel on the next move
that reports no left button.
`.when(cond, (el) => …)`, `.children([...])`. Controls from `gpui-base`
(`Button`, `Checkbox`, `Switch`, `InputState` + `Input`) are unstyled: style
them. Text states (`InputState`, `TextareaState`, `EditorState`) take the
keyboard with `focus()` and give it back with `blur()`. Herdr then hands the
keyboard to the dialog or pane, and the field stays usable. `release()` frees
the state. Text: `TextView.markdown(id, text)` renders Markdown.
`.raw_html(false)` shows embedded HTML tags and blocks as literal text.
`.stream_fade(ms)` fades in, over `ms`, the text a longer Markdown string adds
to the last one, as streamed chat text does; any other string shows at once.
Markdown autolinks stay clickable. With
`.selectable(true)`, `.on_selection_change((s, cx) => …)` gets a settled
selection or `null` when it clears. `s.text` matches what copying the selected
text in that view gives you. When `s.range` is present, use
`markdown.slice(s.range.start, s.range.end)` to get the original Markdown.
`.highlight_range(start, end, color)` paints behind the text rendered from any
Markdown source range, including offsets found with `markdown.indexOf(query)`.
When `s.position` is present, place a popup with
`openOverlay({ mod: "selection-actions", kind: "popup", at: s.position })`.
`EditorState.new({
language, value, readonly, font_family: settings().font_family, syntax: {
keyword: theme().ansi5, ... } })` + `Editor.new(state)` is a code view (readonly)
or editor with syntax highlighting, line numbers and folding. For Markdown
source, set `language: "markdown"` or `"md"`. The `syntax` keys are `heading`,
`strong`, `emphasis`, `code`, `quote`, `list`, and `link` (the URL). Use
`theme()` colors for light and dark layouts. Built-in syntax colors use a
dark-editor palette. Call
`state.set_soft_wrap(wrap)` from a view callback to switch between wrapping
long lines and scrolling sideways while keeping the editor's text and selection.
Tab indents by 2 spaces. Set `tab_size` (1 to 16) for the number of spaces per
indent and the spacing of the indent guides. Set `hard_tabs: true` to insert
literal tabs. The text renderer chooses the displayed width of tab characters.
Once a file's style is known, call `state.set_tab_size(4, false)`.
A viewer opens beside the shell as a pane: `pane.split {direction, mod, props: { file }}`.
The full surface is in `gpui-kit.d.ts` next to this file.

### The `herdr` module

All of it is in `herdr.d.ts`. In short:

- Live data: `spaces()` (each with its tabs, status, name, named, folder,
  machine, branch), `machines()` (name, null for this computer; layout:
  `loading`, `ready`, or `unavailable` on this connection; loading ends on
  the first read even if it fails, and offline machines are unavailable),
  `agents()` (status, app, space, tab, pinned, focused and `since`, which is
  null when the initial time is unknown and stays the same when looking at a
  "done" agent on any Herdr client turns it "idle"), `terminals()` (every core
  terminal), `focused()`, `layout()`, `theme()` (every color by
  name: background (the terminals', cards), canvas (behind cards), chrome
  (sidebars, bars), surface, popover, raised, hover, selected, border,
  input (a stronger border), foreground, muted, dim, accent,
  accent_foreground, solid and solid_foreground (a primary button),
  selection, working, blocked, done, idle, unknown, ansi0..15; light and
  dark themes name the same ones), `settings()` (with `dark`: the
  appearance now), `keys()`, `commands()` (every app
  command, its arguments and what it does), `layouts()` (the layout names).
  `focused().agent` is the agent an agent block shows.
  `focused().space`/`tab` describe the current window context. With a layout terminal
  block focused, `pane` and `shown` are null; `terminal` and `cwd` describe that block,
  not its source pane. A terminal in a window (`openOverlay` with a `layout`) that has
  the keyboard is reported the same way; pane commands without a `pane` still act on
  the focused pane under the window. Check `focused()?.pane` before offering pane controls.
  `panes()` still lists only model panes; none is focused while a terminal block is.
  `terminalRows(terminal, from, count)` reads up to 128 terminal rows with their cell
  text, widths and wraps for copy-mode motions and searches, or returns null without
  an attached view. Reading rows does not subscribe to terminal output.
  For composition navigation: `run("pane.focus", {terminal: nextAddress})`.
  Terminal copy/paste and implicit right-click routing follow the focused block.
- Floating: `placement()` (null unless this copy floats).
- Act: `run(command, args)`.
- Overlays: `openOverlay({ mod, props, kind: "dialog" | "popup" | "window", width, height, at, frame })`
  returns an id; the mod gets `props().overlay` and closes itself with
  `closeOverlay(id)`; Esc closes the top dialog or popup. `frame: "none"`
  drops Herdr's border, corners and shadow so the mod draws its own.
  `notify({ title, body, level, icon, timeout })` posts a notification, drawn
  by the layout-chosen mod (default: `toast`).
- Windows (`kind: "window"`): stay open until closed, over the layout and
  under dialogs; a press the mod doesn't stop drags it (stop it on your
  controls, like a title bar's buttons), it stays where dropped, and the one
  pressed last is on top. Sized by content unless `width`/`height`; at `at`
  or centered. `key: "name"` remembers its spot (opening that key again
  replaces it); `keep: true` with a key reopens it on the next start. A
  layout switch closes windows; kept ones come back with their layout.
  A window can hold a layout, terminals too: a terminal keeps its presses
  (selecting text), so give it a mod block to drag by, a title bar:
  `openOverlay({ kind: "window", key: "t7", width: 600, height: 400, layout: { type: "column", children: [{ type: "block", size: { px: 28 }, content: { mod: "my-titlebar" } }, { type: "block", content: { terminal: "t7" } }] } })`.
- Machine: `exec(cmd, args, { cwd, on, timeout })` (the user's real environment; use this,
  not `process.run`; `on: space.machine` runs there, omitted means local).
  `timeout` is milliseconds, defaults to 30,000 and is capped at 600,000 (10 minutes),
  locally and remotely. It rejects on timeout, if the program cannot start or the machine cannot be reached.
  `hc(args)` (`hc read <t>` gives a terminal's text),
  `home()`, `appHome()`, `playSound("done" | "blocked" | file)`.
  `knownAgents({ on })`: the agents people can start (programs.json's
  `run`), most picked first, each `installed` or not there (asked of the
  shell agents start in; a remote Unix machine's login/interactive shell when supported);
  rejects if the check fails (failed checks are not cached); start one with `argv: agent.run`.
  `pickFolder({ prompt })`: the system's folder picker (here only),
  resolves with the folder or null.
  `pickFiles({ prompt, multiple })`: the system's file picker (here only),
  resolves with the files' paths or null on cancel, and rejects if the picker fails
  or a path cannot be represented as a string.
- Files: `readTextFile(path, { on })` (here, or on that machine),
  `writeTextFile(path, text, expected)` (here only), and
  `watchFolder(dir)` (here only; poll a remote space's folder): resolves with the changed paths the next time anything
  under `dir` changes. In WSL, use Linux paths for guest files and watch results.
  `appHome()` stays on Windows.
  On Linux, Git-ignored directories and Git objects are skipped,
  and trees above 4096 non-ignored directories reject the watch; use a timer fallback.
  <!-- yuzora(perf): -->
  macOS and Windows watch recursively, but skip paths inside a directory that
  `dir`'s own `.gitignore` or `dir/.git/info/exclude` ignores (`target/`, `node_modules/`;
  watching `repo/src` doesn't read `repo/.gitignore`): a mod that needs those changes polls
  with a timer. An ignored file itself (`.env`) is still reported, and so is everything in `.git`.
  <!-- /yuzora(perf) -->
  A returned root path means refresh everything (the pending paths are bounded).
  At most 64 folders can have pending watches at once; further folders reject.
  Idle watches can be reclaimed to make room, so reload when starting a watch.
  The returned promise also has `cancel()`: keep it and cancel when you stop
  showing the folder. Cancellation resolves with `[]` and releases this call
  without stopping other callers: `const watch = watchFolder(dir); watch.cancel();`.
  Closing a mod copy cancels its pending calls.
  `cx.spawn(async (cx) => { for (;;) { await watchFolder(dir); this.reload(); cx.notify(); } })`.
  Files and Changes coalesce watch events and poll while the window is focused.
  Polling starts at 10 seconds, and both kinds of refresh wait longer after slow Git scans.
- Window title: `setWindowTitle(title)` sets the OS window's title, which window switchers,
  taskbars and time trackers read. The last call wins; `null` restores `Herdr`. Call it when the
  title changes, not on every render.
- App icon badge: `setBadge(text)` puts `text` on the app's Dock icon (macOS; other platforms
  ignore it), e.g. `setBadge(blocked ? String(blocked) : null)`. The last call wins; `null` or `""`
  clears it.
- `notify({ ..., action: { name, args } })`: the toast runs the command when clicked.
- This copy: `props()`, `shared(key)` / `setShared(key, value)` (every mod
  sees it; setting re-renders all), `nextCommand()` (key commands for this
  mod: `cx.spawn(async (cx) => { for (;;) { const c = await nextCommand(); …; cx.notify(); } })`).

Mods are trusted code: commands and network access (including `fetch`) are unrestricted.
Other built-ins: `localStorage` (shared by mod and props), `console.log`, `fetch`,
`import * as fs from "fs/promises"` (read in home, write under `~/.config/herdr-app`).

## herdr-core (`hc`)

`herdr-app --skill` prints the manual for driving this window;
`hc --skill` prints the manual for running and coordinating programs and agents,
including a small herdr-core skill you can install with the user's permission.
`herdr-app commands` lists app commands and arguments without needing an open window.

- `hc ls --json`, `hc read t3 --lines 50`, `hc run --json --cwd <dir> --label k=v -- <cmd>`,
  `hc label t3 k=v`, `hc send t3 "text"`, `hc wait t3`. `hc --help` for all.
- Other machines: `hc machine ls`; `hc run --on <machine> ...` starts a
  terminal there (`vps/t7`), `hc exec --on <machine> git status` runs one
  command there and prints exactly its output.

## Keep in mind

- A task's `cx` belongs to the copy that started it: `cx.notify()` redraws
  that copy, even when another copy woke it (a shared promise).
- One mod per idea. Don't edit `AGENTS.md` or the `.d.ts` files (the app
  rewrites them). Don't touch other mods unless the request
  needs it.

## Yuzora

<!-- yuzora: everything below is Yuzora's; the rest of this file is Herdr's. -->

This window is **Yuzora**, built on the Herdr app: everything above holds,
with these differences.

- This folder is Yuzora's home, `~/.config/yuzora` (`YUZORA_APP_HOME` picks
  another), never Herdr's `~/.config/herdr-app`. The command line is
  `yuzora` (see "The `yuzora` command and updates" below), or the app's own
  program (`Yuzora.app/Contents/MacOS/Yuzora status`, `... do <command>`).
  A `herdr-app` on PATH may be the official Herdr app, which answers for its
  own window, not this one.
- Yuzora keeps its spaces and tabs in herdr-core's `yuzora` layout document,
  so Herdr and Yuzora on one core don't overwrite each other's arrangement.
  Terminals are herdr-core's and both apps see them.
- The default layout is `layouts/yuzora.json`: Herdr's own left side (a 248px
  `sidebar` with the Spaces and agents lists), then the tab bar, the active tab,
  the `panel` column and `yuzora-statusbar`. It is shipped: clone it before
  changing its structure, as with Herdr's layouts.
- Yuzora's four modes (Files, Git, Database, SSH) live in the right dock, which
  the app adds to every layout at load and never writes into a layout file:
  the mode nodes `yuzora-dock-files`, `-git`, `-database`, `-ssh` join the
  `panel-body` stack, and a 40px `yuzora-dock-bar` (the `yuzora-modebar` mod)
  sits right of `panel`. A layout with no `panel` and `panel-body` stack gets a
  drawer at the right edge instead (it opens a mode in a window). The ids
  `yuzora-dock` and `yuzora-dock-*` are reserved (an id like `yuzora-docker` is
  not): don't write them into a layout file (they are ignored there), and select a mode with
  `layout.select {"stack": "panel-body", "child": "yuzora-dock-git"}` plus
  `layout.show {"id": "panel"}`, or with the commands
  `yuzora-modebar.files`, `.git`, `.database`, `.ssh` and `.toggle` (bind them
  in `keys.json`). A layout opts out with `"yuzora": {"dock": "off"}` at its
  root (`"drawer"` forces the drawer). A person's own choice per layout beats
  the layout file's: Settings > Mods & Templates > Layouts has Auto / Drawer / Off on every
  layout, saved in Yuzora's `settings.json` as
  `{"shell": {"dock": {"layouts": {"win98": "off"}}}}` (shipped layouts can't
  be edited, so this is how to turn the dock off for one). The default keys
  `cmd-alt-b` (macOS) and `ctrl-alt-b` bind `yuzora-modebar.toggle`; a
  `keys.json` that was edited keeps its own keys, so add the line by hand.
  Settings > General > When Yuzora opens > Right-hand dock
  (`general.startup.dock`: `last`, `none`, `files`, `git`, `database`, `ssh`)
  sets the mode the first dock of a run opens on.
- Themes `yuzora-dark` and `yuzora-light`: the layout shows the one for the
  system's appearance (or settings.json's `appearance`). Design values a theme
  has no name for (diff colors, agent brand colors, Space badge colors, the
  agent states' shapes, sizes) come from `tokens()`, which gives a light theme
  its own text, diff and status colors.
- `theme()` has one more color in Yuzora: `divider`, the 1px lines between
  parts of the window (`layouts/yuzora.json` draws its dividers in it, softer
  than `border`). Every theme has it: a theme that names no `divider` in its
  `colors` gets its `border`.
- Mods can import Yuzora's modules: `yuzora:core` (`t`, `tokens`,
  `panes`, `settingsPages`, `getSetting`, `setSetting`, `exec` with its own
  timeout and `on` machine) and `yuzora:shell`, `yuzora:git`, `yuzora:db`,
  `yuzora:ssh`, `yuzora:files`, `yuzora:settings`, `yuzora:perf`. Their
  types are in `yuzora.d.ts` beside `herdr.d.ts` (rewritten on every start).
- Text: a Yuzora mod keeps its strings in `mods/<mod>/i18n/en.json` and
  shows them with `t("key", {name: value})`. Yuzora's interface is English
  only: there is no language setting and no other language file. `locale()`
  always returns `"en"` and `setLocale()` does nothing (both stay so older
  mods keep working); an old `general.locale` in `yuzora/settings.json` is
  ignored.
- A mod offers itself as a tool pane (the new-pane menu) or a settings page
  in its own `mod.json`: `"yuzora": {"pane": {"title": "pane.title"}}`,
  `"yuzora": {"settings": {"title": "settings.title", "section": "git"}}`.
- Yuzora's own settings are `yuzora/settings.json`, one section per area;
  `settings.json` above stays the person's look, sounds and fonts. Passwords
  and keys live in the system's credential store, never in these files.
- Nothing goes to herdr.dev: telemetry is off, feedback opens a GitHub issue
  on NakiriYuuzu/Yuzora, and the app doesn't update itself from Herdr. Only
  herdr-core's own install and update still come from `releases.herdr.dev`.
  A herdr.dev gallery link given to Install from link is only read as text:
  the files are downloaded from GitHub (`codeload.github.com`).
- Yuzora has no Browser and no language server (LSP).

<!-- yuzora:lane:L1:start -->
### The workspace shell

- The tab bar is `yuzora-shell-tabs`: the current Space's tabs only (the sidebar tells Spaces apart), each with its Space's badge. It has no new-pane or
  split buttons: a pane splits from the buttons in its header or with `pane.split`. The new-pane menu opens with the
  command `yuzora-shell-tabs.new-pane` (a mod's command is written with a dot: `"global": { "alt-n": "yuzora-shell-tabs.new-pane" }`
  in `keys.json`; a colon makes the whole file fail to load; or `herdr-app do yuzora-shell-tabs.new-pane`) and puts
  a tool pane, a terminal or an agent right of or below the focused pane (`pane.split {direction, pane, mod, props}`).
  A mod is listed there when its `mod.json` has `"yuzora": {"pane": {"title": "pane.title"}}`.
  The left side (Herdr's `workspace-chrome`) has no "next layout" row: switch layouts in Settings > Mods & Templates > Layouts. Yuzora ignores the old
  default `cmd-shift-l`/`ctrl-shift-l` → `layout.switch` in `global` (also in a keys.json written before it was removed):
  bind another key, or a named `layout.switch:<name>`.
- A person's `space.new` with no arguments but `machine` (a key, a click, a menu, a mod's `run()`) opens the
  `yuzora-new-space` dialog to pick the folder and answers `{"asked": "folder"}`; no Space exists yet. A folder
  that is already a Space's root on that machine selects that Space. Scripts (`herdr-app do`) and calls with
  `name`, `folder`, `tab`, `argv` or `task` create the Space as above. A person's `tab.new` with no arguments
  while no Space is open would start one, so it opens the dialog too.
- Herdr's Files and Changes panels are off in Yuzora until turned on (the welcome's third page, or Settings >
  Yuzora > General > Panels): shared `"workspace.panels"` lists the ones on, and unset means none. The tab bar
  shows a button only for those; Yuzora's right dock has its own Files and Git modes.
- Pane headers are `yuzora-shell-pane`. The yuzora layout's pane frame has one field Herdr's doesn't:
  `"blocked": {"width": 1, "color": "#8a6420"}`, the border while that pane's agent needs a reply.
- `yuzora:shell`: `workspace({...})` (the legacy workspace sidebar's model), `spaceBadges(spaces, shared("yuzora.space.colors"))`
  (each Space's initial and color; when `changed`, write `kept` back to that shared key so the color stays),
  `agentBrand(app, key)`, `gitStatus(cwd, {on})`.
- A mod shows a number on its mode in the mode bar with `setShared("yuzora.badge.<workspace|files|git|database|ssh>", n)`
  (null hides it), and text in the status bar with `setShared("yuzora.status.<lane>", {text, tone})`
  (tone: muted, working, blocked, done or accent).
- The agent states' shapes are `mods/yuzora-sidebar-workspace/status/<working|blocked|done|idle|unknown>.svg`;
  tint them with `tokens().status.<state>.mark`.
- Yuzora's own animations are short (at most 180 ms) and name a speed instead of writing milliseconds:
  `el.transition("left", motion("fast"))` with `motion` from `yuzora:core` (`"fast"` 120 ms, `"base"` 160 ms, both
  ease-out; `tokens().motion` lists them). They go through `transition`, which follows the system's reduce-motion
  setting; `loop` does not, and a mod cannot read that setting, so a Yuzora mod does not use `loop`.
<!-- yuzora:lane:L1:end -->

<!-- yuzora:lane:L2:start -->
### Git (`yuzora:git`)

- The Git mode follows the shown space and the focused pane's folder in the
  frame they change. It keeps what it showed of each repository it has seen
  (up to 8), so a repository seen before is shown at once and read again
  behind it; until that reading is back, a click that would stage, discard,
  commit or push there does nothing. The commit message, author and Amend are kept per
  repository, and a repository with a message being written, an action going
  on or an action's error is not dropped from the 8.
- The right dock's Git mode is `yuzora-sidebar-git`. Tool panes: `yuzora-git-log`
  (props `{cwd, on, filter?, compare?}`; `filter: {paths: [p], follow: true}`
  is a file's history), `yuzora-git-diff` (`{cwd, on, path, mode: "unstaged" |
  "staged" | "commit" | "compare", rev?, to?}`), `yuzora-git-merge`,
  `yuzora-git-rebase` (`{cwd, on, base}`), `yuzora-git-blame` (`{cwd, on,
  path, rev?}`), `yuzora-git-repo` (`{cwd, on}`). Open one with
  `herdr-app do tab.new --name Log --mod yuzora-git-log --props '{"cwd": "/path/to/repo"}'`.
- In a mod, `open(cwd, on)` from `yuzora:git` gives the repository (`id`,
  `root`, `machine`); every other function takes that `id`. `changed(id, since)`
  resolves when the repository changed. Git runs in the app (never on the UI
  thread), with locks for writes and a timeout; don't run `git` with `exec`
  for things `yuzora:git` does.
- Git settings are the `git` section of `yuzora/settings.json` (`settings()` /
  `setSettings({...})` in `yuzora:git`): e.g. `logRecentCount`,
  `forceWithLease`, `protectedBranches` (a regex), `updateMethod`,
  `swapSidesInRebase`.
- A file clicked in the sidebar, a commit's files, Annotate or the repository
  pane shows its diff as the `git` settings say: `diffOpenIn` is `"modal"`
  (the default: a dialog over the window, whose Keep button moves the diff into
  a pane) or `"pane"`; `diffKeepIn` is where Keep and `"pane"` put it,
  `"split"` (the default: beside the focused pane) or `"tab"`; with
  `diffFollowPane` (default `true`) a diff pane already open shows the next
  file instead. A diff pane's props can also set its view: `layout: "side" |
  "unified"`, `whitespace: "none" | "trim" | "all"`, `context` (lines; `-1` is
  the whole file).
- Side by side, a diff's two sides share its width by one ratio, the left
  side's share, half and half by default. Drag the divider between them to
  change it (it stops at 15% and 85%); double-click the divider to put half
  back. The ratio is kept across restarts, for every diff, in shared state
  `yuzora.git.diff.split`: a number, held between `0.15` and `0.85`; no value,
  `null` or anything that is not a number is `0.5`.
  `setShared("yuzora.git.diff.split", 0.7)` sets it and
  `setShared("yuzora.git.diff.split", null)` resets it. A line wider than its
  side is cut there; a sideways swipe, or the bar under the lines when they
  need one, scrolls both sides together.
- In a diff, click a row's text to select the row and Shift-click another to
  extend the selection to it, or press in a row's text and drag: the selection
  runs from the row pressed to the row under the pointer, up or down, and is
  still there when the button is let go. A press is a click until the pointer
  has gone 4 px from where it landed or is over another row: a button held
  still, at the edge of the list too, scrolls nothing and selects nothing but
  the row clicked. From then on, with the pointer in the top or bottom 20 px
  of the list (or past it) the list scrolls and the selection goes on with it:
  a row every 50 ms (20 rows a second) at the bottom edge, and from the header
  above the list up to three rows a tick (60 rows a second), faster only under
  a taller strip (eight a tick at most). The list scrolls only on that 50 ms
  tick, the same on every platform: pointer moves, which macOS repeats every
  16 ms while the button is held, move the selection and never scroll. The drag ends, and keeps the
  selection, when the button is let go, when a pointer move says the button is
  up (an app-wide shortcut pressed during the drag keeps the release from
  reaching the pane), when the pointer leaves the pane, when the pane loses
  the keyboard it had when the drag began, or at a key that reaches the pane (Cmd+C copies what is
  selected so far). A pointer left still at the edge after a release the pane
  never saw goes on scrolling the list until it moves or the pane loses the
  keyboard. The press that begins a selection decides the side: side by side,
  only that side's lines are copied; unified copies the lines as shown (a
  deleted line from the left, an added one from the right). A line number
  picks the line for staging where the diff can stage (a drag from it picks
  and selects nothing), and selects the row where it cannot; a fold opens the
  whole file when clicked and starts no selection; the divider and the thumb
  of the bar under the lines drag themselves, and a press on that bar's track
  starts nothing (the bar under unified's lines is the window's own, and what a
  press on it does was not checked in the app). Cmd+C (Ctrl+C on Windows and Linux) copies
  the selected rows' lines as the file has them (tabs, trailing spaces and
  wide characters kept; no line numbers, no `+` or `-`) and says so in a
  toast; with nothing selected the key is left alone. Right-click a row (it
  joins the selection, or replaces it when it is not in it) for three items:
  Copy (the selected lines), Copy hunk (the hunk under the pointer as it is
  after the change; none for a hunk that only deletes) and Copy as patch (a
  unified patch `git apply` takes, of every hunk the selection touches). The
  selection is by row, not by character; it goes when the diff is read again
  (a drag in progress ends with it) or its layout, whitespace or context
  changes. Scrolling, dragging the divider and the bar under the lines leave
  it as it is.
- A diff, merge or rebase pane follows what its own space asks for, never another
  space's, and an opener (the sidebar, the log, Annotate, the repository pane) looks
  for the pane among the tabs of the space shown, so a space's pane is never
  focused or changed from another space. A request is the pane's props plus `at`
  (a time in ms), kept per space in shared `yuzora.git.diff.<space id>` (also
  `yuzora.git.merge.<space id>`, `yuzora.git.rebase.<space id>`). A request written
  to the plain key, `setShared("yuzora.git.diff", {cwd, path, mode, at})`, names no
  space: the pane of every space follows it, the newer of it and its space's own.
  A plain request is an order for this run, not state kept across runs: shared is
  kept in a file, and the first time a pane reads in a run (any of the three kinds)
  it drops the plain requests an earlier run left, so none is shown in a space that
  never asked. What you write after that is followed, with or without `at`; what you
  wrote before any of these panes drew in this run is dropped too. A request
  to keep across restarts goes in the `<space id>` key.
- A space can hold several repositories. The picker at the top of the Git
  sidebar follows the focused pane's repository (the default) or keeps one
  pinned for the space: `setShared("yuzora.git.repo.<space id>", {root, on})`
  pins it (kept across restarts), `null` follows the focus again; the command
  `yuzora-sidebar-git.pick-repo` opens the picker for the keyboard (↑↓, Enter,
  Esc). The badge, `yuzora.status.git`, and the Log, diff, branches and push
  opened from the sidebar follow the repository picked. A pinned repository
  that is gone (its folder, or the `.git` in it, as the file system tells) is
  unpinned with a note; one that can't be looked at now stays pinned, with the
  error. `repos(folder, on, cwds)` lists a space's repositories without
  running git (the file system only; on a machine, one call): the ones
  `folder` and each of `cwds` are in, then folders one and two below `folder`
  with a `.git`, at most 50 (names with a line feed in them are passed over).
  A `folder` gone for sure has none; one that can't be looked into now (no
  permission, say) rejects.
<!-- yuzora:lane:L2:end -->

<!-- yuzora:lane:L3:start -->
### Databases (`yuzora:db`)

- Databases (PostgreSQL, SQL Server, SQLite) live in the right
  dock's `yuzora-sidebar-database` mode. Saved connections are the `db` section of
  `yuzora/settings.json` (`connections`, and `maxRows`, the most rows a result
  keeps: 100000 by default). The person changes `maxRows` under Settings ›
  Database; a mod changes it with `setRowLimit(rows)` from `yuzora:db`, which
  rewrites only that key. Passwords are in the system's credential store,
  never in that file; don't write one there. Query history is
  `yuzora/db-history.json` (statements only).
- Open a table or a query for the person with `pane.split` or `tab.new`:
  `{"mod": "yuzora-db-table", "props": {"connection": "<id>", "database": null,
  "schema": "public", "name": "orders", "tab": "data"}}` (`tab`: `data`,
  `structure` or `sql`), or `{"mod": "yuzora-db-query", "props":
  {"connection": "<id>", "database": null, "sql": "select …"}}`. Connection
  ids are in the settings file.
- Commands go to the shown pane: `yuzora-db-query.run` (the statement under
  the cursor), `.run_all`, `.stop`; `yuzora-db-table.data`, `.structure`,
  `.sql`, `.run`, `.stop`; `yuzora-sidebar-database.next`, `.prev`,
  `.refresh`, `.add`, `.query`. Edited cells are written back only when the
  person presses Write back or Cmd+S (Ctrl+S) in the table; nothing is saved
  by itself. A write-back that waits (on a lock, on the connection) shows
  Stop: stopping it writes nothing, unless the message says the server had
  already been asked to commit, and the edits stay in the cells. Running the
  table again with edits not yet written asks first.
- A table is read and written back on a connection of its own, apart from the
  one its SQL tab runs on. What a SQL tab did (`SET`, `USE`, a temporary
  table) stays on the SQL tab's connection and does not change what the table
  reads or saves. A transaction the SQL tab left open is not seen by the
  table, and it can hold the table up (next bullet). The table's Stop and the
  SQL tab's Stop each end only their own statement, and a write-back that
  waits on another connection's lock does not hold the SQL tab up. A pane
  still has one job at a time, so running a statement in the SQL tab replaces
  what the pane showed of the table, as it always did. A pane that uses both
  holds one connection more than a pane that only opens a table (closing the
  pane closes all of them).
- A table's rows show as soon as they are read. Whether they can be edited
  is settled when the table's key has been read, which starts with the rows
  (on the sidebar's connection) and takes as long as it takes, so a table is
  editable at the later of the two; until then, trying to edit a cell on screen
  says "The rows are still loading" while rows come in and "Reading the
  table's key…" once they are all in. A table that another connection changed
  while it was being opened, so that the rows' columns are no longer the
  described ones in their order (a column renamed, or one the rows have and
  the description does not), is read-only, with the reason "the table changed
  while it was being opened": refresh the table to edit it. A column only the
  description has leaves the table editable. Stop pressed before the key is back ends
  the load at once and leaves the rows on screen read-only, with the reason
  "could not read the table's key (stopped before it was read)": run the table
  again to edit it. Nothing about a table is kept from one run to the next, so
  running it again reads the key it has now.
- A transaction left open in the SQL tab (`BEGIN` without `COMMIT` or
  `ROLLBACK`) is the one thing that reaches across the two connections, and
  only as a lock: while it holds locks the table needs, the table's read or
  write-back in the same pane waits for it. SQL Server waits without end
  (the table stays on Loading or Writing until it is stopped); the locks of an
  `UPDATE` block the table's read of those rows. SQLite fails the table's
  write-back with `database is locked` after about 5 seconds, and a read-only
  `BEGIN; SELECT …` left open is enough to cause it. PostgreSQL does not
  block a read except behind a strong lock (an uncommitted `ALTER TABLE`), but
  a write-back to a row the transaction changed waits. To recover from a read
  that waits, go to the SQL tab, type `COMMIT` or `ROLLBACK`, and press Run:
  while the table is still being read, Run stops that read first and then runs
  the statement (it asks first when the table has unsaved edits). A write-back
  that waits is not stopped by Run (it raises a bar with Keep waiting and
  Stop saving): press Stop saving. A statement of
  the person's own that is still running has to be stopped with Stop; picking
  another table in the sidebar meanwhile raises a bar (Keep it running, or
  Stop it and open) instead of stopping it unasked. Then run
  the table again. What the SQL tab has not committed is not in the table either. Tell
  the person this when a table will not load or save after they used the SQL
  tab.
- Connections count against a login's limit (`too many connections …`; the
  server's message is shown). With a very small limit either side can fail,
  not only the SQL tab: the SQL tab fails when a table is open, and the
  table fails to open when the SQL tab holds the room, for example after the
  table's connection was lost (a Stop of a write-back, an idle timeout, the
  network) and the SQL tab connected in the meantime. Running the table again
  in that pane keeps failing; close the pane (that releases all of its
  connections) and open the table in a new one. In the other direction (the
  SQL tab fails because a table is open) the table's connection is still
  there: run the table again and it opens and saves.
- Clearing a cell (Backspace, then Enter) makes it NULL where the column's
  type has no empty value (numbers, dates, times, `uuid`, `bool`, `json`),
  and the cell shows NULL before anything is written; a text column keeps the
  empty string, and a NOT NULL column is refused by the server. SQLite keeps
  the empty string in every column.
- A date typed into a SQL Server `datetime` or `smalldatetime` cell is saved
  as the date it says or refused before anything is sent. A year-first date
  (`2024-01-06`, `2024/1/6`, `2024.01.06`, `20240106`, with a time before or
  after it, `T` or `Z` included) is read the same under every language and
  `DATEFORMAT`; a year-first date with anything else the app cannot read for
  sure (`20240106 9:5`) is refused. A zone offset such as `+08:00` goes to the
  server, which refuses it for these two types. Any other style (`1/6/2024`)
  is read by the login's own language, as the server does.
<!-- yuzora:lane:L3:end -->

<!-- yuzora:lane:L4:start -->
### SSH / SFTP (`yuzora:ssh`)

- Hosts come from `~/.ssh/config` (read only), Yuzora's own hosts (`yuzora/settings.json` → `ssh.profiles`; passwords in the system keychain) and herdr machines. `hosts(machines)` lists them with `state`, `latencyMs` and the verified host key; pass `hc machine ls --json`'s `machines`.
- `connect(host)` may need the person: a new or changed host key, a password, a passphrase, keyboard-interactive answers. Those wait in `prompts()`; a mod that shows them calls `claimPrompt(id)` and opens `yuzora-ssh-prompt` with `props: { id }` (the SSH sidebar and the SFTP pane already do).
- Yuzora writes host keys only to `yuzora/known_hosts` here; `~/.ssh/known_hosts` is read, never written.
- `list(side, path)` (`side` null: this computer), `transfer({host, direction, from, toDir, preserve})` and `transfers()`, `openRemote(host, path)` (a local copy whose saves upload), `openTunnel(host, remoteHost, remotePort)`.
- Open SFTP for a host beside the focused pane: `run("pane.split", { direction: "right", mod: "yuzora-sftp", props: { host: "ssh:lab-01" } })`.
- The status bar line is `shared("yuzora.status.ssh")`; the mode badge `shared("yuzora.badge.ssh")` counts transfers in progress.
<!-- yuzora:lane:L4:end -->

<!-- yuzora:lane:L5:start -->
### Files and the editor

- The right dock's Files mode shows the focused pane's repo. A file opens in a tab
  of its own, after the selected tab of the shown Space, and "Open to the Side" in
  its right-click menu always opens it beside the focused pane instead, though it
  is open elsewhere. A file already open in a pane of the shown Space is shown where
  it is, also after a restart (`panes()` lists a mod pane's `props` and whether it
  has `started`, so a pane in a tab not shown yet is found by its `path`); a file
  open only in another Space opens again in the shown one. The panes are
  `yuzora-editor` (code), `yuzora-markdown` (`.md`: preview or source),
  `yuzora-files-image` (images and SVG). Open one yourself with
  `tab.new {name: "file.rs", mod: "yuzora-editor", props: {path: "/abs/file.rs", line: 12}}`
  or beside a pane with `pane.split {direction: "right", mod: "yuzora-editor", props: {path: "/abs/file.rs", line: 12}}`
  (`on`: a machine for a remote space's file).
- A pane's props cannot change, so Files replaces a pane in three cases: a pane
  that has not started (`started` false: restored in a tab not shown yet) when a
  search hit asks it for a line or its file is renamed; an image pane when its file
  is renamed; and, on a rename, a second started pane on a file whose document
  another pane already holds. The new pane is split off to the right of the old
  one and the old one is closed, so the pane id is new (read `panes()` again; don't
  keep an id across a rename) and the tab keeps the name it had. In the tab shown
  the new pane also takes the old one's place, share of the row and the tab's zoom.
  In a tab not shown it does not: the pane before the old one takes half of its
  share of the row (unless it was the first), the tab's zoom is cleared, and the
  tab remembers the new pane as its focus.
- The editor follows the disk: a file with no unsaved changes reloads when it
  changes; with unsaved changes the person is asked. While you (an agent) are
  working in a folder that holds an open file you just changed, its pane shows
  "<agent> is editing too".
- A person's close that would lose unsaved changes asks first: one dialog
  (`yuzora-unsaved`, "Save changes to a.txt?") lists the files, with Save,
  Don't Save and Cancel. Save writes each file, then the close goes ahead; a
  file that can't be written, or that changed on disk, keeps the dialog open
  with the reason under its name. Don't Save drops the changes (each file
  stays as it is on disk), then the close goes ahead. Cancel or Escape closes
  nothing; Enter is Save. `herdr-app status` lists `yuzora-unsaved` in
  `overlays` while it is open. With nothing unsaved, nothing is asked.
- What asks: a person's `pane.close`, `tab.close`, `space.close` (after its
  "Close space?" confirm), `window.close` (and the window's close button on
  Linux and Windows; the macOS red button only hides), `app.quit` (and Quit
  Yuzora, cmd-q on macOS) and `app.update` once an update is downloaded.
  Closing a pane, tab or Space asks only about files no remaining pane shows,
  so closing one of two panes on a file asks nothing; quitting, closing the
  window and updating ask about every unsaved file. A person's command is a
  key, a click, a menu or any mod's `run()`, also one the mod makes on its
  own: `run("pane.close", {pane: id})` on such a pane opens the dialog, and
  the pane stays until the person answers. `run()` returns null either way:
  read `panes()` again rather than assume it closed.
- What doesn't ask: your `herdr-app do pane.close …` (and `tab.close`,
  `space.close`) closes at once. The changes stay in memory (a toast says
  so), come back when the file is opened again, and the person is asked
  about them when they quit. A layout change herdr-core sends is the same.
  `herdr-app do app.quit`, `app.update` and `window.close` don't ask either:
  if Yuzora ends that way, every unsaved change is lost. On macOS your
  `window.close` leaves Yuzora running with no window, and the person's Quit
  Yuzora then quits without asking. So leave quitting and closing the window
  to the person. A quit macOS sends itself (the Dock's Quit, Quit in the app
  switcher, an AppleScript quit, logging out or shutting down), `SIGTERM` and
  a crash end Yuzora at once and lose unsaved changes too.
- `yuzora:files` (types in `yuzora.d.ts`): `listDir`, `gitStatus`, `findFiles`,
  `grep`, `openDocument` / `documentState` / `saveDocument`, the native
  components `Editor`, `Markdown`, `ImageView`, and more.
- Files on another machine can be browsed, opened and saved (the file is replaced
  whole, a change made there since it was read is a conflict, and a save never
  gives the file wider access than it had). A file that a save could not give
  the same owner, group and ACL opens read-only. Files and folders can be
  created and renamed there too (a name that is taken is refused, and what is
  made gets what the machine's own `touch` and `mkdir` give). They can be copied
  there (Paste stays on one machine) and moved to that machine's trash; with no
  usable trash there, the move is refused and nothing is deleted.
<!-- yuzora:lane:L5:end -->

<!-- yuzora:lane:L6:start -->
### Settings, mods and templates (`yuzora:settings`)

- Settings (`app.settings`, ⌘,) open on Yuzora's General page;
  `{"section": "mods"}` opens another (a Yuzora page's section or mod
  name, or one of Herdr's sections). A mod becomes a page with
  `"yuzora": {"settings": {"title": "settings.title", "icon": "icon.svg", "order": 500, "section": "git"}}`
  and is shown beside the settings nav with `props.section`. General is order
  0, Mods & Templates 900.
- Mods & Templates (`yuzora-settings-mods`) is one page with three tabs:
  Mods, Layouts and Templates. `herdr-app do app.settings '{"section":"mods"}'`
  opens it on Mods; `'{"section":"templates"}'` (or the old page's name,
  `yuzora-settings-templates`) opens its Templates tab;
  `herdr-app do tab.new --mod yuzora-settings-mods --props '{"tab":"templates","edit":"<name>"}'`
  opens that template's form in a tab (`"edit": ""` a new one, `"machine"`
  another machine's templates; `"tab": "layouts"` the Layouts tab).
- The old Templates page's mod is gone: `tab.new --mod yuzora-settings-templates`
  answers `no mod "yuzora-settings-templates" in mods/`; use the command
  above. A tab left open on the old page shows "did not load" after the
  update until it is closed.
- Agent templates are herdr-core's (`~/.config/herdr-core/templates/<name>.md`,
  `hc templates`). The Templates tab edits them on any machine.
  `yuzora-settings-launch` starts one:
  `openOverlay({mod: "yuzora-settings-launch", kind: "dialog", width: 560, props: {template, machine, space, tab, task}})`,
  every prop optional. Without the dialog, `yuzora:settings`
  `runTemplate({template, task, machine, space, tab, cwd, name})` runs
  `hc run` with `herdr.space`/`herdr.tab` labels, so the terminal lands in
  that space and tab (a tab id the app doesn't know opens a new tab).
- `yuzora:settings` also lists mods and layouts with where they came from
  (`listMods()`), checks one (`checkMod(name)`) and installs a folder
  (`planInstall(path)` reads it and shows what it would install;
  `installFolder(plan.token)` installs exactly what that plan read). Mods
  are trusted code: show the person the plan and ask before installing.
- Install from link (the Mods and Layouts tabs, or `planFetch(link)`) takes `owner/repo`,
  `https://github.com/<owner>/<repo>`, `…/tree/<branch, tag or commit>/<folder>`,
  or a `https://herdr.dev/mods/…` or `https://herdr.dev/layouts/…` page. It
  asks GitHub only (`codeload.github.com`, never herdr.dev), unpacks the
  archive into a temporary folder that is gone again before the plan
  returns, and plans it as a folder install, with the GitHub address and the
  commit in the plan, and `github` (`{repo, ref, folder}`: what it asked
  GitHub for) beside it, on every error but `bad_source` too. Nothing
  reaches the home before the person picks "I trust it: install"
  (`installFolder(plan.token)`).
- In a `tree/<ref>/<folder>` address the ref is one name: a branch whose
  name has `/` (`feature/x`) is read as the branch `feature` and the folder
  `x/…`. Give a form without the branch's name instead: its commit,
  `https://github.com/<owner>/<repo>/tree/<40-hex commit>/<folder>`, or,
  when it is the default branch, `…/tree/HEAD/<folder>` or `owner/repo`.
<!-- yuzora:lane:L6:end -->

<!-- yuzora:lane:L7:start -->
### The `yuzora` command and updates

- In Yuzora the command line program is `yuzora`: the same program as
  `herdr-app` in this guide, so run `yuzora status`, `yuzora ls`,
  `yuzora do …`, `yuzora shot …` and `yuzora check …`. A `herdr-app` on
  PATH, if there is one, is the official Herdr app: it drives another window
  with another home, never this one.
- Yuzora updates itself from the GitHub releases of NakiriYuuzu/Yuzora, and
  only from a manifest signed with the release key. A beta build only
  updates to a stable release, never to another beta. A stable build
  follows stable; `"update": {"channel": "beta"}` in
  `yuzora/settings.json` makes it take pre-releases too. An update waiting
  shows in Settings and goes in when Yuzora restarts.
- What's new is English, from the bundled `CHANGELOG.md`. A newer release's
  notes are kept in `update-notes-cache.md`. (`CHANGELOG.zh-TW.md` ships in
  the repo and the release for people who read Chinese; the app does not
  show it.)
<!-- yuzora:lane:L7:end -->

<!-- yuzora:lane:L8:start -->
### Resource usage

- The chip in the bottom-right corner is `yuzora-perf`: what this computer's Yuzora uses (the app, its herdr-core
  with the terminals and agents in it, and the tools the app starts). `yuzora-perf.toggle` (a key in keys.json, or
  `herdr-app do`) opens or closes the details. Remote (SSH) Spaces are not measured.
- The bottom of the right dock shows CPU and memory readings and short histories even when the drawer is closed.
  Click to open the last 30 polls. Hover to compare readings and click a time to pin it. Without a visible dock bar, the window
  uses the last 150px of the status bar if present. That bar must be the last child of a column containing
  the tab, with a mod block at most 56px tall in the layout file. The automatic monitor stays out of
  `layout()` and the layout file. A personal `yuzora-perf` block or float overrides automatic placement,
  including when hidden. With neither bar nor an explicit monitor, `yuzora-perf.toggle` has no target.
- `yuzora:perf`: `tick(focused)` samples on a worker thread (at most once every 1.5 s, whatever the number of
  callers) and `state()` reads the last sample without sampling: `{snapshot: {total, app, core, tools, core_pid,
  core_error}, health: {attempts, failures, empty, skipped, last_error}, cost, history}`. Each history point
  contains a millisecond timestamp `at`, an `outcome`, a `partial` flag and total `usage` (null for gaps). Each category is
  `{cpu, memory, count}`: cpu is one core = 100, summed; memory is RSS in bytes. The categories add up to total.
<!-- yuzora:lane:L8:end -->

<!-- yuzora:lane:L9:start -->
### Beside the Herdr app

The person may run the official Herdr app on the same herdr-core. Its spaces and tabs are its own (layout document
`herdr-app`). When both apps use the same core session (the default one, unless `HC_SESSION` picks another), terminals
and machines are shared; templates are shared whatever the session.

- Terminals Herdr opened show up here in spaces of their own, and Yuzora's show up in Herdr. `space.close`,
  `tab.close`, `pane.close` and `terminal.kill` end the terminal in herdr-core, so it is gone from both apps. Ask the
  person before closing a space, tab or pane, or running `terminal.kill`, on what may be Herdr's terminals.
- Don't use `hc server stop` to stop the core: while either app is open it starts again within a second, and every
  program in its terminals ends. To stop it for good, the person quits both apps first.
- Herdr's mods and settings aren't imported. A Herdr mod works here once its folder is copied from `mods/<name>` in
  Herdr's home to `mods/<name>` in this folder (never `installed.json`). If `mods/<name>` is already here, don't copy
  over it: ask the person, or point them to Settings › Mods & Templates › Install from folder…, which picks a free name. Herdr's
  home is `$XDG_CONFIG_HOME/herdr-app` when that is set, else `~/.config/herdr-app`, unless the person moved it with
  `HERDR_APP_HOME` (ask if it isn't there). A copied mod's `fs` writes under Herdr's home are refused here, but the commands it runs aren't limited.
  `yuzora-*` mods don't load in Herdr.
- `hc machine add`, `rm` and `rename`, and edits in herdr-core's templates folder, change them for Herdr too. The
  folder is `$XDG_CONFIG_HOME/herdr-core/templates/` when that is set, else `%APPDATA%\herdr-core\templates` on
  Windows and `~/.config/herdr-core/templates/` elsewhere (`hc templates` lists what's there).
<!-- yuzora:lane:L9:end -->
