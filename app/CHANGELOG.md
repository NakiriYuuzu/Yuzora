# Herdr changelog

<!-- yuzora: Yuzora's entries sit above Herdr's, newest first; the app shows Yuzora's only. Herdr numbers its own releases. -->
<!-- yuzora(L7): each Yuzora entry here has its Traditional Chinese twin in CHANGELOG.zh-TW.md: add a line to both. -->
## [0.1.12] - 2026-12-24

### New
- **Answer every agent's questions in the chat.** Questions from pi's extensions now get a card too. Each card keeps the full question apart from its options, and several choices, several pages and your own words work with Claude Code, Codex, Antigravity and pi.
- **One panel for model and effort.** Click the model name to choose both in the same place. The button shows what the agent confirmed, also when you choose in the agent's own list.
- **The agents' other screens.** Screens such as Codex's `/config` show in the chat with their keys and a field for text. One the chat doesn't know shows as it is, with **Open the terminal**.
- **Requests in full.** An approval shows the whole request and every option the agent offers. When part of it can't be shown, the options that allow it are off. Enter in an empty message box approves only an answer you moved to with the arrow keys, and a new card takes no answer for half a second.

### Fixed
- **Nothing you wrote is lost or sent twice.** Messages the agent hadn't read and answers it didn't take come back to the message box. When the agent is slow, the chat checks before it gives the text back.
- **Each Codex pane shows its own conversation,** also with two in one folder. The pane stays empty until its conversation is known.
- **Long questions and lists.** Paragraphs and numbered lists in a question no longer turn into options, and lists taller than their space scroll.
- **The chat says when the agent has ended.** The conversation stays, with a way back to the terminal.

## [0.1.11] - 2026-12-21

### New
- **Chat and Terminal side by side.** Choose a view for each pane in the Chat layout. Attach files, scroll through models, adjust reasoning effort or click an image to zoom. In Codex, type `$` to pick a skill.
- **Follow the active tool.** While tools run, their details open. The last result stays open until the reply starts. Click the group to inspect calls again.
- **CPU and memory at a glance.** The right dock keeps both readings and their history visible when the sidebar is closed. Click to compare samples and see which processes use the most.

### Fixed
- **The context meter follows Claude Code and Antigravity.** It reads the session’s usage when available. Click it for a manual check. Account quotas stay separate.
- **Each pane keeps its own session.** Switching panes, answering a question and reopening a chat keep drafts, approvals and replies with the right terminal.

## [0.1.10] - 2026-12-11

### New
- **The chat draws only what changes.** With an agent working it uses about a third of the CPU it did, the thread no longer flickers, and a reply types out word by word from its top. A reply taller than the thread stays at its top, and the pill takes you to what came after.
- **Drafts and images in the chat.** With Claude Code and pi, what you typed moves between the chat and the agent's input when you switch, and an image pasted in the chat goes to the agent.

### Fixed
- **An idle chat keeps its place.** It no longer reconnects every 30 seconds, blanking the thread and jumping to its end, and a chat put away no longer takes the keyboard from the terminal.
- **`/config` on Windows** shows as a panel in the chat, and a new pi shows its own conversation instead of another pi's in the same folder.

## [0.1.9] - 2026-12-09

### New
- **Writing in the chat.** While the box is empty, Up and Down bring back what you sent. Esc stops the agent, and you can send while it works. While nothing is typed, 1 to 9 answer the agent's question. ⌘⇧J (Ctrl+Shift+J) switches to the terminal.
- **Reading the chat.** A pill takes you back to the end and says when something new came. Right-click copies a row, and an open tool call shows its whole command and output. When there is nothing to show, the view says why: the service isn't running, the agent hasn't written its session yet, or the agent exited.

### Fixed
- **The chat on Windows.** It connects instead of staying on "Starting the chat service…", and finds Claude Code, Codex and Antigravity started from a terminal's shell. Antigravity's chat is no longer empty there.
- **Mods on Windows read bytes again.** `Buffer.from` on a `Uint8Array`, `toString` and `Buffer.concat` saw no bytes.

## [0.1.8] - 2026-12-09

### Fixed
- **The chat on Windows.** The chat layout works on Windows, with herdr-core on Windows itself or in WSL, and no console window opens. With herdr-core on Windows itself, Antigravity's chat stays empty.
- **The chat for agents on another machine.** An agent's pane in a Space on another machine gets the Chat | Terminal switch, and the chat reads the agent's session there, with that machine's `/` commands and `@` files. That machine needs `sh`, as every Linux and macOS machine has.

## [0.1.7] - 2026-12-09

### New
- **A chat layout.** Pick `yuzora-chat` in Settings › Mods & Templates › Layouts. An Antigravity, Claude Code, Codex or pi pane gets a Chat | Terminal switch in its header: the chat shows the agent's own session as a conversation, with Markdown, code and Mermaid diagrams, its tool calls, and a box to write in. Only for agents on this computer, and not on Windows yet.
- **The chat shows the agent at work.** After you send a message, a line under it says Thinking, or Working while a tool runs, until the reply comes. The thread keeps its place while a long reply comes in, when you switch tabs and while the message box grows.
- **Up to date with Herdr 0.1.21.** Choose how Yuzora updates in Settings › Updates: Automatic, Notify only or Off. In Herdr's layouts and the chat layout, a tab bar with more tabs than fit shows how many are hidden instead of a scrollbar. On macOS, scrolling and typing no longer freeze when terminals or mods draw rapidly. Mouse wheel and trackpad scrolling stay smooth in busy full-screen programs.

## [0.1.6] - 2026-12-09

### Removed
- **The ACP view is gone.** Agent panes have no ACP button in their header any more. The view started a second session of the agent next to its TUI, so it never showed the conversation you were having in the TUI. The header is back to what it was in 0.1.4. If you edited the shipped `yuzora-acp` mod, your copy stays in your app home and fails to load: delete the `yuzora-acp` folder from the `mods` folder of your app home.

## [0.1.5] - 2026-12-08

### New
- **An ACP view for agent panes.** A pane running Claude Code, Codex, Gemini or OpenCode in a Space on this computer has an ACP button in its header, next to split, zoom and close. It switches the pane to the agent's ACP (Agent Client Protocol) session, drawn by Yuzora: replies and thoughts as they stream in, each tool call with its diff, the plan, and permission requests with their options. Write in the box below and press Enter to send. The button in the header switches back to the TUI, which kept running, and the ACP session stays for the next switch. Closing the ACP pane ends its session. The view starts the agent's ACP adapter in the pane's folder through your login shell: `npx -y @agentclientprotocol/claude-agent-acp` for Claude Code, `npx -y @zed-industries/codex-acp` for Codex, `gemini --acp` and `opencode acp`.
- **Files: quick open and search are faster.** Quick open matches, lists the folder and searches file contents on several threads. In a folder of 60,000 files on an M-series Mac, matching a typed name took 1.6 to 2.6 ms instead of 17 to 36 ms, listing took 180 ms instead of 640 ms, and a content search without ripgrep took 2.3 s instead of 8.7 s. The results and their order are the same as before.
- **Up to date with Herdr 0.1.20.** Herdr's own layout (`main`, under Settings › Mods & Templates › Layouts) has Herdr's new look: tab, header and program are one surface whose color follows the program. It has no status bar, so it shows no performance chip. Pane gaps, Sidebar button, Space marks and Helpers in Settings › Look apply to that layout only. Yuzora's layout is unchanged. Kitty images honor their placement offsets and stacking. Hebrew and Arabic read in the right order when you set `terminal_rtl` to `true` in `settings.json`. On Windows, terminals can run in WSL: pick a distro under Settings › Machines and restart Yuzora. The new `app.restart` command restarts Yuzora and asks about unsaved files first, as quitting does. If your settings file can't be saved, Setup still uses the herdr-core you picked. What's new titles say Yuzora. For layout and mod authors: layouts can declare their own options in Settings › Look, round corners and pane frames, and embed a bare Files or Changes. Mods can read terminal rows, select exact ranges, send keys and see when an agent's state changed. Herdr 0.1.19 and 0.1.20 add no default keys, so an edited `keys.json` needs nothing new.

### Fixed
- Settings › Mods & Templates offers Reset for a shipped mod you edited. Before, the row only said that the next start would put it back.
- Settings › Mods & Templates on Windows: installing a bundle with a layout named like `nul.old` (a device name, a dot, anything) no longer hangs. The layout's first dot becomes a dash.
- A new Space on another machine in a folder named `-` opens that folder. Before, it opened the folder you were in before.
- Git: in a folder you haven't trusted, a `protocol.allow` line without a value in the repository's config allows no transport, as git reads it. Before, Yuzora skipped the line and allowed file, git, http, https and ssh.
- Database: a saved password for a PostgreSQL connection through a socket folder (a host starting with `/`) goes only to that exact folder. Before, `/s` and `/S` counted as the same host.
- SSH: Yuzora won't trust a host key for a name that `known_hosts` reads as a pattern (with `*`, `?` or `,`, or starting with `!` or `|`). Before, trusting a host named `*` trusted that key for every host.
- A name that looks like a placeholder shows as itself in messages. Before, rebasing onto a branch named `{name}` said "Rebase 'main' onto 'main'".
- Settings › Mods & Templates lists every template on another machine, whatever its text holds. Before, a template holding the byte 0x1e cut the list there, and on Debian or Ubuntu a template that couldn't be read made the whole list show as cut short. A hidden template (`.name.md`) is listed there as it is here, as one hc doesn't run.
- The workspace sidebar: folding one worktree row no longer folds another.
- Git: a changed file whose name starts with a line break keeps that name in a commit's file list.

## [0.1.4] - 2026-11-26

