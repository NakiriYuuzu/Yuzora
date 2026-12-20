<div align="center">

<img src="app/assets/icons/yuzora.png" width="112" alt="Yuzora 圖示" />

# Yuzora

**讓 agent 開發，直接運轉在 herdr-core。**

<samp>以 herdr-app 打造、給 CLI coding agents 的原生工作區</samp>

<br />

[![App CI](https://img.shields.io/github/actions/workflow/status/NakiriYuuzu/Yuzora/app-ci.yml?branch=main&style=flat-square&label=app&labelColor=1b1a17)](https://github.com/NakiriYuuzu/Yuzora/actions/workflows/app-ci.yml)
[![Version](https://img.shields.io/github/v/release/NakiriYuuzu/Yuzora?style=flat-square&label=version&color=86b81f&labelColor=1b1a17)](https://github.com/NakiriYuuzu/Yuzora/releases/latest)
![Platform](https://img.shields.io/badge/platform-macOS%20·%20Windows%20·%20Linux%20%28experimental%29-57534b?style=flat-square&labelColor=1b1a17)

<samp><a href="README.md">English</a> · 繁體中文 · <a href="https://github.yuuzu.net/Yuzora/">官方網站</a></samp>

</div>

<br />

> **v0.1.0 是新 Yuzora 的第一個正式版。** Yuzora 改以 [herdr-app](https://github.com/herdrdev/herdr-app)
> （Rust · GPUI · libghostty · QuickJS mods）為基底，成為原生 App，程式在 [`app/`](app/)。
> v0.1.0-beta.1 以前的版本是 Tauri App，原始碼在 v0.1.2 之後從 repo 移除，留在 git 歷史（tag `v0.1.2`）。
> 架構見 [docs/beta2/architecture.md](docs/beta2/architecture.md)。

Yuzora 讓 CLI coding agents（Claude Code、Codex、Pi，以及其他 herdr 認得的 agent）跑在 herdr-core 的終端機裡，
關掉視窗也會繼續執行；Git、檔案、資料庫與 SSH／SFTP 就在旁邊，同一個視窗裡。

<p align="center">
  <img src="docs/readme/workspace-zh.png" width="880" alt="Yuzora beta.2：側欄列出三個 Space 與各自的 agent，同一個 tab 裡分割出 agent 終端機、Git diff 與資料表" />
</p>

<sub>這張截圖是 beta.2 的，待重拍：beta.4 起左側是 Herdr 原生的 Spaces 與 agents 清單（頂端為「Herdr」），Files、Git、Database、SSH 模式在右側。</sub>

## 功能

- **Spaces 與 agents。** 一個 Space 是這台電腦上的資料夾，或是經 SSH 連到的 herdr machine 上的資料夾。左側
  （Herdr 原生的 Spaces 與 agents 清單）依機器分組、把 worktree 排在所屬 repo 下，並顯示每個 agent 的狀態，需要你處理的排在最前面。
- **混合分割。**新增 pane 選單（指令 `yuzora-shell-tabs.new-pane`）把工具 pane（Git、編輯器、資料庫、SFTP⋯）、終端機或 agent 放在目前 pane 的右側或
  下方，都在同一個 tab 裡。
- **[聊天與終端機並排](docs/beta2/chat.md)。** 在 Settings › Mods & Templates › Layouts 選 `yuzora-chat`。
  每個執行 Claude Code、Antigravity、Codex 或 pi 的 pane 都能獨立切換 Chat 與 Terminal，同一個 tab 也能左右並排。
  可在原本的對話中加入附件、選模型和思考強度，點圖放大，並查看 Markdown、Mermaid 圖、工具呼叫和權限請求。
  在 Codex 輸入 `$` 可選技能。工具調用時展開執行中的項目，完成後預設只展開最後一筆。支援本機與遠端 Space，可用操作依執行中的 CLI 而定。
- **Git** 以 IntelliJ IDEA Community 為基準，採 staging area 模式：右側 dock 處理變更與 commit，diff pane 可以逐塊、逐行
  暫存，另有提交紀錄與分支圖、分支、push、三方合併、互動式 rebase 與 annotate。repo 自己的 Git 設定會執行程式的
  資料夾，要先信任才會動作。
- **檔案與編輯器。** 帶 Git 標記的檔案樹、檔名與內容搜尋、tree-sitter 上色的程式碼編輯器、Markdown 預覽，以及圖片
  與 SVG 檢視（repo 的 SVG 在獨立的行程裡畫，有時間與記憶體上限）。0.1.0 起，遠端機器上的檔案可以編輯並存檔。不提供 language
  server（LSP）。
- **資料庫**：PostgreSQL、SQL Server、SQLite。schema 樹、可在單一交易內寫回修改的資料表格、資料表結構與 SQL pane。
- **SSH／SFTP**：主機來自 `~/.ssh/config`、Yuzora 自建主機與 herdr machines；以指紋確認主機金鑰；SFTP 雙欄傳輸可以
  續傳。
- **設定、mods 與模板。** Yuzora 自己的介面就是 herdr mods，可以複製後修改；Mods & Templates 頁在顯示信任警告後，
  也能從資料夾或 GitHub、herdr.dev 的連結安裝別人的 mod。herdr-core 的 agent 模板可以在設定裡編輯與啟動。
- 介面只有英文（本 README 與 changelog 另有繁體中文版），深色與淺色主題，預設跟隨系統。
- **不收集任何資料。** 遙測已關閉，意見回饋改開 GitHub Issue。安裝好的正式版會向本 repo 的 GitHub Releases 檢查
  Yuzora 更新，並向 `releases.herdr.dev` 檢查 herdr-core 的版本。從連結安裝的 mod 一律從 GitHub 下載，不會從
  herdr.dev 下載。

<p align="center">
  <img src="docs/beta2/evidence/l2-diff.png" width="436" alt="Yuzora 的 Git 模式：側欄列出已暫存與未暫存的變更和 commit 區，右側是並排 diff pane，可以暫存或捨棄單一 hunk" />
  <img src="docs/beta2/evidence/l2-log.png" width="436" alt="Yuzora 的 Git 提交紀錄 pane：依分支、作者、日期、路徑與訊息篩選，commit 旁有分支圖與分支、tag 標籤" />
</p>

<p align="center">
  <img src="docs/readme/files-zh.png" width="880" alt="Yuzora 的檔案模式：側欄是帶 Git 標記的 repo 檔案樹，agent 終端機旁分割出程式碼編輯器與 Markdown 預覽" />
</p>

新 App 不包含 Tauri 版的 Browser、Companion 與 AgentZone。

## 下載與安裝

請從 [GitHub Releases](https://github.com/NakiriYuuzu/Yuzora/releases) 或官方網站下載 v0.1.11。0.1.0 到 0.1.10 會自己更新到它，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新：請先完全關閉 Yuzora，再下載安裝程式直接覆蓋安裝，並閱讀[版本紀錄](CHANGELOG.zh-TW.md)裡給 Windows 的說明。

| 平台 | 檔案 | 安裝位置 |
|:--|:--|:--|
| **macOS**，僅支援 Apple Silicon（M 系列） | `Yuzora_<version>_aarch64.dmg`：把 Yuzora 拖進「應用程式」 | `/Applications/Yuzora.app`；App 會建立 `~/.local/bin/yuzora` |
| **Windows** x64 | `Yuzora_<version>_x64-setup.exe`，不需要系統管理員權限 | `%LOCALAPPDATA%\Programs\Yuzora`，並把 `yuzora` 加進 PATH |
| **Linux** x86_64／aarch64，實驗性 | `yuzora-<version>-linux-<arch>.tar.gz`，解開後執行 `yuzora/install` | `~/.local/share/yuzora` 與 `~/.local/bin/yuzora` |

正式版另外提供固定檔名，永遠指向最新的正式版：`releases/latest/download/Yuzora-macos-aarch64.dmg`
與 `releases/latest/download/Yuzora-windows-x64-setup.exe`。Tauri 版最後一個正式版 v0.0.19 留在它自己的 release 頁面。

- **macOS 沒有 Apple Developer ID 簽章，也沒有公證**（只有 ad-hoc 簽章）。第一次開啟會被 Gatekeeper 擋下：到
  「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。
  只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- **Windows 沒有 Authenticode 簽章。** SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- **Windows 與 Linux 大多只通過 CI。** 0.1.9 的聊天在實體 Windows 電腦上用 Claude Code 與 Antigravity 檢查過，0.1.10 的草稿、圖片與 `/config` 修改也由作者在那裡用 Claude Code 與 pi 檢查過，其他功能沒有在那裡檢查。沒有人在實體 Linux 機器上試過 0.1.11。Linux 是實驗性的。
- **herdr-core。** 終端機與 agent 由 herdr-core（`hc`）執行，需要 0.1.11 以上。還沒安裝時，第一次開啟的畫面會提供
  「幫我安裝」，使用 herdr-core 官方的安裝程式。
- 從 v0.0.9 起，macOS App 僅支援 Apple Silicon；Intel Mac 仍可當遠端主機。

更新、從 beta.1 升級與 `yuzora` 指令：見 [L7 · 發布與更新](#l7--發布與更新)。版本紀錄：[CHANGELOG.zh-TW.md](CHANGELOG.zh-TW.md)。

## 從原始碼建置

beta.2 App 需要 Rust 1.95 以上、[Zig 0.16.0](https://ziglang.org/download/)（ghostty 用）與 ghostty submodule：

```bash
git submodule update --init app/vendor/ghostty
cd app
cargo build                    # target/debug/herdr-app
cargo test --locked            # App、ghostty-sys 與全部 yuzora-* crate
scripts/yuzora/check-mods      # 對每個 Yuzora mod 執行 herdr-app check
scripts/yuzora/package         # release build，並在 dist/ 產生這個平台的安裝檔
```

- `app/` 是獨立的 Cargo workspace，有自己的 `Cargo.lock` 與 target（`app/target`）。Cargo package 與執行檔沿用上游的
  名稱 `herdr-app`，打包後才叫 Yuzora 與 `yuzora`。
- 從原始碼建置的版本不會檢查更新，只有安裝好的正式 build 會。
- 不要讓開發中的 build 讀寫你自己的資料：給它暫存的 app home 與 core session（`YUZORA_APP_HOME`、`HC_SESSION`，見
  [docs/beta2/lanes.md](docs/beta2/lanes.md)）。macOS 上可用 `scripts/yuzora/bundle-macos <dir>` 包成 `Yuzora.app`。

官方網站（`site/`）與兩份 CHANGELOG 的測試在 repo 根目錄：

```bash
bun install
bun run lint         # 官網腳本的 eslint
bun run site:seo     # site/en/ 與 site/sitemap.xml
bun run test         # bun test
```

## Repo 結構

| 路徑 | 內容 |
|:--|:--|
| [`app/`](app/) | **beta.2 App**：以 `git subtree` 引入的 herdr-app，獨立的 Cargo workspace |
| `app/src/yuzora/` | Yuzora 在 App 裡唯一的整合點：品牌、開關、`yuzora:*` 模組、更新 |
| `app/crates/yuzora-*` | Yuzora 的原生層：`yuzora-core` 與各功能一個 crate（shell、git、db、ssh、files、settings、perf） |
| `app/defaults/mods/yuzora-*` | Yuzora 的 mods：dock 的模式、工具 pane、模式列、狀態列 |
| `app/defaults/layouts/yuzora.json`、`themes/yuzora-{dark,light}.json`、`yuzora/tokens.json` | 預設 layout、主題與設計 tokens |
| `app/scripts/yuzora/`、`app/distribution/yuzora/` | 打包、更新 manifest、上游同步檢查 |
| [`docs/beta2/`](docs/beta2/) | 架構、lanes、各功能的設計文件與實機截圖 |
| `site/` | 官方網站（GitHub Pages，從 `main` 部署） |

## 功能細節

beta.2 分成多條 lane 並行開發，每條 lane 擁有自己的目錄與下面的一節。範圍與規則見
[docs/beta2/lanes.md](docs/beta2/lanes.md)。

### L1 · 外殼與工作區

左側是 Herdr 原生的（`workspace-chrome`、`spaces`、`agents`）；右側 dock 放 Files、Git、Database、SSH 四個模式：`panel` 旁 40px 的模式列（帶各模式徽章），沒有 panel 的 layout 改用抽屜（設定 › Mods & Templates › Layouts 可對每個 layout 選 Auto／Drawer／Off；`cmd-alt-b`／`ctrl-alt-b` 開關）。另有 tab 列、pane 標頭（agent 需要回覆時轉為
琥珀色）與狀態列；新增 pane 選單（指令 `yuzora-shell-tabs.new-pane`）可把工具 pane、終端機與 agent 混合分割進同一個 tab。新增 Space 時先選資料夾；遠端機器改成輸入路徑，並在那台機器上確認。`yuzora:shell`
（`app/crates/yuzora-shell`）提供工作區模型、Space 徽章與簡單的 Git 摘要。細節見
[docs/beta2/shell.md](docs/beta2/shell.md)。

### L2 · Git

以 JetBrains IntelliJ IDEA Community 為基準、採 staging area 模式的 Git：右側 Git 模式（變更、暫存、commit、push）、
可逐塊與逐行暫存的 diff pane、提交紀錄與分支圖、分支 popup、push 對話框、三方合併、互動式 rebase、annotate，以及
repo pane（stash、tag、remote、worktree、submodule、patch）。所有 git 工作都在 Rust（`app/crates/yuzora-git`，
`yuzora:git` 模組）執行，不在 UI 執行緒。設計與 IntelliJ 對照清單見 [docs/beta2/git.md](docs/beta2/git.md)。

### L3 · 資料庫

右側「資料庫」模式支援 PostgreSQL、SQL Server、SQLite：儲存的連線（密碼存在系統鑰匙圈）、資料庫切換與 schema
樹；資料表 pane 有資料（虛擬捲動表格、排序、複製、編輯儲存格並在單一交易內寫回）、結構（欄位、索引、外鍵、DDL）
與 SQL 分頁；SQL pane 可執行多個結果集、取消與查看歷史紀錄。經 SSH tunnel 連線尚未接上。原生層是
`app/crates/yuzora-db`（`yuzora:db`），設計與限制見 [docs/beta2/db.md](docs/beta2/db.md)。

### L4 · SSH／SFTP

右側 SSH／SFTP 模式列出 `~/.ssh/config`、Yuzora 自建主機與 herdr machines，並顯示連線狀態與延遲。主機的快速動作：
開啟 SFTP（本機 ↔ 主機雙欄，傳輸佇列可以續傳，並保留權限與時間）、在那台主機開終端機、HERDR Session
（`hc machine add`）與已知主機。新的主機金鑰以指紋確認，金鑰變更時會警告；Yuzora 只把主機金鑰寫進自己的檔案，
`~/.ssh` 只讀不寫。遠端檔案可以用本機的文字編輯器開啟，每次存檔都會自動上傳。`yuzora_ssh::tunnel` 可經由主機轉送
本機埠，之後給資料庫模式使用。細節見 [docs/beta2/ssh.md](docs/beta2/ssh.md)。

### L5 · 檔案與編輯器

- 右側**檔案**模式：以樹狀顯示目前 pane 所在的 repo，帶 Git 標記（M／A／D／U／?）；新增檔案與資料夾、重新命名、刪除到
  垃圾桶、複製路徑、在 Finder 中顯示；檔名模糊搜尋與內容搜尋（有安裝 ripgrep 就用它，否則用內建搜尋）。
- **編輯器** pane：43 種語言的 tree-sitter 上色，存檔時檢查衝突（⌘S），尋找與取代（⌘F／⌘H）。磁碟上的變更會即時跟上，
  有 agent 在改同一個檔案時會顯示。
- **Markdown** pane：GFM 預覽，跟著編輯器即時更新，可以切換原始碼與預覽。另有圖片與 SVG 檢視。
- beta.2 起可以瀏覽其他機器（遠端 Space）上的檔案。0.1.0 起可以編輯並存檔，也可以新增檔案、新增資料夾與重新命名。存檔需要兩邊的 herdr-core 都是 0.1.19 以上。0.1.3 起也能刪除到垃圾桶。

細節見 [docs/beta2/files.md](docs/beta2/files.md)。

### L6 · 設定、mods 與模板

設定改從 Yuzora 自己的頁面開啟。Herdr 的設定畫面多了「Yuzora」分組，列出每個在 `mod.json` 宣告
`"yuzora": {"settings": …}` 的 mod；隱私與更新頁改為說明 Yuzora 的做法（不收集也不傳送任何資料）。L6 的頁面：

- **一般**（`yuzora-settings-general`）：外觀（主題、字型、字級、縮放）、終端機
  剪貼簿寫入、啟動時開啟的右側 dock 模式（dock 套用後才會出現）。
- **Mods & Templates**（`yuzora-settings-mods`）：一頁三個分頁。
  - **Mods** 與 **Layouts**：內建、已修改、複製與個人的 mods 與 layouts，以及它們的錯誤。可以複製、在資料夾中顯示、
    檢查、切換或還原 layout，或在顯示信任警告後安裝：從資料夾，或從連結（`owner/repo`、GitHub 網址，或 herdr.dev/mods、
    herdr.dev/layouts 頁面；一律從 GitHub 下載，信任前會先顯示來源網址與 commit）。改過的內建 mod 會在下次啟動時移到
    `<名稱>-edited`，並換回內建版本。
  - **Templates**：各台機器上的 herdr-core agent 模板。可以列出、以表單編輯 frontmatter、以文字編輯 body（存檔前
    檢查）、移到垃圾桶，或啟動到指定的 Space 與 tab（`yuzora-settings-launch`：帶 `herdr.space`／`herdr.tab` label 的
    `hc run`）。

原生層是 `app/crates/yuzora-settings`（`yuzora:settings`），設計與決策見 [docs/beta2/settings.md](docs/beta2/settings.md)。

### L7 · 發布與更新

[下載與安裝](#下載與安裝)裡的安裝檔由 `app/scripts/yuzora/package` 產生，`.github/workflows/app-package.yml` 會在
四個平台上檢查。

- **更新。** 安裝好的 Yuzora 每小時檢查一次本 repo 的 GitHub Releases，把新版下載到自己旁邊，重新啟動時換上。更新
  清單必須以 release 金鑰簽章，每個檔案也必須符合它的 SHA-256，否則什麼都不會安裝。beta build 只會更新到正式版
  （0.1.0 以後），不會更新到其他 beta，beta 請手動下載；正式 build 走 stable 通道，要連 Pre-release 一起收，在
  `~/.config/yuzora/yuzora/settings.json` 寫 `"update": {"channel": "beta"}`。
- **從 0.0.x 或 0.1.0-beta.1 升級。** 請自行下載安裝 0.1.11（見[下載與安裝](#下載與安裝)）：舊版 App 的更新不會提供它。
  舊版 App 的資料留在原處；連線與設定不會搬過來，要重新設定。Windows 的安裝程式
  會詢問是否移除舊的全機安裝。
- **命令列程式叫 `yuzora`**（指令和 `herdr-app` 相同：`yuzora status`、`yuzora do …`）。Yuzora 不會在 PATH 放
  `herdr-app`，官方 Herdr 的 CLI 不受影響。

設計、金鑰與發布步驟見 [docs/beta2/release.md](docs/beta2/release.md)。

### L8 · 資源用量

收合右側邊欄後，最下方仍顯示這台電腦上 Yuzora 的 CPU 和記憶體用量與走勢。點開可對照最近 30 次取樣，點一下圖條固定讀值。下方可分別查看 App、herdr-core（含終端機和
agents）與 App 啟動的工具。沒有右側欄時會使用可用的狀態列。`yuzora:perf`（`app/crates/yuzora-perf`）在視窗位於前景時，於 worker
執行緒每 2 秒取樣一次。SSH 遠端 Space 不計入。細節見 [docs/beta2/perf.md](docs/beta2/perf.md)。

### L9 · 和 Herdr 一起使用

Yuzora 與官方 Herdr App 可以同時使用同一個 herdr-core（預設 session）。兩邊各自保留自己的 Spaces、tabs 與 layout；
終端機屬於 herdr-core，兩個 App 都看得到。請注意：

- **關閉 Space、tab 或 pane 會結束其中的終端機，不論是哪個 App 開的。** 兩個 App 都會把對方的終端機收進自己的
  Space。在 Yuzora 關掉其中一個，Herdr 那邊的終端機也會結束，反過來也一樣。要關掉 Herdr 開的工作，請在 Herdr 關。
- **只要任一個 App 開著，herdr-core 就會重新啟動。** 執行 `hc server stop` 後，開著的 App 約一秒內就會重新啟動 core，
  終端機裡的程式全部結束（保留的終端機會換成新的 shell）。要真的停止 core，先關掉兩個 App。
- **不會匯入 Herdr 的設定與 mods。** 要搬一個 mod，把它的資料夾從 Herdr 的 `mods/` 複製到 Yuzora 的 `mods/`：預設是
  `~/.config/herdr-app/mods/` 與 `~/.config/yuzora/mods/`，設了 `XDG_CONFIG_HOME` 時在它底下，設了 `HERDR_APP_HOME`、
  `YUZORA_APP_HOME` 時則在它們指定的資料夾。也可以在「設定 › Mods & Templates › Install from folder…」選那個 mod 的資料夾（不會覆寫已有的
  mod）。`keys.json` 與 themes 也能這樣複製；不要複製 `installed.json`。Yuzora 自己的 `yuzora-*` mods 在 Herdr 無法
  載入。
- **machines 與 agent 模板是共用的。** 兩個 App 用的是 herdr-core 的機器清單與模板資料夾
  （`~/.config/herdr-core/templates/`；Windows 是 `%APPDATA%\herdr-core\templates`；設了 `XDG_CONFIG_HOME` 時是
  `$XDG_CONFIG_HOME/herdr-core/templates/`）。在 Yuzora 新增、改名或移除機器，或在設定裡編輯模板，Herdr 那邊也會跟著
  變。
- **core 在背後被換掉時。** herdr-core 重新啟動後若變成 Yuzora 不能用的版本（例如 Herdr 把它換成新一代），Yuzora 不會
  接上，並一直顯示原因；點一下會開啟「設定 › 更新」。core 恢復後會自動重新連線。

細節與背後的決策見 [docs/beta2/herdr-compat.md](docs/beta2/herdr-compat.md)。

## 授權

beta.2 App 以 [herdr-app](https://github.com/herdrdev/herdr-app)（Apache-2.0）為基礎；授權與第三方聲明見
[`app/LICENSE`](app/LICENSE) 與 [`app/THIRD-PARTY-NOTICES`](app/THIRD-PARTY-NOTICES)。

<br />

---

<div align="center">

**以 herdr-core 為核心的 ADE。**

<samp>夕空下的 agent development environment</samp>

<sub>

[原始碼](https://github.com/NakiriYuuzu/Yuzora) · [回報問題](https://github.com/NakiriYuuzu/Yuzora/issues) · [所有版本](https://github.com/NakiriYuuzu/Yuzora/releases) · [官方網站](https://github.yuuzu.net/Yuzora/)

</sub>

</div>
