# AGENTS.md

## beta.2 架構（`app/`）

v0.1.0-beta.2 以 [herdr-app](https://github.com/herdrdev/herdr-app)（Rust＋GPUI＋libghostty＋QuickJS mods）為基底，用 `git subtree` 放在 `app/`。v0.1.0-beta.1 以前的 Tauri 2＋React 版（`src-tauri/`、`src/`）已從 repo 移除，原始碼留在 git 歷史：最後一版在 tag `v0.1.2`，beta.1 當時的樣子在 `v0.1.0-beta.1`。它不是設計依據。

- 架構決策（ADR）：`docs/beta2/architecture.md`。lane 範圍、目錄所有權、共用檔規則與流程：`docs/beta2/lanes.md`。各功能的設計與限制：`docs/beta2/<lane>.md`（shell、git、db、ssh、files、settings、release、perf、herdr-compat）。研究資料：`docs/beta2/research/`。
- `app/` 是獨立的 Cargo workspace，有自己的 `Cargo.lock` 與 target（`app/target`）。版本 `0.1.0-beta.2`，app 與所有 `yuzora-*` crate 共用。Cargo package 與執行檔維持上游名稱 `herdr-app`，打包後才叫 `Yuzora.app`／`yuzora`。
- **三層**：herdr 殼（上游 `app/src`、上游 mods 與 frame）→ Yuzora Rust 原生層（`app/crates/yuzora-*`，各提供 herdr-shell `HostModule`：async 函式與原生元件，JS 以 `import … from "yuzora:<name>"` 使用）→ Yuzora JS mods（`app/defaults/mods/yuzora-*`，組合側欄模式與 tool pane，使用者可 `mod.clone` 後修改）。
- herdr-core（`hc`）執行終端機與 machines，app 只畫畫面；遠端 Space 的 Git、Files 等走 `hc exec --on <machine>`（`yuzora_core::remote`）。
- 對上游檔只做最少改動，並以 `// yuzora:`（lane 用 `// yuzora(L<n>):`）註記。能新增檔案就不改上游檔。測試也一樣：Yuzora 的測試放自己的檔，再掛進上游的測試模組（例如 `app/src/window/yuzora_*_tests.rs` 由 `window.rs` 的 `include!` 帶入）；加在上游測試檔裡，每次同步都會和上游新增的測試衝突。
- 上游同步：`app/scripts/yuzora/sync-pull <上游 tag>`（`git subtree pull --squash` 加上每次發版固定衝突的解法），merge commit 之後跑 `app/scripts/yuzora/sync-check`。L0 PR 與上游同步 PR 必須用 merge commit 合併，否則會弄丟 subtree metadata。
- `app/AGENTS.md` 是上游給 herdr-app 開發者的指南（建置、測試、隔離執行），在 `app/` 內工作時一併遵守；它的 commit 規則（例如不加 AI co-author）只適用於向上游貢獻。`app/defaults/AGENTS.md` 是寫進使用者 app home、給使用者 agent 讀的操作指南。

### 目錄地圖

| 路徑 | 內容 |
| --- | --- |
| `app/src/` | herdr-app 殼（上游）。`app/src/yuzora/mod.rs` 是 Yuzora 唯一整合點：品牌常數、外連開關、掛上所有 `yuzora:*` HostModule；同目錄另有 lane glue（`shell.rs`、`herdr_compat.rs`、`release/` 更新通道與 manifest 驗證） |
| `app/crates/yuzora-core/` | 共用層：app home、`hc exec --on` 遠端執行、keyring、i18n、Yuzora 設定、mod 探索、design tokens、beta.1 資料遷移框架（`migrate`） |
| `app/crates/yuzora-{shell,git,db,ssh,files,settings,perf}/` | 各 lane 的原生層；各自提供 `host_module()`（JS `import … from "yuzora:<name>"`） |
| `app/crates/yuzora-chat/` | 聊天 layout（`app/defaults/layouts/yuzora-chat.json`，mods `yuzora-chat`、`yuzora-chat-pane`）的 sidecar：讀 agent 的 session，由 app 執行檔以 `--yuzora-chatd` 啟動（`app/src/main.rs`），不是 HostModule；Windows 不啟動。上游改動只有 `terminal.send_text`（聊天把打的字放回 agent 的輸入框）：`app/src/terminal.rs`、`app/src/window.rs`、`app/src/commands.rs` 與 `app/defaults/AGENTS.md` 各一處，標 `yuzora(chat)` |
| `app/defaults/mods/yuzora-*` | Yuzora 的 JS mods（側欄模式、模式列、狀態列、tool panes、設定頁）；i18n 在各 mod 的 `i18n/en.json`（介面只有英文） |
| `app/defaults/layouts/yuzora.json` | 新安裝的預設 layout（248px 側欄＋5 模式 stack＋右側 tab 區與狀態列） |
| `app/defaults/themes/yuzora-{dark,light}.json`、`app/defaults/yuzora/tokens.json` | 深淺兩套 theme 色名與 theme 沒有的設計 tokens（`light` 區塊是淺色覆寫值） |
| `app/vendor/` | 上游 vendored crates、ghostty submodule、Yuzora 的 russh／russh-sftp／tiberius patches |
| `app/scripts/yuzora/` | `check-mods`（在複本上跑 `herdr-app check`）、`bundle-macos`（本機包成 `Yuzora.app`）、`package`／`mac-dmg`（發布用安裝檔）、`manifest.ts`（更新 manifest）、`sync-pull`／`sync-resolve.ts`（上游同步與固定衝突的解法）、`sync-check`（上游同步檢查）、`sync-watch`（上游有沒有 `app/` 還沒有的 release，給 `upstream-watch.yml` 用）、`formal`（Kani proofs 與 TLA+ models，給 `formal.yml` 用）、`proofs/`（Kani proofs 的獨立 workspace，以 `#[path]` 引入 yuzora crate 的純函式檔） |
| `app/distribution/yuzora/` | 各平台打包範本：macOS `Info.plist`、Windows NSIS（`yuzora.nsi`）、Linux `install` 與桌面檔 |
| `site/`、`tests/`、`.github/workflows/site.yml` | 官網（GitHub Pages）、它的 lint、測試與部署；`tests/changelog.test.js` 守兩份根目錄 CHANGELOG 的對應；`tests/database/` 是 app 資料庫測試的容器設定 |
| `.github/workflows/app-ci.yml`、`app-package.yml` | app 的 CI（base 為 `beta2/integration` 的 PR，Linux＋macOS，另有一個只跑 console 視窗測試的 Windows job）與四平台打包檢查（不建 tag、不發布） |
| `.github/workflows/formal.yml`、`docs/beta2/research/tla/` | Kani proofs 與 TLA+ models 的 CI（`app/scripts/yuzora/formal`），固定狀態名稱 `Formal (kani · tla)`；model 是旁邊有 `.cfg` 的 `.tla` |
| `.github/workflows/upstream-watch.yml` | 每天檢查 herdr-app 有沒有 `app/` 還沒同步的 release；有就試跑 `sync-pull`，開一張列出衝突檔案的 issue。不 push、不開 PR、不讀 secret |

### 建置與測試

```bash
export PATH="$HOME/.local/zig-0.16.0:$PATH"   # ghostty 需要 Zig 0.16.0
git submodule update --init app/vendor/ghostty
cd app
cargo test --locked                # app、ghostty-sys 與全部 yuzora-* crate
cargo test --locked -p yuzora-git  # 單一 crate
scripts/yuzora/check-mods          # 每個 yuzora-* mod 的 herdr-app check
bun test scripts/yuzora/           # 打包與 manifest 腳本
scripts/yuzora/package             # release build 並打包到 dist/（YUZORA_PACKAGE_BIN=<binary> 只檢查打包）
```

- Rust 1.95 以上（上游 CI 用 1.95.0）。在 worktree／lane 建置前，先依下方「Rust 建置目錄重用」設定 `CARGO_TARGET_DIR`。
- 不要直接對 `app/defaults/mods/` 執行 `herdr-app check`：它會寫入 `gpui-kit.d.ts`、`jsconfig.json`，`build.rs` 會把它們打包進 app。
- `app/Cargo.lock` 有變動就要重產 `app/THIRD-PARTY-NOTICES`（cargo-about 0.9.3，`bun scripts/notices.ts`），否則 `tests/notices.rs` 失敗。
- `app/CHANGELOG.md` 第一筆必須是目前版本（`update_notes` 測試），App 會把它當成這一版的「新功能」說明。
- 根目錄的 `CHANGELOG.md`（英文）與 `CHANGELOG.zh-TW.md`（繁體中文）一起改：版本標題、段落與項目要一一對應，未發布的版本英文寫 `Unreleased`、中文寫 `未發布`（`tests/changelog.test.js` 會比對，在根目錄跑 `bun run test`）。GitHub Release 內文由兩份的同版本段落組成，繁體中文在前。
- 實機執行一律用暫存 `YUZORA_APP_HOME` 與隔離的 `HC_SESSION`／`XDG_STATE_HOME`，並先清掉所有 `HERDR_*`、`HC_*` 環境變數，不得碰使用者真實的 Herdr、herdr-core 或 Yuzora 資料。Yuzora 不讀 `HERDR_APP_HOME`。完整指令見 `docs/beta2/lanes.md`。
- 要用 computer-use 或瀏覽器自動化做 GUI 驗收前，先取得使用者明確同意；優先用 `herdr-app status`／`shot`／`check` 留證。

### Lane 段落

各 lane 只改自己的標記區塊（規則見 `docs/beta2/lanes.md`）。

<!-- yuzora:lane:L1:start -->
#### L1 外殼工作區

- 文件：`docs/beta2/shell.md`。mods：`yuzora-sidebar-workspace`、`yuzora-modebar`、`yuzora-statusbar`、`yuzora-shell-tabs`（tab 列＋新增 pane 選單）、`yuzora-shell-pane`（pane 標頭）、`yuzora-new-space`（新增 Space 的資料夾對話框）；crate `yuzora-shell`（`workspace()`、`spaceBadges()`、`hostname()`、`agentBrand()`、`gitStatus()`、`planSpace()`）。
- 側欄模型在 Rust（`app/crates/yuzora-shell/src/workspace.rs`，純函式＋單元測試），mod 只負責畫。改分組、排序或計數先改測試。
- 5 種 agent 狀態形狀是 `yuzora-sidebar-workspace/status/*.svg`，其他 mod 以路徑引用，不要複製；顏色取 `tokens().status.<狀態>.mark`。
- 上游改動只有 `PaneFrame.blocked`（`app/src/layout.rs`、`app/src/window.rs` 各一處）、人執行的 bare `space.new` 改開資料夾對話框（`app/src/window.rs` 的 `run_as`），邏輯都在 `app/src/yuzora/shell.rs`；另有 welcome／whatsnew／feedback 的品牌字樣，都標 `// yuzora(L1):`。
- 實機假 agent：`printf '\033]7501;state=blocked:app=codex\033\\'; exec sleep 100000`（state 可為 working／blocked／done／idle）。
<!-- yuzora:lane:L1:end -->

<!-- yuzora:lane:L2:start -->
#### L2 Git（`yuzora-git`、`yuzora-sidebar-git`、`yuzora-git-*`）

- 設計、A1–A12 完成度與效能數據：`docs/beta2/git.md`。git 只走 CLI（不用 libgit2），一律經 `crates/yuzora-git/src/exec.rs` 的執行器（讀取不拿鎖、寫入拿 repo 鎖、可取消、逾時、遠端走 `hc exec --on`）；不要在 mod 裡用 herdr 的 `exec("git", …)`。
- 路徑一律是字面路徑（`GIT_LITERAL_PATHSPECS=1`）。自動執行的讀取不能讓 repo 自己的設定挑程式來跑：讀取關掉 fsmonitor、簽章檢查用使用者自己的 gpg、blame 不跑 textconv；repo 本地設定若有 filter／ssh／credential 等程式，所有 `yuzora:git` 呼叫（`status` 只回傳提示）都要等使用者信任資料夾（`trust.rs`，在 `repo_fn` 統一檢查，log 的載入與 diff／merge session 的寫入不經過 `repo_fn`，各自檢查；偵測與信任清單在 `yuzora_core::git_trust`，其他 lane 自己跑 git 時也用它）。新增函式一律走 `repo_fn`，新增讀取照這個原則。git 一律經 `Repo::run`／`exec::run_streaming` 啟動，不要自己 spawn：資料夾信任前，那裡會讓每個指令離線（`trust::guard`：空的 `GIT_ALLOW_PROTOCOL`、`GIT_NO_LAZY_FETCH=1`），不會叫起任何 remote helper。會連到 remote 的指令（fetch、pull、push、submodule update）經 `trust::reach`，只開放 git 自己的傳輸方式；它只擋得住 remote helper，filter、ssh 指令這類設定要靠掃描事先問（包括 `.git/modules` 裡未 checkout 的 submodule git dir；哪些是 git dir（資料夾或 gitfile）交給 git 判斷，不要自己用檔名列舉；symlink 先取實際路徑再交給 git，和 git 自己打開 submodule 時的基準一致；kernel 跟不過去的 link 一律當成讀不到），所以信任前 fetch、pull 與每個 push（branch、tag、刪除遠端，一律經 `ops::push_args`）都不遞迴 submodule。partial clone 一開始就等信任（判斷在共用的 `git_trust`）。
- merge pane 的編輯與結果邏輯有 bun 測試：`bun test scripts/yuzora-git-merge.test.ts`（在 `app/` 下執行）。
- 測試不得讀寫真實的 app home：Yuzora 自己的檔案一律經 `settings::own_dir()`（測試時指向暫存目錄）。
- 測試：`cargo test --locked -p yuzora-git`（每個測試在暫存 repo 上跑真的 git）。大型 repo 效能：`YUZORA_GIT_PERF_REPO=<repo> cargo test -p yuzora-git --lib --config 'profile.dev.package.yuzora-git.opt-level=2' -- --ignored --nocapture perf`，只對 clone 出來的複本量。
- mods 的 `v_virtual_list` item renderer 裡不能註冊事件（herdr-shell 會丟例外、清單整個不畫，`check-mods` 抓不到）：用清單的 `on_item_click`／`on_item_secondary_click`。
- 實機時 mods 可以熱更新：app 執行中把 `app/defaults/mods/<mod>` 複製到隔離 app home 的 `mods/<mod>`（換新 binary 重啟時，與內建版本不同的副本會被搬到 `<mod>-edited`，改裝內建版本）；`herdr-app do tab.new` 要用旗標形式（`--mod … --props '{…}'`），單一 JSON 物件會掉 `mod`。
<!-- yuzora:lane:L2:end -->

<!-- yuzora:lane:L3:start -->
#### L3 資料庫

- `app/crates/yuzora-db`（`yuzora:db`）＋ mods `yuzora-sidebar-database`、`yuzora-db-connection`、`yuzora-db-table`、`yuzora-db-query`。設計、API、共用狀態 key 與限制見 `docs/beta2/db.md`。
- 引擎 integration tests 在 `app/crates/yuzora-db/tests/engines.rs`：SQLite 一律跑；PG／MSSQL 需要 `tests/database/docker-compose.yml` 的容器，並設 `YUZORA_DATABASE_TEST_ENGINES=postgres,mssql`（沒設就印 skip 後通過）。效能量測是 `#[ignore]`，用 `--ignored --nocapture` 跑。
- 隔離實機執行加 `YUZORA_DB_SECRETS=memory`，密碼只留在該 process，不碰系統 keychain。
<!-- yuzora:lane:L3:end -->

<!-- yuzora:lane:L4:start -->
#### L4 SSH／SFTP

- crate `app/crates/yuzora-ssh`（`yuzora:ssh`），mods `yuzora-sidebar-ssh`、`yuzora-sftp`、`yuzora-ssh-{prompt,host,known-hosts,herdr}`。設計與 tunnel API：`docs/beta2/ssh.md`。
- 測試：`cargo test --locked -p yuzora-ssh`。整合測試在測試行程內起 russh SSH 伺服器，SFTP 用系統的 OpenSSH `sftp-server`（沒有時 skip），一律用暫存目錄與記憶體憑證庫。
- 絕不寫入使用者的 `~/.ssh`：known_hosts 只寫 `<app home>/yuzora/known_hosts`，`~/.ssh` 唯讀；密碼與密語只在使用者勾選時存進系統鑰匙圈（namespace `ssh`）。
<!-- yuzora:lane:L4:end -->

<!-- yuzora:lane:L5:start -->
#### L5 檔案＋編輯器（`yuzora-files`）

- 設計、API 與待辦：`docs/beta2/files.md`。
- 測試：`cargo test --locked -p yuzora-files`；mods：`scripts/yuzora/check-mods yuzora-sidebar-files yuzora-editor yuzora-markdown yuzora-files-image`。
- `yuzora-editor/doc-pane.js` 與 `yuzora-markdown/doc-pane.js` 必須完全相同（測試守著）：改一份就複製到另一份。
- 上色在 `src/highlight/`：新增語言＝加語法 crate、`Lang` 加一項、`languages.rs` 的 `SPECS` 在同一位置加一列、補測試樣本與偵測案例。其他 crate 要編輯器時用 `yuzora_files::editor::new_code_editor` 與 `code_editor`。
- 執行任何程式（本機或 `hc exec --on`）一律經 `fsops::run`：它帶上 `GIT_NO_LAZY_FETCH=1`、`GIT_ALLOW_PROTOCOL=file`（`fsops::tests::everything_it_runs_runs_offline` 守著）。
- 磁碟 I/O 一律在 worker thread。需要 `Window` 的操作（`set_value`、focus、取代）延後到 foreground task 執行，不要在 host function 裡同步做：host function 執行時 window 正在更新。
- 上游改動只有帶 `yuzora(L5)`、`yuzora(v0.1.0 files-open)`、`yuzora(unsaved)` 的行（SVG 子行程與 vendored gpui-pre、`files.rs`、`window.rs`、`herdr.d.ts`、`macos.rs` 的 Quit、上游 `worktree` mod），每一處與原因列在 `docs/beta2/files.md`〈上游改動〉。上游同步時保留它們，`svg_renderer.rs` 的 `image_href_resolver` 什麼都不載入（SVG 的 `<image>` 不讀路徑、不解任何 data URI）；SVG 的回歸測試在 `yuzora-files` 的 `image::tests::an_svg_*`、`svgs_nested_in_data_*` 與 `tests/svg_child.rs`。
- repo 的 SVG（圖片 pane、Markdown 預覽）一律經 `yuzora_files::svg` 交給子行程點陣化（逾時、記憶體上限、被殺掉），App 本體不解析，也不要交給 GPUI 的 `Image`／`img(path)`；`yuzora-files` 不依賴 usvg／resvg（測試守著）。上限與失敗行為見 `docs/beta2/files.md`「repo 的 SVG」。
<!-- yuzora:lane:L5:end -->

<!-- yuzora:lane:L6:start -->
#### L6 設定＋MOD／Template

- crate `app/crates/yuzora-settings`（`yuzora:settings`）：`templates`（與 hc 0.1.13 對齊的模板解析、檢查、寫入、遠端 sh 腳本）、`launch`（`hc run` 參數與 label）、`mods`（mods／layouts 分類、還原、從資料夾安裝）、`source`／`fetch`（從 GitHub repo 或 herdr.dev 連結安裝：只向 codeload.github.com 下載，在 Rust 解開到暫存資料夾，再走同一份安裝計畫）、`trash`（各平台垃圾桶）。
- mods：`yuzora-settings-general`、`-mods`（設定頁；`-mods` 是「Mods & Templates」，Mods／Layouts／Templates 三個分頁，Templates 在 `templates.js`）與 `-launch`（「從模板啟動」對話框，`place: none`）。
- 上游改動只有這些：帶 `yuzora(L6)` 的行（`app/defaults/frame/settings/main.js` 的那幾行、`app/src/mods/render_tests.rs` 的 `mod settings_library_tests;` 一行，測試在新檔 `render_tests/settings_library_tests.rs`、`app/scripts/settings.test.ts` 的一行），以及 `app/defaults/AGENTS.md:479` 在既有的 `yuzora(L1)` 標記之間把頁名改成「Settings > Mods & Templates > Layouts」（沿用 L1 的標記）；frame 的邏輯在新檔 `frame/settings/yuzora.js`，字串在 `frame/settings/i18n/`。
- 測試：`cargo test --locked -p yuzora-settings`；mods 用 `scripts/yuzora/check-mods yuzora-settings-general yuzora-settings-launch yuzora-settings-mods`；頁面與 frame 由 `app/src/mods/render_tests.rs` 與 `render_tests/settings_library_tests.rs` 守，測試環境沒有任何 Yuzora 設定頁，frame 在 `settingsPages()` 為空時也要照常畫出。
- 測遠端模板腳本時不得碰到真正的垃圾桶：測試的 PATH 只放 cat／mkdir／mv／rm／date／ln。
- 設計與決策：`docs/beta2/settings.md`。
<!-- yuzora:lane:L6:end -->

<!-- yuzora:lane:L7:start -->
#### L7 發布與更新

設計、金鑰與發布步驟：`docs/beta2/release.md`。

- 打包：`app/scripts/yuzora/package [<triple>]` 輸出到 `app/dist/`；`YUZORA_PACKAGE_BIN=<binary>` 可跳過 release build，只檢查打包。macOS 只做 aarch64、ad-hoc 簽章、`Yuzora-macos-aarch64.dmg`（`scripts/yuzora/mac-dmg`）；Windows 是 per-user NSIS（`app/distribution/yuzora/windows/yuzora.nsi`）；Linux 是 tar.gz 加 `install`。
- 名稱：Cargo 的 binary 維持 `herdr-app`，打包後叫 `Yuzora`／`yuzora`，CLI 是 `yuzora`。不要在任何地方安裝名為 `herdr-app` 的東西。
- 更新：`app/src/yuzora/release/`（通道、manifest 簽章驗證、CLI 連結）。beta build（版本帶 `-`）只自動更新到 Stable，不管 `update.channel`（`docs/beta2/release.md` §3）。上游 `app/src/update.rs`、`app/src/main.rs` 只有標了 `// yuzora(L7):` 的接點，其餘照上游。
- manifest：`bun app/scripts/yuzora/manifest.ts yuzora|tauri <dist>`；測試在 `app/` 下 `bun test scripts/yuzora/`。
- **私鑰永遠不進 repo；PR 與打包 workflow 不讀任何 signing secret**。簽章只在發布步驟。不新增、不放寬任何安全例外。
- `.github/workflows/app-package.yml` 只產 artifacts，不建 tag 或 release。
- 本機測完整更新流程：debug build 加 `YUZORA_UPDATE_URL=<仿 GitHub 路徑的測試伺服器>` 與 `YUZORA_UPDATE_TEST_KEY=<一次性公鑰>`（測試金鑰只有 debug build 會讀；`YUZORA_UPDATE_URL` 任何 build 都會讀，但簽章一樣只認信任的金鑰），一律在 lanes.md 的隔離環境下跑。
- beta.1 資料遷移：`yuzora_core::migrate`。beta.1 的資料只讀不寫；各 lane 實作自己的 `Importer`。
- App 內的更新說明有兩份：`app/CHANGELOG.md`（英文）與 `app/CHANGELOG.zh-TW.md`（繁中，只放 Yuzora 的段落）。每筆條目兩份都要加。測試只檢查三項：第一段是目前版本（兩份都是）、中文有的版本英文也要有、同一版本兩份的日期與 spotlight 一致且各標題下的項目數相同；條目文字是否對應要自己核對（`docs/beta2/release.md` §3）。
<!-- yuzora:lane:L7:end -->

<!-- yuzora:lane:L8:start -->
#### L8 效能監控

- 文件：`docs/beta2/perf.md`。mod：`yuzora-perf`（右下角 chip＋popover，指令 `yuzora-perf.toggle`）；crate `yuzora-perf`（`tick()`、`state()`）。
- 沒有自己放 `yuzora-perf` 的 layout，chip 由視窗在畫狀態列時畫在它的右端（`app/src/yuzora/perf_chip.rs`；哪個 block 是狀態列見 `docs/beta2/perf.md`「放置」），沒有狀態列就沒有 chip。chip 不是 layout 的節點：不要把它放進樹，檔案、`.state` 與 `layout()` 都不能出現它。
- 聚合與分類在 `app/crates/yuzora-perf/src/tree.rs`（純函式＋單元測試）。三類加總＝總量是不變式，改分類先改測試。
- herdr-core 的 server 在行程樹裡的位置不固定（由 app 的 `hc connect` 啟動時是 app 的孫行程，否則在 launchd 底下），也可能同時有好幾個。一律用 app 的 `hc server status --json` 取 `pid` 與 `holders` 辨識；只在 app 底下有 `hc` 子行程時才問，因為沒有 core 時 `hc server status` 會自己啟動一個。
- 取樣只在 worker thread。量單次取樣成本：用 app 的隔離環境變數執行 `cargo run --release -p yuzora-perf --example cost -- <app pid>`。
<!-- yuzora:lane:L8:end -->

<!-- yuzora:lane:L9:start -->
#### L9 Herdr 相容與上游同步

- 文件：`docs/beta2/herdr-compat.md`（Yuzora 與官方 Herdr.app 共用 herdr-core 時的盤點、已修項目與 2026-11-03 使用者決定的取捨）。
- 上游同步：照 `docs/beta2/architecture.md`「上游同步流程」跑 `app/scripts/yuzora/sync-pull <tag>`，merge commit 之後跑 `app/scripts/yuzora/sync-check`（`--quick` 不跑 cargo test）。同步 PR 一律 merge commit。
- Yuzora 只讀 `YUZORA_APP_HOME`，不讀 `HERDR_APP_HOME`。上游測試若只設 `HERDR_APP_HOME`，會在真實的 `~/.config/yuzora` 開 app home，要補上 `YUZORA_APP_HOME`（sync-check 會擋）。
- 和 Herdr.app 一起實測：
  - 兩邊用同一組 `env -i`、`HC_SESSION`、XDG 目錄；Herdr.app 另外設 `HERDR_APP_HOME`、`HERDR_TELEMETRY=0`、`HERDR_RELEASES_URL=http://127.0.0.1:9`（擋掉自我更新）。
  - 直接執行 `/Applications/Herdr.app/Contents/MacOS/Herdr`，不要用 `open`（會帶進 `HERDR_*`）。
  - 兩個 app 都會收養對方的終端機；在任一邊關閉收養來的 Space／tab／pane，會在 core 裡結束那個終端機。
- `hc server stop` 在任何 app 開著時，1 秒內就會被它的 `hc connect` 重新啟動（程式全部結束）。只對隔離 session 做。
<!-- yuzora:lane:L9:end -->

## Release platform support

- 從 v0.0.9 起，macOS App 僅支援 Apple Silicon（M 系列）。候選版與正式版使用 `aarch64-apple-darwin`，不得重新加入 Intel／universal App 安裝包或 `darwin-x86_64` updater entry。beta.2 的更新 archive（`yuzora-<version>-macos-aarch64.tar.gz`）與 `yuzora-update.json` 也只有 `macos-aarch64`，不得加入 `macos-x86_64` 或 universal target。
- macOS 固定下載檔名為 `Yuzora-macos-aarch64.dmg`；更新發布流程時須同步核對官網、README、`docs/beta2/release.md` 與 updater metadata。
- 已發布的舊版 Intel／universal artifacts 保持不可變，不重寫舊版 release 或 tag。
- macOS 發布不使用 Apple Developer ID 簽章／公證；Stable 仍須用 release 金鑰簽 `yuzora-update.json`；README 與 release notes 須說明 Gatekeeper 提示。
- beta.2（`app/`）起：
  - Windows 改用 per-user NSIS 安裝程式，固定下載檔名 `Yuzora-windows-x64-setup.exe`，不再出 MSI；Linux 另有 x86_64／aarch64 的 `yuzora-<version>-linux-<arch>.tar.gz`（沒有固定別名）。固定下載別名只上傳到 Stable release，Beta 只有版本化檔名（`docs/beta2/release.md` §6）。
  - Stable 與 Beta 的更新 manifest（`yuzora-update.json`）都必須以 release 金鑰（minisign，key id `742456BCCDC22A24`，與 Tauri updater 同一把）簽章，App 驗不過就不更新；帶 beta.1 升級的 `latest.json` 照樣要 Tauri updater 簽章（beta.2 至 beta.4 與 0.1.0 Stable 都不附 `latest.json`，0.0.x 與 beta.1 的使用者手動下載）。
  - PR 與打包 workflow（`app-package.yml`）不讀任何 signing secret，簽章只在 `app-release.yml` 以 dispatch 啟動的 `sign` job（沒有 push 觸發；dispatch 需要 repository 的 Actions 寫入權限；`yuzora-release` environment 的 required reviewers 是它的人工閘門，金鑰本身是 repository 層級 secret）；私鑰永遠不進 repo。
  - macOS 只做 ad-hoc 簽章（`codesign --sign -`），Windows 沒有 Authenticode；README 與 release notes 須說明 Gatekeeper 與 SmartScreen 提示。

## Rust 建置目錄重用

repo 的 Cargo 建置都在 `app/` 底下：`app/` workspace，以及 `app/scripts/yuzora/verify-manifest`、`app/scripts/yuzora/proofs` 這兩個自成 workspace 的小工具。`app/.cargo/config.toml` 把在 `app/` 底下啟動的建置都放到 `app/target`。

一份完整的 target 從數 GB 到上百 GB 都有可能。過去每條 lane、每輪實驗都各開一個 `CARGO_TARGET_DIR`，曾經累積超過 450 GB，把磁碟塞滿。

- 主 checkout（`yuzora/`）使用 `app/target`，不另外設定 `CARGO_TARGET_DIR`。
- 不在主 checkout 的建置，包括 `../.yuzora-lanes/<lane>` worktree、`.claude/worktrees/` 底下的 session worktree、`output/` 底下的原始碼快照，一律重用固定的 slot。不得以 lane 或 experiment 名稱建立新的 target：

  ```bash
  LANES="$(dirname "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")")/.yuzora-lanes"
  export CARGO_TARGET_DIR="$LANES/_targets/slot-1-app"   # workspace 的所有 crate 共用這個 slot，不再依 crate 分 slot
  ```

- slot 平時只有 `slot-1`、`slot-2` 兩組。cargo 會對 target 目錄上鎖，出現 `Blocking waiting for file lock on build directory` 代表這個 slot 正在使用中，請改用 `slot-2`。兩組都在使用中就等待，不要建立 `slot-3` 或 lane 專屬的 target。
- **beta.2 並行期間暫准 `slot-1`～`slot-4`**，分配見 `docs/beta2/lanes.md` 總覽表（L1＋L5 → `slot-1`、L2＋L3 → `slot-2`、L4＋L6＋L10 → `slot-3`、L7 → `slot-4`，L8 擇未上鎖者）。遇到鎖就等待，不要再建新的 slot。beta.2 結束後回到兩組。
- 不同 worktree 共用同一個 slot 時，第三方依賴可以直接重用，只有 yuzora 自己的 crate 會重新編譯。slot 裡的執行檔會被下一個使用者覆寫，量測或交付需要的 binary 請先複製出去。
- 效能或評估迴圈不要每一輪都把整份 repo 複製到 `output/`，請改用 lane worktree 或 patch。必要的快照在量測完成後刪除，只保留報告與數據。
- 開始 Rust build 前，如果 `df -h` 顯示可用空間低於 50 GB，先停下來向使用者回報，不要自行刪除其他 lane 或實驗的資料。

## Agent skills

### Issue tracker

工作項目與 PRD 追蹤於 GitHub `NakiriYuuzu/Yuzora` Issues。見 `docs/agents/issue-tracker.md`。

### Triage labels

使用五個 canonical triage roles：`needs-triage`、`needs-info`、`ready-for-agent`、`ready-for-human`、`wontfix`。見 `docs/agents/triage-labels.md`。

### Domain docs

本 repo 採 single-context domain layout，以 `.yuuzu/CONTEXT.html` 與 `.yuuzu/adr/` 為權威來源。見 `docs/agents/domain.md`。beta.2 的架構決策以 `docs/beta2/architecture.md` 為準。