### New
- **Name a pane.** Right-click a terminal and choose Rename, or run Rename pane in the command palette to name the focused pane. Yuzora's pane header shows the name in place of the program or the tool.
- **Syntax colors for 29 more languages.** The editor, Markdown code blocks and Git's diff now color C#, XML, C, C++, Java, Kotlin, Swift, Ruby, PHP, Lua, Zig, Scala, Dart, Elixir, PowerShell, Dockerfile, Makefile, INI, Properties, Diff, Svelte, Nix, Protobuf, CMake, R, Erlang, Clojure, Perl and Batch, 43 languages in all. Files such as `Default.aspx.cs` and `Site.Master.cs` are C#, and `.config`, `.csproj`, `.resx` and `.xaml` are XML. `.aspx`, `.ascx`, `.master`, `.cshtml` and `.razor` are colored as HTML: tags, attributes and strings get colors, the server code inside `<% %>` and `@{ }` doesn't.
- **Up to date with Herdr 0.1.18.** Shift+click extends a terminal selection. `pane.resize` resizes a pane from the keyboard, and `agent.select` jumps to an agent by its place in the agents list. Neither has a default key, so add them to `keys.json` yourself. `font_weight_bold` in `settings.json` sets the weight of bold terminal text. Cmd-click (Ctrl-click on Windows and Linux) opens a file link with a line range or a `#L` anchor, and opens Cursor and VS Code remote links. Toasts show the whole message. Remove worktree says when a worktree is locked, and stops the Space's programs before it deletes the folder. A Space whose name starts with an emoji shows the whole emoji in the Spaces list and in Go to space or tab. The badges in the tab bar, pane headers and status bar still show the name's first letter. A mod or layout with a dot, a colon or an emoji in its name no longer crashes Yuzora. On WSL, middle-click pastes the clipboard again. Agents read your own notes in `~/.config/yuzora/AGENTS.local.md`, and Yuzora never writes that file. If you turned on Herdr's Files and Changes panels in Settings › General, they use far less CPU in large repositories, keep up when you switch Spaces, and show code at your terminal font size. For layout and mod authors: `link_handlers` in a layout lets a mod take over Cmd-clicks in terminals, `veil` on a pane frame fades the panes you're not in, and a mod can add command palette entries and open the system file picker with `pickFiles`. Herdr 0.1.17 and 0.1.18 add no default keys, so an edited `keys.json` needs nothing new.

### Fixed
- Files: in a remote Space on a Windows machine without `sh`, the sidebar lists folders, finds files by name, and opens files and images, read-only. It reads that machine through Windows PowerShell. Before, it couldn't list any folder there.

## [0.1.3] - 2026-11-18

### New
- **Yuzora asks before it loses unsaved changes.** When a file has unsaved changes, Yuzora opens one dialog with Save, Don't Save and Cancel before it closes the file's pane, tab or Space, closes the window, quits, or restarts into a downloaded update. Enter is Save and Esc is Cancel. If a file can't be saved, the dialog stays open and shows why under the file's name. Closing one of two panes on the same file doesn't ask. Remove worktree removes nothing while its Space asks. Answer the dialog, then press Enter in Remove worktree again.
- **Copy, paste and duplicate in the Files sidebar.** Right-click a file or a folder for Copy, Paste and Duplicate. Paste puts the copy in the folder you right-clicked, or beside the file you right-clicked. Duplicate puts it beside the original. If the name is taken, a copy of `notes.txt` becomes `notes copy.txt`, then `notes copy 2.txt`. Nothing is replaced. A copy appears only once it is whole, and a failed copy leaves nothing behind. Links stay links. On macOS, a copy keeps Finder tags, other extended attributes and the quarantine flag. What you copy stays inside Yuzora, not on the system clipboard, and Paste works only on the machine the copy came from.
- **Move to Trash works on remote Spaces.** On another machine, Yuzora uses that machine's `gio trash` or `trash` command. Without either, it moves the file into the trash folder of your home there (`~/.local/share/Trash`), with the information a file manager needs to restore it. It never deletes a file.
- **Install mods and layouts from a link.** In Settings › Mods & Templates, Install from link… takes `owner/repo`, a GitHub address, or a herdr.dev/mods or herdr.dev/layouts page. A GitHub address can name a branch, tag or commit and a folder (`…/tree/<ref>/<folder>`). Yuzora downloads the files from GitHub, never from herdr.dev, and shows the repository, branch, folder and commit. Nothing is installed until you click "I trust it: install".
- Mods and Templates are one Settings page, Mods & Templates, with Mods, Layouts and Templates tabs. Commands that opened the Templates page, such as `app.settings {"section": "templates"}`, open the Templates tab. A script that runs `tab.new --mod yuzora-settings-templates` now needs `--mod yuzora-settings-mods --props '{"tab":"templates"}'`. If you edited the old Templates page, your copy stays as a page of your own, and those commands open it.
- **The CPU and memory chip in every layout with a status bar.** It sits at the right end of the status bar in `main`, of the taskbar in `win98`, and of your own layouts' status bar. A layout without one, such as `terminals`, shows no chip. Nothing is written into your layout files.
- **Up to date with Herdr 0.1.16.** On macOS, the menu bar has File, Edit, View, Window and Help menus, Cmd+M minimizes the window, and Cmd+A selects all text in a terminal. Settings has the terminal's font weight, line height, cell width and scroll speed. `"copy_on_select": false` in `settings.json` turns copy on select off. Zooming a pane gives it the keyboard. Editing a mod many times no longer breaks every mod. Pane navigation keys work while a pane is zoomed, and the zoom follows you. Middle-click no longer pastes on macOS; on Linux it pastes your last selection. A herdr-core installed by a package manager is no longer updated by the app; Settings says when a newer version is available. If you edited `keys.json` on macOS, add `"cmd-m": "window.minimize"` and `"cmd-a": "terminal.select_all"` yourself.

### Fixed
- Files: Save it again, offered in a file's pane when the file was deleted on disk, no longer writes over a file that came back after Yuzora saw it deleted. Yuzora treats that file as changed on disk, as it does any other changed file.

## [0.1.2] - 2026-11-13

### New
- **Git diff colors code as the editor does.** Side by side and unified, in light and dark themes. An open diff follows a theme switch.
- **Git diff selects text by the character.** Drag from any character to any other, across lines, and Copy takes exactly that text, with its tabs kept. It used to select whole lines only. A drag that begins on the line numbers still selects whole lines. Picking lines by their numbers, the right-click menu and copying whole lines work as before.
- Git diff, side by side: the empty half beside a line that only one side has takes that change's color, a shade lighter, as in JetBrains IDEs. It used to be gray.
- Git diff: a change of whitespace alone, such as a tab for spaces or one more space, is marked inside the line. With Whitespace set to Trim or Ignore, the whitespace that setting ignores is not marked.
- A file's tab shows the file's icon, the one the Files sidebar gives it, in place of its Space's badge. Tabs of terminals, agents and other tools keep the badge.
- Git mode is faster. Staging, unstaging, discarding and committing no longer check the folder's Git settings again after each write of the index. Measured on one large repository on a Mac: a commit with its checks went from about 290 ms to about 130 ms, a file's history shows its first rows after about 130 ms where it took about 440 ms, and a change made outside Yuzora shows after about 65 ms where it took about 315 ms.

### Fixed
- With the Yuzora layout, a color theme other than Yuzora's own no longer shows a magenta line beside the sidebar, and the resource usage popover opens under those themes.
- Git: a stash that includes untracked files takes them out of the work tree, and popping it brings them back. They used to stay where they were, so the pop refused to write over them and the stash was kept. Smart checkout stashes this way, and with an untracked file around it left a "yuzora: smart checkout of …" stash behind on every switch. "Keep index" on a stash keeps the index. It used to fail after the changes were already stashed.
- Git: opening a repository no longer waits for seconds when macOS is slow to start watching the folder.
- Git: the check a folder goes through before you trust it sees a submodule whose index entry has mode bits that git never writes. Such an index comes from outside git, for example from an unpacked archive.

## [0.1.1] - 2026-11-12

### New
- **Settings › Database sets how many rows a result keeps.** A query or a table read stops once it has this many rows. The limit is 100,000 unless you change it, and can be set from 100 to 5,000,000. The next query or table read uses the new value. Changing it used to take an edit of `settings.json`.

### Fixed
- Git: the branch popup, opened from the branch button in the Git sidebar, lists its actions (Update project, Pull…, Fetch, Push…, New branch… and the rest) and your branches and tags. It used to show only its search box. Pull has no other button, so it couldn't be reached. A list longer than the popup scrolls inside it.
- Git: in the Git sidebar's repository picker, pressing Enter before any arrow key no longer drops the repository you pinned when it isn't on the list, because it couldn't be read or the list was cut short before it. The picker closes and the pin stays.
- Git diff: when a row of the right-click menu fails, as when the copy doesn't go through, the menu closes and a toast says why. The error used to be drawn in a row that the popup cut off.
- Database: picking another table in the sidebar while a statement of yours is still running in the pane's SQL tab asks first. You can keep it running, or stop it and open the table. It used to be stopped without a question, and on SQL Server that rolls its transaction back.
- Updates: when an update can't be installed, Settings › Updates says why only while that update is the one waiting. The reason used to stay on the page after a newer update was downloaded. A failure at startup is tied to the first update Yuzora finds waiting after it.
- macOS: the application menu is named Yuzora and says Hide Yuzora and Quit Yuzora, and the command palette says Quit Yuzora. They said Herdr. Typing "herdr" in the palette still finds the entry.
- Most counts of one are written in the singular: "1 pane · 1 Space" and "1 agent" in the status bar, "1 change" and "1 commit to push" in Git, "1 row affected" in Database, and "1 file has conflicts." in the notes of the Git panes.
- A count from 999,500 to 999,999 is no longer written `1000k`. The Git sidebar's line counts write `999k`, and the Database sidebar's row counts write `1M`.

## [0.1.0] - 2026-11-12

### New
- **Files open in a tab of their own.** Clicking a file in Files, a search hit or a file you just made opens it in a new tab after the current one. A file that is already open is shown where it is, also when its tab was restored after a restart. To split the current tab as before, right-click the file and choose Open to the Side. Renaming an image in Files replaces its pane under the new name.
- **Edit and save files in a Space on another machine.** Files in a remote Space are no longer read-only. A save replaces the file in one step and keeps its permissions and owner. If the file changed on that machine after you opened it, you get a conflict instead of an overwrite. Saving needs `sh` on that machine, and herdr-core 0.1.19 or newer on this machine and on that one. A file over 8 MiB can't be saved there, and a file of 8 to 16 MiB opens read-only. A file also opens read-only when a save can't keep its owner or group, or when you can write it only through an ACL or a supplementary group.
- **New file, new folder and rename in a Space on another machine.** The Files sidebar's toolbar, right-click menu and keys create and rename there as they do on this machine. A name that a file, a folder or a link already has is refused with "already exists", and nothing is replaced. A rename that only changes case works on a file system that ignores case. New files and folders get the permissions that the machine's own `touch` and `mkdir` give. A document open at a renamed file, or under a renamed folder, moves to the new path with its unsaved edits, and the next save goes there. Deleting on another machine isn't available yet.
- **Copy from a Git diff.** Click a row to select it, and Shift-click another row to extend the selection. Cmd+C (Ctrl+C on Windows and Linux) copies the selected lines as they are in the file, with tabs and trailing spaces, and without line numbers or `+` and `-`. In a side-by-side diff, the selection belongs to the side you clicked. Right-click a row for Copy, Copy hunk and Copy as patch.
- **Select diff rows by dragging.** Press on a row's text and drag across other rows to select them, on the side where you pressed. Holding the pointer near the top or bottom edge of the list scrolls it. Cmd+C copies the selection.
- **Dialogs, popups and toasts fade in.** Dialogs and popups fade in and move 6 px into place over 120 ms, and toasts over 160 ms. The right dock's selection slides to the mode you pick, the resource bars move to their new length, and settings switches slide. With the system's Reduce motion setting on, everything appears at once. On macOS and Windows, Yuzora reads that setting only when it starts. On Linux it comes from the desktop portal, and a session without one always plays the animations.
- **Up to date with Herdr 0.1.15.** Terminal rows are as tall as in Ghostty, so more lines fit in the same window. On macOS, files and screenshots can be dragged into a terminal. A terminal printing a lot of output no longer freezes the whole window. With many tabs, the tab bar scrolls to the active tab. The Spaces sidebar groups worktrees right away in large repositories.

### Fixed
- Files: switching to a Space no longer shows "Loading files…" first. A folder you have seen shows its last tree at once, with its open folders and selection, and is read again in the background. A folder you haven't seen lists its files before Git answers. With a simulated remote machine that adds 100 ms to every call, switching back to its Space showed the tree in under 130 ms, against 927 to 968 ms before (debug build, screen sampled about every 60 ms).
- Files: the right-click Rename…, New file… and New folder… open their name box at once instead of showing "This view could not be re-rendered". When a new file, a new folder, a rename or a move to the trash fails, the notice starts with the cause, for example "notes.txt already exists".
- Git: the Git mode follows a switch of project in the next frame. It used to check once a second and show an empty "Reading the repository…" in between. A repository you have seen shows its last state at once, and `cd` inside the same repository no longer resets the list. Switching between two local projects you had seen took 82 to 101 ms over 7 switches, down from 153 to 1047 ms over 14 (debug build, screen sampled about every 60 ms). The status bar's branch also follows at once instead of every 2 seconds.
- Git: every button acts on the repository it was drawn for. Each repository keeps its own commit message, author and amend, so a message typed in one repository is no longer committed in another. A Discard you were asked about is cancelled when you leave. Yes reads Git again first and deletes nothing if the change is no longer the one you were asked about. For mod authors, `messages()` in `yuzora:git` no longer returns `authors`.
- Git: with several projects open, Graph and the diff, merge and rebase panes stay in the Space you are in. They used to jump back to the project that opened one first. Each Space keeps its own. After updating, a diff request left over from beta.4 no longer shows another project's file.
- Git: the side-by-side diff gives each side half the width. Drag the divider to set the split anywhere from 15% to 85%, and double-click it to go back to half. One split is shared by every diff and kept after a restart. A long line stays on its own side, both sides scroll sideways together, and a scrollbar appears at the bottom when a line is too wide.
- Git: a side-by-side diff that is read again, after a save, a stage, a commit or a fetch, keeps its sideways scroll position. If Yuzora was once too busy to measure a long line, the sideways scroll range no longer stays too wide.
- Git: a tracked file whose text in the index can't be read, as when a required filter fails (git-lfs that isn't installed), no longer opens as a new file. The diff pane shows the error instead. Discarding all of such a file used to delete it.
- Database: table edits save. Rows can be edited as soon as they are read, without waiting for the row count, and a save no longer waits behind the count. Cmd+S (Ctrl+S on Windows and Linux) saves, also while the cell editor is open. A save that waits on a connection or on a row lock held elsewhere can be stopped with Stop, and the message says whether anything may have been saved. The toolbar's Stop stops only its own statement, never a save in progress. The grid says why a table can't be edited, a failed save's full server message can be expanded, and Discard and Write back stay visible in a narrow pane.
- Database: on SQL Server, a trigger that returns rows no longer makes a save roll back, and the first save after the server closed an idle connection reconnects and goes through. A table with a `geography`, `geometry` or `hierarchyid` column shows an error instead of loading forever. On PostgreSQL, Stop goes to the server the connection is on, not to the address the host name points to when you press it. Text an input method is still composing is no longer saved when you click Write back or leave the cell.
- Database: on SQL Server, a `datetime` or `smalldatetime` cell saves a year-first date, such as `2024-01-06 10:00` or `20240106`, as typed under any login language. A date that Yuzora can't read for certain is refused before anything is sent. PostgreSQL tables are read and saved with `datestyle = ISO` and `extra_float_digits = 3`, so a `timestamptz` read with a zone abbreviation such as `CST` is no longer written back hours off, and a row whose key is a floating-point number is found. The SQL tab keeps the server's own settings, as `psql` does.
- Database: clearing a cell of a type that has no empty value (numbers, booleans, dates and times, `uuid`, `inet`, `json`) saves NULL, and the cell shows NULL before you save. SQL Server used to save 0 or 1900-01-01, and PostgreSQL mostly refused. Text cells still save an empty string.
- Database: a table is read and saved on a connection of its own. `SET` statements, temporary tables and `USE` in the SQL tab no longer change how a table is read or saved. A table on a SQL Server that opens transactions by itself (`IMPLICIT_TRANSACTIONS`) now saves.
- Database: picking another table in the sidebar while a table is open no longer shows "This view could not be re-rendered" or stays on "Loading…". The pane switches to the table you picked, and asks first if it has unsaved edits.
- Database: in a table pane's SQL tab, Run and Cmd+Enter no longer do nothing while the table is still being read, for example while it waits on a transaction the SQL tab left open. Run stops that read and runs the SQL, so a COMMIT takes one press. A statement of your own that is still running isn't stopped, and the SQL tab says to press Stop first. Unsaved edits, including a save in progress, are asked about first.
- Database: pressing Stop on a table save before Yuzora has sent COMMIT now always saves nothing, also when the app was too busy to notice the Stop in time. It used to save and then say the database may have saved the changes. On SQL Server, browsing a database's objects or opening a table no longer fails with "deadlocked … Rerun the transaction" (Msg 1205) while another session creates or drops tables. Yuzora reads again instead.
- Database: opening a table shows its rows without waiting for the table's description, and reads that description once per open instead of twice. Over a link with 50 ms round trips and the connections already open, the first rows of a 500-row table showed in 116 ms on PostgreSQL and 67 ms on SQL Server, against 341 ms and 354 ms before (debug build, medians). On a database with no latency you won't notice a difference. Stop pressed before the table's key is read ends the load at once and leaves the rows read-only. A table whose columns changed while it was being opened also opens read-only.
- SSH: when you change the address, port, user or jump host of a host you saved in Yuzora, it becomes a new host and Yuzora ends the connection to the old one, with its tunnels. Its saved password goes with it. An SFTP pane, a transfer or a file opened for editing that belongs to the old one says there is no such host; open them again from the new one. SFTP used to keep working on the old server while the list named the new one.
- Windows: Yuzora can update itself when you start it from its Start menu shortcut. Updates used to fail whenever it was started that way. If an update can't be installed, Settings › Updates says why and what to do, and Restart shows a notice that opens that page. If you installed 0.1.0 over a beta, restart your PC once. The beta's herdr-core still holds Yuzora's install folder and stops the first automatic update until it ends. Restarting ends it, and your terminals with it. If you would rather not restart, run `hc server stop` in a terminal outside Yuzora instead. It ends every terminal and the agents running in them, the same as a restart would.
- Updates: the update notice says `Yuzora <version> is ready` instead of `Herdr <version> is ready`. A beta that updates to 0.1.0 still shows the old wording.

## [0.1.0-beta.4] - 2026-11-10

### New
- **Right-hand dock.** A layout with a side panel (main, and the default yuzora) gets a 40px mode bar next to the panel with Files, Git, Database and SSH. A layout without one (terminals, win98, your own) gets a drawer on the right edge, and a mode you click opens in a window. The open mode stays put when you switch Spaces, and changing the layout no longer makes Yuzora's tools disappear.
- **Herdr's own Spaces and Agents on the left.** The default yuzora layout now uses Herdr's native Spaces and Agents lists (the top left reads "Herdr"), and Files, Git, Database and SSH moved to the right-hand dock. The Space color set in Yuzora shows on the avatar in the left list. If you edited `yuzora.json`, your copy is kept as `yuzora-edited`; an unedited one is replaced automatically.
- **A dock setting for each layout, and one for startup.** Settings › Mods › Layouts lets each layout set its right-hand dock to Auto, Drawer or Off, which takes priority over the layout file's own setting. Settings › General › When Yuzora opens picks whether the dock opens in Files, Git, Database or SSH, or stays collapsed.
- **`Cmd+Alt+B` (macOS) / `Ctrl+Alt+B` toggles the right-hand dock.** An unedited beta.2 or beta.3 `keys.json` is updated to the new defaults automatically (this includes Herdr's terminal search, Cmd/Ctrl+F). An edited one is left alone: add `"cmd-alt-b": "yuzora-modebar.toggle"` (or `ctrl-alt-b`) yourself.
- **Synced with the official herdr-app v0.1.14.** A herdr-core connection error now shows its reason and a retry, terminal search (Cmd/Ctrl+F) and scroll commands, a scrollbar on panes, `pane.swap` for mods, and Add machine now tells you the command to run. The herdr-core requirement is unchanged (0.1.11 or newer, generation 1). One step of v0.1.14 is left out: after an update it downloads Herdr's core installer and runs it, to turn a herdr-core that is still a single executable into the Herdr Core app. Yuzora doesn't run a downloaded script by itself; if you want that, run the official herdr-core installer yourself.

### Fixed
- Git: when an open repository's `.git` goes missing, Git commands (fetch, push, status and the rest) no longer fall through to a repository around it and run there. `GIT_CEILING_DIRECTORIES` stops the search; where the path above contains `:` or `;` and no ceiling can hold, each command first asks Git which repository it found and is refused unless it is this one. Hooks get no extra `GIT_DIR`.
- Git Log: a very long commit message can no longer be cut off by the render time limit on a slow machine (each paragraph is now a single text element).

## [0.1.0-beta.3] - 2026-11-05

### New
- **The whole app interface is English only now, and the language setting is removed.** A language you saved earlier (Chinese, for example) causes no error; the app shows English.
- **Git sidebar repository picker.** A Space with several repositories lets you pick which one to show (follows focus by default, or pin it; each Space remembers its choice). Finding repositories runs no Git, and the chosen one goes through the trust check. Command: `yuzora-sidebar-git.pick-repo`.
- **Resizable Git Log detail.** The detail can be scrolled and its top/bottom split dragged; double-click restores the default. The detail shows the full commit message (up to 2000 lines).
- **Simpler tab bar and sidebar.** The "New pane ▾" menu, the two split buttons and "Next layout" are gone, and the `layout.switch` default shortcut (⌘⇧L / Ctrl+Shift+L) is removed. Bind `yuzora-shell-tabs.new-pane` (a dot, not a colon) yourself to open the new pane menu; the old default binding in `keys.json` is skipped.

### Fixed
- Windows no longer pops up a stream of console windows while Yuzora runs Git, file and remote commands.
- The tab bar lists only the current Space's tabs again, as Herdr does, instead of every Space's tabs.
- Git diff, side by side: each side is as wide as its own longest line (an added file's empty left side no longer takes the width of its longest line), and a click on a side's line numbers picks that side's line where the row lays it out.
- Trusted folders: `trusted.json` is changed one writer at a time (threads and processes alike, under `trusted.json.lock`) and replaced whole, so a folder trusted at the same moment as another is no longer lost, and a command that reads the list meanwhile no longer takes the folder for untrusted.
- Untrusted folders: the Changes panel's diff and Commit and the worktree dialog's Enter ask again whether the folder is trusted right before they run Git (its config may have gained a program since the panel last read it), and the Git the Files panel runs reaches no remote at all, a local one included, so a Git older than 2.44 can't fetch for a partial clone either.
- Trust check: the repository's config is read in the same shell as the submodule scan, so each check is one git call (one `hc exec` on a machine), and an answer without the config's exit code counts as unreadable; the Changes panel's refresh no longer asks a second time for the diff it opens on its own.
- Files: on macOS and Windows, changes inside a folder that the root `.gitignore` or `.git/info/exclude` ignores (a build's `target/`, `node_modules/`) no longer wake the Files sidebar and panels.
- Files, Windows: a write into an ignored folder is no longer reported as a change of the folder itself (it made the panels reload once per build batch); the folder being created, removed or renamed is still reported.
- Status bar: the Git branch look takes one round trip on a remote machine instead of three, and two reads run in parallel on a local one.
- Remote Git reads: a diff's independent reads (index entry, blob, kind, HEAD, modes), the log's refs and the repo's operation state are sent together instead of one after another (unstaged diff 5 → 2 round trips, staged 4 → 2, refs 3 → 1), and the index side of a diff is read by the entry's object id so it matches the entry it was checked against.
- Windows: the installer's prompt to remove an older all-users Yuzora now notes that connections and settings are not brought over automatically yet.
- Windows: SFTP "Edit" no longer closes Notepad after 30 seconds, and Settings can move templates to the Recycle Bin and show files in Explorer.
- Windows: the editor, Markdown and image panes now reload when the file changes on disk, and the SFTP local panel shows `C:\…` paths.
- Running programs on this computer (Git, search, scripts) no longer waits for polling: a `git --version` call dropped from about 52 ms to 29 ms on Windows and from about 53 ms to 8 ms on macOS.
- Git diff pane: it loads again only when a change may touch its file, the one it was renamed from, a folder above or a path inside either, or a `.gitattributes`, instead of for any change in the repo; when the changed paths can't be told (the index or refs git wrote, a rescan) it loads again as before.
- Trust check, on this computer (macOS and Linux): a plain repository's answer is kept while its `HEAD`, `index`, `config`, `config.worktree`, `objects/`, `refs/`, `remotes/` and `branches/` stay as they were and `.git` and `commondir` lead to the same dirs; a gitlink in the index, a `modules/` folder, an `include` in its config, a split or sparse index (git is asked whether it reads a shared index), a file system whose kernel doesn't keep change times itself (kept only on APFS, HFS+, ext2/3/4, XFS, Btrfs, tmpfs, ZFS and F2FS; not on FAT, exFAT or network file systems), a file changed in the 3 s before the scan, or one that changed during it means scanning each time. Opening a diff in an untrusted folder took 74 ms and now takes about 38 ms; a Files reload's check, 47 ms and 8 processes, now 0.
- Git sidebar: the +/− counts and buttons are no longer covered by long file names, and 6-digit line counts read `150k`.
- The `herdr.d.ts` in the app home showed mod command shortcuts with a colon, which made the whole `keys.json` invalid when copied; it now shows a dot.

## [0.1.0-beta.2] - 2026-11-04

### New
- Yuzora is now built on herdr-app: the default Yuzora layout (a sidebar with 5 modes on the left, a mode bar and a status bar) and the yuzora-dark theme.
- The Yuzora theme now uses the brand's blue and cyan, with a new light version, yuzora-light; by default it follows the system's light or dark mode.
- No usage data is sent anymore; feedback opens a GitHub issue.
- Workspace sidebar: Spaces / Agents tabs, a scope chip for each machine (an LED shows the connection state), a "Needs attention" section, and a tree of machine → Space → worktree → agent; an agent's state is shown by both color and shape.
- A new Space starts by picking a folder (on a remote machine, you type the path and it is checked on that machine). The Space is named after the folder and its terminals start there; if a Space already exists for that folder, Yuzora switches to it.
- The mode bar shows a badge count for each mode; each tab in the tab bar carries a Space badge and a state, and "+ New pane" mixes tool panes, terminals and agents as splits in one tab.
- Pane headers and frames: the border brightens on focus, and the border and header turn amber when an agent needs a reply; the status bar shows the number of panes, Spaces and agents, the number that need a reply, the current branch with ↑↓, and the HERDR version.
- The Welcome, What's new and Feedback screens now carry Yuzora's brand; the interface font is now the system font.
- When sharing herdr-core with the official Herdr: the version-mismatch screen uses Yuzora's name and explains that the core is shared; if the core restarts as a version Yuzora can't use (for example, Herdr moved to a new generation), Yuzora doesn't connect and keeps the reason on screen (click it to open the update page), and reconnects automatically once that's fixed.
- SSH / SFTP mode: lists ~/.ssh/config, Yuzora's own hosts and herdr machines, with connection state and latency; on first connection the host key's fingerprint is confirmed, and a changed key triggers a warning.
- Side-by-side SFTP transfers: browse this computer and the host side by side and transfer with → / ← or drag and drop; the queue shows progress and speed, and a transfer can be cancelled, retried and resumed where it stopped, keeping permissions and times; a remote file can be opened in a local text editor and is uploaded each time it's saved.
- Host quick actions: open SFTP, a new terminal, a HERDR session, and known-hosts management. Databases can't connect through an SSH tunnel yet.
- The bottom-right corner of the window shows the CPU and memory Yuzora uses on this computer (the app itself, the terminals and agents in herdr-core, and the tools Yuzora starts); click it to expand each category; ⚠ shows when sampling runs into a problem.
- The app now updates itself from Yuzora's GitHub Releases: it checks every hour, only installs an update whose manifest signature and SHA-256 both check out, and applies the update on the next restart. A beta build only updates to a stable release (0.1.0 and later), never to another beta; download betas by hand.
- Installers: `Yuzora_<version>_aarch64.dmg` on macOS (Apple Silicon only, ad-hoc signed; the first time you open it, click "Open Anyway" in Privacy & Security), `Yuzora_<version>_x64-setup.exe` on Windows, which needs no admin rights, and a tar.gz with `install` on Linux. The command-line program is called `yuzora`.
- Settings now open from Yuzora's "General" page, with a new "Yuzora" group listing each feature's settings page; the Privacy page explains that Yuzora collects and sends no data.
- General settings: language (follow the system, English, 繁體中文), theme, font and size, zoom, and terminal clipboard writes.
- Agent templates: manage each machine's herdr-core templates in Settings (edit in a form, check before saving, move to the trash), and "Start from template" in a chosen Space and tab.
- Mods management: lists shipped, edited, cloned and personal mods and layouts with their errors; you can clone, show in folder, check, reset and switch layouts, and install from a folder after a trust warning.
- Databases: the sidebar's "Databases" mode connects to PostgreSQL, SQL Server and SQLite (passwords are kept in the system keychain), with a database picker and a schema tree; the table pane has Data (a virtual-scrolling grid, sorting, copying, and editing cells that are written back in a single transaction), Structure (columns, indexes, foreign keys, DDL) and SQL tabs; the SQL pane runs the selection or the whole script, with several result sets, cancelling and a history.
- Files sidebar: follows the current pane's repo, with Git marks and file icons colored by type; create, rename, move to the trash, copy the path, and reveal in Finder; fuzzy file-name search and content search (with ripgrep when it's there, a built-in search otherwise).
- Code editor: tree-sitter highlighting for 14 languages, conflict checks on save, and find and replace; a file changed on disk reloads by itself, and you're told when an agent is editing the same file.
- Markdown preview (kept in sync with the editor as you type, with a switch to the source) and an image / SVG viewer. A repo's SVG is drawn in a separate process with time and memory limits; one past them shows a placeholder, with the reason in the image viewer (a Markdown preview shows only the placeholder). Files in a remote Space can be browsed and opened read-only.
- Git (modeled on IntelliJ IDEA): the sidebar's Git mode stages, commits (amend, sign-off, skipping hooks, message history and templates) and pushes; the diff pane stages or discards a single hunk or the selected lines; the commit log with its branch graph, filters and context menu; the branch popup (smart checkout, merge, rebase, compare); three-way merge for conflicts; interactive rebase; Annotate; stash, tag, remote, worktree and patch management; a Git settings page.
- Git asks before it trusts a folder: until you trust it, Yuzora runs no Git there that would start a program the repo's own settings name (filters, SSH commands, remote helpers), including the settings of the Git folder kept in, or named from, `.git/modules` for a submodule that isn't checked out, and a push, of a branch or of tags, leaves submodules alone until then; a partial clone asks first too, since it fetches what it lacks as it reads (the Files panel's folder watch on Linux waits for it as well). Reads Yuzora runs on its own stay offline until then. The background fetch, and a fetch, pull or push you start yourself, use only Git's built-in transports, never a remote helper, until then, and in a folder whose config runs programs they wait for trust too. The background fetch runs no hooks; Git you start yourself, a commit or a push for example, still runs ordinary hooks.
- Untrusted folders: until you trust a folder in the Git mode, Yuzora runs no Git there that could start a program the repository's own config names (a filter, an fsmonitor hook). The Changes and Files panels and the worktree dialog say the folder isn't trusted yet, the Spaces list reads the branch and ↑↓ from refs only, and on Linux watching such a folder no longer asks Git for its ignored folders.
- Synced herdr-app upstream to f6fe216 (after v0.1.12): optional terminal font ligatures (`font_ligatures` in `settings.json`, off by default), the shortcuts help closes when pressed again, and fixes for the starting size of pane programs, the focus frame, control-key aliases and more.

## [0.1.21] - 2026-12-08

### New
- **Overflowing tabs show hidden-tab counts instead of a scrollbar.** Click the count on either side to jump straight to hidden tabs.
- Choose how Herdr updates in Settings › Updates (Automatic, Notify only, or Off), or turn off self-updates with HERDR_APP_NO_UPDATE=1. On macOS, Finder/Dock and Homebrew cask installs can set "updates": "off" in settings.json. (#207)

### Fixed
- **Scrolling and typing no longer freeze on macOS** when terminals or mods draw rapidly. (#1755, thanks @hugompham)
<!-- only macos -->
- **Mouse wheel and trackpad scrolling stay smooth** in busy full-screen programs.

## [0.1.20] - 2026-12-03

### Fixed
- **Tab bars and key bars at the edge of full-screen programs no longer look twice as tall.** OpenCode, htop, Vim and man showed their colors stretched into the space around the terminal.
- On Windows with WSL, opening a worktree is faster, shows the real error when something goes wrong, and no longer runs commands in the wrong folder when a space's folder is gone.

## [0.1.19] - 2026-12-03
<!-- spotlight -->

### New
- **A new look for the Herdr layout.** Tab, header and program are one surface, and its color follows the program you run. Pane headers show the folder and branch, and full-screen apps go edge to edge. The status row is gone; agent counts sit in the Agents heading.
![Switching from btop to Vim in the new layout](https://media.herdr.dev/0.1.19/layout.webp)
- **Spaces keep their color dots, or show letters.** Switch in Settings › Look › Space marks.
![Spaces with color dots, and the same spaces with letters](https://media.herdr.dev/0.1.19/space-marks.webp)
- **Run your terminals in WSL.** Pick a distro under Settings › Machines and restart. Your terminals, agents and files live on Linux, and Herdr stays a Windows app. (#872, thanks @hayatosc)
<!-- only windows -->
![Picking Ubuntu under Settings, then a shell running in WSL](https://media.herdr.dev/0.1.19/wsl.webp)
- Hebrew and Arabic read in the right order in terminals when you set terminal_rtl to true in settings.json. (#1199, thanks @barnuri)
- Settings › Look also sets pane gaps, what the sidebar button does (fold to a rail or hide), and whether an agent's helpers start folded.
- **For layout and mod authors.** Layouts can declare their own options in Settings › Look, round corners and pane frames, and embed a bare Files or Changes. Mods can read terminal rows, select exact ranges, send keys and see when an agent's state changed.

### Fixed
- **Agent tabs follow the program that's running,** and go back to the shell's name when it exits. (#1447, thanks @yurii-merker)
- Two Herdr windows on the same machine arrange new terminals the same way.
- If your settings file can't be saved, Setup still uses the herdr-core you picked and leaves the file as it was.
- Full-screen programs fill the pane's edges, and short highlights stay out of the padding.
- Kitty images honor their placement offsets and stacking.
- Terminal search results stay on one line, narrow windows keep the tab and window controls visible, and clicking a button dismisses its tooltip.
- Dim text is easier to read in light themes, and shortcut labels look the same everywhere.

## [0.1.18] - 2026-11-24

### New
- **Shift+click extends a terminal selection,** like in other terminals. (#1409, thanks @nathankim0)
- **Fade the panes you're not in.** A layout sets how much with veil on its pane frame. (#701, thanks @jaklimoff)
- **Bold text can have its own weight:** font_weight_bold in settings.json or a layout. (#1186, thanks @Rinai-R)
- **Jump to an agent by its place in the list** with agent.select. (#1176, thanks @martintrifunov)
- Agents read your own notes in AGENTS.local.md in your Herdr folder, and Herdr never overwrites that file. (#1090, thanks @darkwebber)
- For mod authors, a lot more to build with:
  - Add entries to the command palette. (#1354, thanks @Mharlin)
  - Open the system file picker with pickFiles. (#1385, thanks @Srv-02)
  - Read and highlight what someone selects in a text view, and pause work while the window is hidden. (#1265, #1320, thanks @bkegley and @melnychuk)
  - Read where a list is scrolled, follow a drag outside its element, and handle the mouse's back and forward buttons. (#971, #523, #1142, thanks @jaklimoff, @bborn and @davonium)
  - Editors: switch soft wrap, set the tab width, color Markdown, and give back focus with blur(). (#1077, #1256, #1316, #1257, thanks @JinJieBeWater, @chasereyn and @Ituking)
  - Show HTML inside Markdown as plain text, get line and column for clicked file links, and color dividers on hover. (#1073, #1237, #1041, thanks @aetoskevin, @barnuri and @jlopezlira)

### Fixed
- **Closing a tab no longer ends agents started with --outlive-parent,** or the spaces showing them.
- **Files and Changes use far less CPU on big repositories.** They share one git scan, slow down when scans are expensive, and stop while the window isn't focused.
- **Remove worktree stops the space's programs before it deletes the folder,** so running dev servers can't leave a half-deleted checkout behind. (#1430)
- **The Files panel opens files on remote Windows machines again.** 0.1.17 showed every file as unavailable when Git was installed there.
- **Starting Herdr from a terminal with herdr-app & no longer freezes it.** (#1291, #1295, thanks @archit15singh)
- On WSL and other desktops without a primary selection, middle-click pastes the clipboard again.
- A zoomed tab unzooms when it's back to one pane. (#1424, thanks @jaklimoff)
- Ctrl/Cmd-clicking a file link with a line range or a #L anchor opens the file. (#1422, thanks @Ituking)
- A space name that starts with an emoji shows the whole emoji as its avatar, skin tones and flags included. (#1394, thanks @Srv-02)

## [0.1.17] - 2026-11-22
<!-- spotlight -->

### New
- **Choose what a Ctrl/Cmd-click does.** A mod can take over clicks on links and file paths in your terminals. Open localhost links through your SSH tunnel, jump to file.rs:42 in the Neovim you already have open, or show a screenshot in a pane. Ask your agent to write one for you. (#228, #1203)
- **Resize panes from the keyboard.** Add pane.resize to keys.json, for example on Ctrl+Alt+arrows. (#1087, thanks @darkwebber)
- **Name your panes.** Rename is at the top of the pane menu. (#1086, #1160, thanks @darkwebber and @abhijit-s)
- Cursor and VS Code remote links open when you Ctrl/Cmd-click them. (#998, thanks @martintrifunov)
- The file preview and the Changes diff use your terminal font size. (#648, thanks @carun)
- For mod authors: a layout turns link mods on with link_handlers, scripts can name panes with pane.rename, and copies of a mod with the same props now share localStorage.

### Fixed
- **A mod or layout with a dot, colon or emoji in its name no longer crashes Herdr.** Before, it crashed every time that mod or layout opened, startup included.
- **Remove worktree checks before it closes anything.** It refuses a main checkout and tells you when a worktree is locked.
- **The Changes panel keeps up when you switch spaces,** even if the last repository was slow or a file preview got stuck. (#1253)
- **A mod waiting on a TCP connection no longer freezes the whole window.** Saving it reloads in a moment instead of several seconds. (#1234)
- **Toasts show the whole message,** long errors included, and scroll if it doesn't fit. (#782, thanks @Danipulok)
- Keeping a peeked agent from another machine puts it in a space on that machine. (#1165, thanks @DeevsDeevs)
- In the agents list, a sub-agent you kept as a pane shows its own "done", names keep an emoji at the start, and the rail marks the agent you're on. (#1004, #1141, #969, thanks @martintrifunov, @eatnows and @jaklimoff)
- The command palette only offers themes that fit your light or dark window. (#1120, thanks @Fiyxxx)
- A text field in a dialog keeps the keyboard when you come back to it. (#1089, thanks @darkwebber)
- A repository kept as project/.bare is named after the project. (#1001, thanks @mfassaie)
- Agents start and show up under shells like nushell, and NixOS wrappers stay first on PATH. (#240, #686, thanks @gek0v)
- Pasting an image or files into a terminal on another machine shows "Sending" while it's on the way.
- After a mod reload, the app log says which of its tasks were cut off. (#1034, thanks @tjbtiller)
- The status bar says "1 agent", and Split down has its own icon. (#982, #996, thanks @henrik and @nhat251)

## [0.1.16] - 2026-11-14

### New
- **On macOS, Herdr has a full menu bar.** File, Edit, View, Window and Help, each item running the same command as its key, and showing your own shortcut when you changed it in keys.json. Cmd+M minimizes the window (if you edited keys.json, add `"cmd-m": "window.minimize"` yourself). (#783, #902, thanks @franklintra and @Zihao-Qi)
- **On macOS, Cmd+A selects all text in a terminal,** as in Terminal.app and Ghostty (if you edited keys.json, add `"cmd-a": "terminal.select_all"`). Elsewhere `terminal.select_all` can be bound in keys.json. (#871)
- **Terminal text weight is a setting:** `font_weight`, also in Settings and in a layout. Text looks as before unless you change it; lighter weights look closer to Ghostty. Bold stays bold. (#332, #134, thanks @abhijit-s)
- **Line height, letter spacing and scroll speed are settings,** also in the Settings window: `terminal_line_height`, `terminal_cell_width` and `terminal_scroll_speed`. (#962, thanks @glappen)
- **Copy on select can be turned off:** `"copy_on_select": false` in settings.json. (#656, thanks @martintrifunov)
- **New worktree can put checkouts in a folder you choose:** `worktrees.directory` in settings.json. The default stays `~/.herdr/worktrees`. (#1011, #855, thanks @SabotageAndi)
- **A layout can blur the desktop behind a see-through window** with `window_blur`. (#702, thanks @jaklimoff)
- Mods can make files and folders draggable into a terminal (`drag_paths`), which types their paths there. (#320, thanks @youpele52)
- **Goose, oh-my-pi (omp) and Cursor's agent** show with their own icon and name and start from the new agent menu. (#544, #730, #728, thanks @jespada, @fang2hou and @yankewei)
- When a remote Linux machine would stop your agents once you disconnect, Add machine and Settings > Machines say so, with the one command that fixes it (needs herdr-core 0.1.21).
- Mods can select terminal text from the keyboard, for a copy mode: `terminal.select`, `terminal.adjust_selection` and the selection in `focused()` and `terminals()`. (#360, thanks @guillaume86)
- Mods can set the window title, hear a trackpad pinch (`on_pinch`), and read and replace a script editor's selection. (#681, #788, #923, thanks @emma-campbell, @c3nx and @BernardMora)
- Mods can stop a folder watch they no longer need. (#878)
- Mods can read how far each terminal pane is scrolled (`panes()` `scroll`), for example to draw their own "jump to bottom" button. (#1015, thanks @enesbala5)
- Mods can tell when `herdr-app check` is loading them (`checking()`), to skip starting helpers or writing files during a check. (#1033, #927, thanks @tjbtiller)
- On macOS, mods can put a badge on Herdr's Dock icon with `setBadge`, for example how many agents need you. Herdr sets none by default. (#1027, thanks @danicrg)
- `space.new` and `tab.new` can open without taking the focus. (#602, thanks @claytonfaria)
- `tab.move` can step a tab left or right (`by: -1` / `by: 1`), so keys.json can bind it directly. (#1040, #1003, thanks @sundarshahi)

### Fixed
- **Editing a mod many times no longer breaks every mod.** The mod engine used to run out of memory after a few hundred reloads, and mods that failed to load then stayed broken until Herdr restarted. (#760, #1020, thanks @chanyang721 and @tjbtiller)
- **Underlines draw in their style and color:** curly, dotted, dashed and double, as editors use for diagnostics. (#984, thanks @CptnKirk)
- **Images drawn by Neovim no longer show a thin line at every row.** (#985, thanks @Brusdeylins)
- **A tab Herdr named itself follows its agent's session title,** like the agents list, so a renamed Claude Code or omp session shows in the tab bar. A name you gave the tab stays. (#737, #618, #1031, thanks @chasereyn)
- **Pane navigation keys work while a pane is zoomed;** the zoom follows you to the next pane. (#968)
- **Zooming a pane gives it the keyboard.** Zooming a pane from its header or `pane.zoom` used to leave the keyboard on the pane it hid, so closing a pane could close the hidden one. (#1058, #1057, thanks @jaklimoff)
- **On Windows, agents and terminals start when PowerShell 7 isn't on PATH,** together with herdr-core 0.1.21 or newer (Herdr updates the core for you). (#967)
- **Middle-click no longer pastes the clipboard by accident on macOS:** it does nothing there, like Ghostty. On Linux it pastes your last selection, as other Linux terminals do, even with copy on select off. (#1025)
- **Scrolling over the tab bar moves one tab at a time.** A trackpad flick used to jump several tabs, so you could end up typing to the wrong agent. (#812, thanks @iyansr)
- Letters sit centered in their cells as in Ghostty. (#881, thanks @abhijit-s)
- Many folder watches no longer get stuck at the 64-folder limit after mods close or layouts switch. (#878)
- New worktree gives branches with non-Latin names (Korean, Chinese, Hindi, emoji) their own folder, instead of checking out into the repository's folder. (#1044)
- The Spaces sidebar stays responsive with many repositories, and one failed git check no longer makes a repository's worktrees lose their grouping. (#856, #857, thanks @Soph and @ibarsi)
- Selecting text in one mod no longer extends into the mods around it.
- A damaged saved value no longer makes the sidebar, tab bar or agents list disappear. (#1028)
- Agents started from + work when your shell is one Herdr doesn't know, like nushell.
- On macOS, agents started from + in fish show their name and icon. (#786, thanks @zztalker)
- When an update can't be put in place, Herdr says why (on Windows: close Herdr's terminals or restart) instead of "no update is ready yet".
- A core installed by a package manager is no longer updated by Herdr; Settings says a newer version is available so you can update it there. A core update error can be dismissed.
- Zooming no longer drops settings Herdr doesn't know (like mods' own keys) from settings.json.
- Add machine lists the machines you already added in their own section.
- The Settings window never overwrites a settings.json it can't read. (#411, thanks @abhijit-s)
- An unnamed tab is named after its program. (#892, thanks @akijakya)
- The spaces list keeps the active space in view, and long space names use the sidebar's width. (#977, #865, thanks @w4rc0n and @SiliconKaiser)
- A dropped file on another machine's terminal says why it wasn't sent, and mods asking for hc use the core Herdr found. (#811, #825, thanks @sundarshahi)
- `herdr-app shot` shows the current frame even when the window isn't being drawn, instead of an old one. (#1047, thanks @minatoaquaMK2)
- Text fields paint their selection in the theme's selection color. (#768, thanks @martintrifunov)
- An agent title starting with a bracket keeps it. (#935, thanks @fryorcraken)
- The Herdr 98 date and time dialog works. (#940, thanks @renny-ren)
- Mods: `tab.move` with a pane id fails instead of crashing Herdr, and a list's `scroll_to_bottom` lands on the last row. (#752, #973, thanks @abhijit-s and @jaklimoff)

## [0.1.15] - 2026-11-10

### New
- **Terminal rows are as tall as in Ghostty.** Herdr used to add about 15% extra space to every line, so the same font looked looser than in other terminals. Rows are now sized from the font itself, at every zoom and font size, and more lines fit on screen. (#66)
- **A layout can choose the mod that shows notifications:** `"toast": "<mod>"` in the layout. The shipped toast is unchanged. (#364, thanks @ngotchac)
- Mods can scroll a normal scroll area to one of its children: `ScrollHandle.new()`, `.track_scroll(handle)` and `handle.scroll_to_item(index)`.
- Mods: `knownAgents()` now rejects when the check itself fails, instead of reporting every agent as not installed.

### Fixed
- **On macOS, files and screenshots can be dragged into a terminal.** Dropping a file from Finder works right after typing, and the floating screenshot thumbnail (Cmd+Shift+4) attaches to Claude Code and other programs. (#654, #709, thanks @EliaTogni and @rqres)
- **On macOS, the + menu no longer shows every agent as "not installed" right after login or a restart,** and `herdr-app check` works then too. When Herdr can't check, it says so instead of calling agents missing.
- **On macOS, reopen older terminals once.** Terminals opened before herdr-core 0.1.20 can still end when Herdr quits, and this update quits Herdr once. Once herdr-core is 0.1.20 or newer (Settings > Updates shows it), close and reopen those terminals, or restart your Mac, and they are safe from then on.
- **On Linux, Herdr opens on a fresh Ubuntu 26.04 or Fedora 45.** It no longer needs the X11 keyboard library on Wayland. (#839)
- **A terminal printing a lot of output no longer freezes the whole window.** (#748)
- **An agent you come back to leaves "done"** in the agents list.
- With many tabs, the tab bar scrolls to the active tab. (#802)
- Coming back to a terminal that another device (your phone) resized takes its size back when you click it or switch to its tab or space, not only when you type.
- The Spaces sidebar groups worktrees right away in large repositories (seconds before).
- The Open worktree dialog takes the keyboard after a slow first load. (#798, thanks @ilstar)
- Creating a worktree on this machine while a terminal on another machine is focused no longer fails and leaves the space out of the sidebar.
- Playing a GIF or other animated image in a terminal uses far less memory, and gives it back when the image leaves the screen. (#560)
- Settings: the font list stays inside the window, and Add machine shows login instructions you can copy.
- Layout terminal blocks stay in place when the connection to their terminal drops. (#761)
- Dragging a block that is squeezed very small no longer crashes Herdr.
- On Windows, clicking into an ssh or tmux terminal no longer sends a stray drag that changes its selection. (#759)
- Ctrl and Alt held during a mouse click or scroll, and Shift during a scroll, reach programs that track the mouse. Shift+click still selects text.
- The picker's earlier rows can be reached with the keyboard.
- The wide CJK space (U+3000) is drawn when the font has a glyph for it. (#777)
- A sub-agent on another machine shows under its parent in the agents list.
- A bottom pane header draws its divider above the header. (#712, thanks @Zihao-Qi)
- An agent's spinner after a title prefix no longer shows in its name. (#626, thanks @namastex888)
- An agent title that is a folder no longer replaces the tab's name. (#740, thanks @chasereyn)
- Clicking the "Esc" hint in a dialog closes it. (#690, thanks @VinhLe1410)
- Mod icons load when the mod folder is a link. (#427, thanks @ngotchac)
- The Changes diff keeps tab indentation. (#366, thanks @sundarshahi)
- From this version on, Herdr keeps space and tab details that a newer Herdr saved on the same machine, and saved files keep their permissions. (#729, #722, thanks @abhijit-s)
- On Windows, updates apply when Herdr was started from its install folder, file links with encoded characters open, and Add machine lists every host from a wildcard `Include`. (#673, #663, #672, thanks @sundarshahi)
- On KDE Plasma, the Herdr icon shows right after install. (#703, thanks @okurmustafa)


## [0.1.14] - 2026-11-08

### New
- Settings > Add machine tells you what to run when a machine needs a password, a new host key or herdr-core installed there, instead of opening a setup terminal. Once you've added it yourself, the list shows it as added.
- Mods can swap two panes by id with `pane.swap`. (#665, thanks @sQVe)
- Kimi Code gets its own icon. (#647, thanks @SuTang-vain)
- Mods can give `exec` a timeout: `exec(cmd, args, { timeout })` in milliseconds, up to 10 minutes (30 seconds by default). Opening a worktree in a large repository uses it.

### Fixed
- **Mods no longer all break at once after a while.** Opening Settings, the palette or a picker, or switching layouts, slowly filled up the mods' memory until every mod showed "This view could not be re-rendered". Mods also open faster now. For mod authors: the top of a mod's file now runs once and is shared by all its copies; keep per-copy state in the class.
- **On macOS, `herdr-app check` no longer leaves a second Herdr icon in the Dock.** Quitting that icon, or switching Herdr off under Background App Activity in Settings, ended every terminal. (#398, thanks @revofusion)
- Cmd+W and Cmd+Shift+W with Settings, the palette or a picker open close that window, not the terminal behind it.
- A pane that opens while the window is still laying out shows all of its output: a long line could lose its end, on screen and when copied.
- Layouts you've edited by hand keep all their pieces when a terminal in them ends or can't be reached.
- Two agents in one tab show their own names in the agents list.
- Codex started from the + menu keeps its own session, so closing one Codex no longer ends the others. This needs Codex 0.156 or newer. (#657, thanks @martintrifunov)
- On Windows, the + menu no longer marks installed agents as not installed.
- When Herdr can't reach a running core, it says why and how to fix it, instead of showing the install screen.
- On Linux with fcitx4, Chinese and other input methods keep working. (#558, thanks @SailorMoonQ)
- On Linux, the input method keeps working after switching windows.
- On KDE, the window no longer opens tiny. (#601, thanks @zdziejowski)
- New terminals start in the right folder when you open several at once, and start in your home folder when the folder they'd inherit is gone. (#511, thanks @JJLiebig)
- Zooming into a pane while moving between agents shows the right pane. (#568, thanks @martintrifunov)
- A kept sub-agent shows once in the agents list, under its parent. (#539, thanks @mertkaradayi)
- Toasts name agents by their proper name. (#530, thanks @thuanlm215)
- Find highlights all of a wide character. (#587, thanks @chanyang721)
- Clicking in a program that takes the mouse clears your selection. (#369, thanks @sundarshahi)
- The Changes list fills its panel and scrolls to every changed file. (#474, thanks @shadownrx)
- The palette scrolls past group titles, and shows ⌘ only on macOS. (#531, thanks @patrick-xin; #478, thanks @JJLiebig)
- Dialogs, the confirm dialog and Settings look right: sized to their content, rounded corners, layout previews and long theme names stay in their cards. (#593, thanks @karlAlnebratt; #570, #437, #621, thanks @martintrifunov; #457, thanks @yankewei)
- The sidebar rail's items line up. (#453, thanks @log4b)
- Pressing rename again closes the rename prompt. (#569, thanks @martintrifunov)
- Idle windows no longer wake every mod 20 times a second. (#548, thanks @abhijit-s)
- `herdr-app check` no longer touches the running app's shared mod state. (#516, thanks @JJLiebig)
- The terminal menu leaves out pane items where there's no pane, and mods see which terminal has the keyboard. (#553, #554, thanks @thuanlm215)

## [0.1.13] - 2026-11-04
<!-- spotlight macos -->

### New
- **On macOS, programs in your terminals can reach your local network and use the microphone.** Herdr's core is now its own app, Herdr Core: macOS asks once for each (the network prompt may say herdr-core), click Allow. Terminals opened before this update need to be reopened once. Node, Copilot or a model server on another machine connect; voice input works. (herdr-core#100)
- **Find in a terminal.** Cmd+F on macOS, Ctrl+Shift+F on Linux and Windows searches the screen and its history. If you've edited your keys.json, add "cmd-f": "terminal.search" (or "ctrl-shift-f") to its terminal section yourself. (#436, thanks @SOUMITRO-SAHA)
- Terminal panes show a scroll thumb you can drag. (#428, thanks @msly)
- Programming ligatures, off by default: set font_ligatures to true in settings. (#244, thanks @ruilopesm)
- Mods and agents can scroll a terminal's history with terminal.scroll, and keys.json can bind a command with arguments. (#455, thanks @sQVe)
- dsh-tui agents have their own icon and start from the new agent menu. (#335, thanks @tsonglew)

### Fixed
- Programs start at the size of their pane, so the first screen of an agent isn't drawn at the wrong width.
- On Windows, Nerd Font icons show again.
- On Windows, links with an = in them open in the browser.
- On Windows, agents and the Files panel work on remote Windows machines.
- On Windows without a GPU, Herdr uses far less CPU. (#424, thanks @kiote)
- On Windows, OneDrive folders and paths with curly quotes open in Files. (#354, thanks @chanyang721)
- Ctrl+[, Ctrl+I, Ctrl+M, Ctrl+_ and Ctrl+- reach programs as they do in other terminals.
- Cmd+C reaches the program when nothing is selected. (#319, thanks @sllrs)
- The agents list no longer breaks with "This view could not be re-rendered" on busy setups. (#485, thanks @mike-north)
- Open worktree no longer breaks in repos with many worktrees. (#486, thanks @martin-ro)
- Switching back to the tab from a home page gives the terminal the keyboard again. (#484, thanks @ngotchac)
- Cmd+1 to 9 follow the order of spaces in the sidebar.
- The pane focus ring shows only where the keyboard really is.
- Shortcut keys work right after start, even with no space open.
- The shortcuts overlay closes with the same key, and Ctrl+? opens it on Linux.
- Wide fallback symbols like 🕹 fit their cell instead of covering the next one. (#468)
- Braille dots are spaced evenly. (#351, thanks @leoscricca)
- On Linux, no light flash when Herdr starts on a dark desktop. (#225, thanks @claytonfaria)
- On Wayland with several seats, the mouse and keyboard work. (#123)
- Tabs you're not looking at resize with the window. (#340, thanks @imakil195)
- Mods see when the window loses and gets focus. (#350, thanks @ngotchac)
- The font picker no longer crashes on some fonts. (#316, thanks @ruilopesm)
- The command palette scrolls smoothly. (#348, thanks @patrick-xin)
- Add machine lists hosts from Include files in ~/.ssh/config. (#328, thanks @ashrodan)
- Selected text in mod text views stays readable.

## [0.1.12] - 2026-11-02
<!-- spotlight macos -->

### New
- **On macOS, your agents now run fully apart from the app.** Close Herdr, quit it, update it: your agents keep running. Agents already running pick this up the next time they start.
- On macOS, the system may ask once if **herdr-core** can access a folder like Documents. That's Herdr; click Allow.
- On macOS, Settings > Keyboard chooses what Option does: Alt, typing characters like á and €, or left or right Option as Alt.
- A machine that was rebuilt or replaced shows "rebuilt · Connect" in the sidebar: one click connects to the new one.
- Seen and pinned agents are shared between Herdr windows and the phone app.
- Mods can take the keyboard, so moving focus can land on them. (#283, thanks @Osc100)
- PiG agents have their own icon. (#299, thanks @balcsida)
- Add machine takes a port, like `can@server:2222`.

### Fixed
- On Linux, color emoji show in color instead of blank (Fedora's emoji font).
- Emoji like ✍️ and ❤️ take two cells and draw in color. (#287, thanks @occultsound)
- On macOS, programs in Herdr terminals can ask for the microphone, camera and to control other apps. (#137, thanks @shivanandasai-altir; #252)
- Agents on another machine find the commands their shell setup puts on PATH. (#262, thanks @tajchert)
- New spaces open on the machine you're looking at.
- Horizontal scrolling reaches programs like vim and less.
- Clicks work in Textual apps.
- btop's braille graphs draw without gaps.
- Nerd Font icons use your terminal font.
- Rounded corners and dashed lines in boxes draw like Ghostty. (#255, thanks @occultsound)
- Herdr uses less CPU with many busy agents.
- A big project no longer makes the folder watcher burn a CPU core. (#263, #257)
- Mod pictures and icons update when their file is saved.
- Moving focus back into a split returns to the pane you came from. (#304, thanks @sundarshahi)
- Unnamed tabs show what their agent is doing in the agents list. (#281, thanks @sundarshahi)
- A new tab with no space open starts a space. (#303, thanks @sundarshahi)
- Files marks the files inside a new folder, and opens folder symlinks. (#309, thanks @Nagell; #301, thanks @azaeldrm)
- Lists in mods follow the zoom. (#296, thanks @Calonca)
- The + menu shows your agents right away. (#251, thanks @shellscape)
- Grok shows its own icon. (#293, thanks @Zynoo71)
- A malformed command can't close the tab you're on. (#297, thanks @chanyang721)
- On Linux, Ctrl+Insert and Shift+Insert copy and paste in new installs; add them to your keys.json to get them on an existing one. (#258, thanks @dr-moreira)
- In full screen on macOS, the sidebar header lines up. (#261, thanks @runkids)
- On Windows, file names in Korean, Chinese and other languages show and open in Files. (#236, thanks @loonslo)
- On Windows, Esc then Ctrl+C reach the program as two keys. (#162, thanks @JJLiebig)
- In Git Bash on Windows, the installer points to the PowerShell one. (#238, thanks @sundarshahi)

## [0.1.11] - 2026-10-31

### Fixed
- The window no longer freezes or spikes the CPU for seconds at a time while mods run.
- Programs get the new colors right away when you change the theme or switch light and dark. (#122, thanks @geoqiao)
- On macOS, Vietnamese input methods like OpenKey, DauKey and Gõ Nhanh type in terminals. (#230, thanks @emizuki)
- Links a program breaks across lines open with Cmd+click. (thanks @pdeveltere)
- Editing the theme you're using repaints the window. (thanks @shawnyeager)
- Mod tooltips show in embedded windows. (thanks @ruilopesm)
- Opening the palette or a popup again closes it instead of stacking another. (#151, thanks @ruttybob)
- The status bar shows your real palette key. (#150, thanks @ruttybob)
- The Go-to popup keeps the selected row in view. (#152, thanks @ruttybob)
- No empty strip under the agents list in a wide sidebar. (thanks @kaofelix)
- A failed update check no longer says "Up to date". (#186, thanks @weichieh0204)

## [0.1.10] - 2026-10-30

### Fixed
- Images that Claude Code, yazi and other programs draw with kitty placeholders show up instead of rows of boxes. (#110)
- Images are the right size and sharp on Retina and other HiDPI screens. (#70, thanks @wpdmitry)
- Hover effects work in Claude Code and other programs that track the mouse.
- A drag that starts in another pane no longer reaches nvim or tmux, and a drag inside one keeps working when you let go outside it.
- Dragging a selection past the top or bottom of a terminal scrolls it.
- Closing a tab or space no longer brings its terminals back as unnamed tabs for a moment. (#108)
- The + menu starts agents with 1 to 9 while it's open, and shows your own shortcuts. (#102, #133, thanks @notHuman9504)
- Add a machine lists every host in your SSH config and shows the install prompt on top. (#95)
- Your own alert sounds play, and sound changes apply without a restart.
- A layout block that shows the focused agent stays in your layout when that agent ends.
- The Files panel keeps your open folders and preview when you switch spaces. (#86, thanks @ruilopesm)
- Dragging a space in the sidebar shows where it will land. (#114, thanks @takahashi-seiryu)
- Long agent titles cut off before the pin and the time. (#127, thanks @rashim2104)
- The + above Spaces lines up with the sidebar button. (#121, thanks @weskor)
- On macOS, a slow mouse wheel scrolls terminals. (#80, thanks @juanibiapina)
- On macOS, Cmd+V pastes copied files and screenshots into agents. (#105, thanks @WesleyBLDC)
- On macOS, Cmd+Shift+[ and ] switch tabs, and other Shift+punctuation shortcuts work.
- On macOS, Option types [ ] { } on ABC-QWERTZ and ABC-AZERTY.
- On macOS, Vietnamese Telex and other input methods compose. (#93)
- On macOS, keys typed with Fn held, like Fn+Esc for a backtick, reach terminals.
- On macOS, agents started from the + menu load your login setup, like Homebrew's PATH.
- On Windows, Ctrl+V pastes text, like Windows Terminal.
- On Windows, the Files panel opens folders with spaces or parentheses in their path. (#130)
- On Windows, the window buttons line up and stay crisp at every display scale.
- On Linux, Chinese typed through fcitx or ibus on X11 comes out right. (#97)
- On Linux, accent keys no longer type a stray character first. (#87, thanks @ruilopesm)
- On Linux, right-clicking a tab no longer opens the window manager's menu too. (#79, thanks @dev-gvs)
- `terminal.open` with a command starts in the folder you give it.
- `herdr-app check` no longer crashes on mods with scrolling lists or layout animations.

## [0.1.9] - 2026-10-30

### Fixed
- On macOS, updates keep Herdr's Apple signature again, so macOS stops forgetting the permissions you gave Herdr.
- Herdr no longer uses CPU in the background when the Changes or Files panel is open in a git repo.
- Mods use less CPU while they wait for work.

## [0.1.8] - 2026-10-30

### New
- **Option works as Alt on macOS.** Claude Code's Option shortcuts work, automatically on US keyboards. Change it with `option_as_alt` in settings.json.
- **Programs can copy to your clipboard,** also from other machines. Pi's or Claude Code's own mouse selection lands on your clipboard.
- **Your own commands in the + menu.** Entries in programs.json show up, shell functions included.

### Fixed
- Accent keys work on macOS and with ibus on Linux, and Caps Lock types capitals on macOS.
- @, [ and friends type on Slovenian, German and other Mac layouts in every program.
- Terminal colors show exactly as programs set them, so powerline prompts look right.
- Double-click selects a word, triple-click a line.
- Agents start from the + menu under fish, and one that fails at launch says why.
- On macOS, the window buttons stay clear of a narrow sidebar and the tabs.
- You can type a commit message in the Changes panel.
- Spaces named with emoji or accents work everywhere.
- The font list in Settings scrolls on its own.
- A downloaded update installs at the next start, even after a crash.

## [0.1.7] - 2026-10-29

### Fixed
- Herdr no longer freezes when a terminal shows an older Nerd Font icon it has no picture for, like some powerlevel10k battery icons. It draws them as text instead.

## [0.1.6] - 2026-10-29

### New
- **Coming from herdr?** The welcome says what carries over and gives you one line for your agent to bring your keybinds and settings across. Open it again with Show the welcome again in the command palette.
- **Updates at a glance.** Settings → Updates shows the app and the core on one row each, with What's new a click away.
- **herdr-core updates with Herdr.** After Herdr updates, its core moves to the latest version too. Your terminals keep running.
- **Screenshots in feedback.** Drop images straight onto the feedback form.

### Fixed
- Paste and copy in a peek go to the terminal you're peeking at, not the agent behind it.
- Scroll back through thousands of lines instead of a few hundred.
- Mod data, like topics and colors, can't get lost if Herdr closes in the middle of saving.
- Commands with an argument they don't know say so instead of acting on the current terminal.
- On Windows, file links at the end of a sentence open the right file.

## [0.1.5] - 2026-10-27
<!-- spotlight -->

### New
- **Drag panes where you want them.** Hover the top of a pane and grab the dots. Drop it on another pane to swap them, or near an edge to put it beside. A highlight shows where it lands.
  ![Dragging a pane beside another](https://media.herdr.dev/0.1.5/pane-drag.webp)
- **Ctrl-click a terminal to peek at it.** When an agent mentions another terminal, like t2, Ctrl-click (Cmd on macOS) its address to see it over your tab. Go to jumps there.
  ![Peeking at a terminal an agent mentioned](https://media.herdr.dev/0.1.5/peek.webp)
- **Agents can see the window.** `herdr-app shot` saves a picture of Herdr as it looks right now, so an agent building a mod can check its work. `herdr-app --skill` and `hc --skill` teach an agent the rest.
- **What changed, after every update.** Release notes like these, in Settings → Updates, including versions you skipped.

### Fixed
- nvim and other full-screen programs redraw right after you resize their pane.
- On Windows, AltGr and accent keys type the right characters, and Shift+Enter adds a new line in Claude Code.
- On Windows, new terminals start in PowerShell 7 when you have it, and Herdr follows their folder.
- On macOS, Herdr keeps the permissions you gave it across updates.
- Short menus open next to the pointer instead of near the top of the window.
- Removing a worktree asks once, then removes it.
- Mods can fetch from the web, know their size, and clean up when they close.

## [0.1.4] - 2026-10-23
<!-- spotlight -->

### New
- **See the agents that need you first.** Pick Priority beside the Agents title: agents waiting on you, then the ones that just finished, then the ones still working. Grouped by space is still there.
- **Pin the ones you're watching.** Hover an agent and click the pin. Pinned agents stay on top in both views until they end.
- **Fold what you don't need.** Click a space or section header to fold it; the header still shows how many agents are inside.

### Fixed
- Temporary agent sandboxes stay out of your spaces and machine lists.
- The agents list keeps its place when you scroll.
- An agent you're in moves to its new section right away.
- A pane closes when its terminal finishes instead of showing “has finished”.
- On macOS, the red close button hides Herdr instead of leaving it without a window.
- Mods reload cleanly when you save them, and tell you when a save didn't load.
