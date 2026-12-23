# Yuzora 更新說明

<!-- yuzora(L7): CHANGELOG.md 裡 Yuzora 每一筆的繁體中文版，版本、### New／### Fixed 標題與項目數都要一樣（App 依標題判斷 Fixed）。這裡沒有的版本，App 會改顯示 CHANGELOG.md 的英文。 -->
## [0.1.12] - 2026-12-23

### New
- **各 agent 的提問都能在聊天裡回答。** pi 擴充功能的提問現在也有卡片。卡片把完整的問題和選項分開顯示，複選、多頁和自行填寫的回答都支援 Claude Code、Codex、Antigravity 和 pi。
- **模型和思考強度在同一個面板。** 點模型名稱就能一起選。按鈕顯示 agent 確認過的結果，在 agent 自己的清單裡選的也會同步。
- **agent 的其他畫面。** Codex 的 `/config` 這類畫面會顯示在聊天裡，附上按鍵和文字欄位。聊天不認得的畫面會原樣顯示，並提供 **Open the terminal**。
- **完整顯示授權請求。** 授權卡片列出整個請求和 agent 提供的全部選項。有一部分無法顯示時，會停用允許執行的選項。輸入框空白時，Enter 只會送出你用方向鍵移到的選項，新的卡片在半秒內也不接受回答。

### Fixed
- **寫好的文字不會遺失，也不會送出兩次。** agent 還沒讀到的訊息和沒收下的回答都會回到輸入框。agent 反應較慢時，聊天會先確認，再把文字還給你。
- **每個 Codex pane 只顯示自己的對話，** 同一資料夾有兩個 Codex 時也一樣。還不能確定是哪個對話時，pane 會保持空白。
- **長問題和長清單。** 問題裡的段落和編號清單不會再變成選項，超出可用高度的清單可以捲動。
- **agent 結束時會在聊天裡說明。** 對話會保留，並提供回到終端機的按鈕。

## [0.1.11] - 2026-12-21

### New
- **Chat 和 Terminal 並排使用。** 在聊天版面中，每個 pane 都能獨立切換。輸入框可以附檔、捲動選擇模型與調整思考強度。點圖片能放大，在 Codex 輸入 `$` 可選技能。
- **跟著工具進度閱讀。** 執行中的工具會展開，完成後只展開最後一筆結果，回覆開始時收合整組。點開後可查看各次調用的內容。
- **隨時查看 CPU 和記憶體。** 右側邊欄收合後，底部仍顯示兩項讀值和走勢。點開能對照歷次取樣，也能查看用量最高的行程。

### Fixed
- **Claude Code 和 Antigravity 的上下文用量會自動更新。** 有可用資料時直接顯示剩餘比例，點圓環仍能手動查詢。帳號額度會分開處理。
- **各 pane 保留自己的對話。** 切換 pane、回答問題或重新開啟聊天時，草稿、授權與回覆都對應原來的終端機。

## [0.1.10] - 2026-12-11

### New
- **聊天只重畫有變動的部分。** agent 工作時 CPU 用量約為原本的三分之一，對話串不再閃爍，回覆會從開頭逐詞出現。比對話串還高的回覆會停在開頭，膠囊按鈕會帶你看之後的內容。
- **聊天裡的草稿與圖片。** 使用 Claude Code 與 pi 時，切換時你打的字會在聊天與 agent 的輸入框之間搬移，在聊天貼上的圖片也會交給 agent。

### Fixed
- **閒置的聊天保持原位。** 不再每 30 秒重新連線、讓對話串變空白並跳回底部，收起來的聊天也不再搶走終端機的鍵盤。
- **Windows 上的 `/config`** 會以面板顯示在聊天裡，新啟動的 pi 也會顯示自己的對話，不再顯示同一個資料夾裡另一個 pi 的。

## [0.1.9] - 2026-12-09

### New
- **在聊天裡輸入。** 輸入框是空的時候，上下鍵可以叫回送過的訊息。Esc 會停止 agent，agent 工作中也能送出。沒有輸入內容時，1 到 9 回答 agent 的問題。⌘⇧J（Ctrl+Shift+J）切換到終端機。
- **閱讀聊天。** 膠囊按鈕會帶你回到底部，有新內容時也會標示。右鍵可以複製一列，展開的工具呼叫會顯示完整指令與輸出。沒有內容可顯示時，畫面會說明原因：服務沒在執行、agent 還沒寫出 session，或 agent 已經結束。

### Fixed
- **Windows 上的聊天。** 不再停在「Starting the chat service…」，從終端機 shell 啟動的 Claude Code、Codex 與 Antigravity 也找得到。Antigravity 的聊天在 Windows 上不再是空的。
- **Windows 上的 mod 又讀得到位元組。** 對 `Uint8Array` 呼叫 `Buffer.from`、`toString` 與 `Buffer.concat` 都讀不到任何位元組。

## [0.1.8] - 2026-12-09

### Fixed
- **Windows 上的聊天。** 聊天 layout 可以在 Windows 上使用，herdr-core 在 Windows 本機或 WSL 裡都可以，也不會開出主控台視窗。herdr-core 在 Windows 本機執行時，Antigravity 的聊天會是空的。
- **另一台機器上的 agent 也能聊天。** 另一台機器的 Space 裡，agent 的 pane 也有 Chat | Terminal 切換，聊天讀取那台機器上的 agent session，`/` 指令與 `@` 檔案也是那台機器的。那台機器需要有 `sh`，Linux 與 macOS 都有。

## [0.1.7] - 2026-12-09

### New
- **聊天 layout。** 在 Settings › Mods & Templates › Layouts 選 `yuzora-chat`。Antigravity、Claude Code、Codex 或 pi 的 pane 標頭會多一個 Chat | Terminal 切換：聊天畫面把 agent 自己的 session 顯示成對話，包含 Markdown、程式碼與 Mermaid 圖、工具呼叫，以及輸入框。只適用於這台電腦上的 agent，Windows 尚未支援。
- **聊天畫面會顯示 agent 正在工作。** 送出訊息後，下方會顯示 Thinking，工具執行時顯示 Working，直到回覆出現。長回覆送進來時、切換 tab 時，以及輸入框變高時，對話串都會停在原位。
- **跟上 Herdr 0.1.21。** 在 Settings › Updates 選擇 Yuzora 的更新方式：Automatic、Notify only 或 Off。在 Herdr 的 layout 與聊天 layout 裡，tab 放不下時會顯示隱藏的 tab 數量，取代捲軸。macOS 上，終端機或 mod 快速重繪時，捲動與打字不再卡住。在忙碌的全螢幕程式裡，滑鼠滾輪與觸控板捲動保持順暢。

## [0.1.6] - 2026-12-09

### Removed
- **ACP 畫面已移除。** agent pane 的標頭不再有 ACP 按鈕。這個畫面會在 TUI 旁邊另外啟動一個 agent 的 session，所以從來看不到你在 TUI 裡進行的對話。標頭回到 0.1.4 的樣子。如果你改過內建的 `yuzora-acp` mod，你的那份會留在 app home 而且無法載入：請把 app home 的 `mods` 資料夾裡的 `yuzora-acp` 刪掉。

## [0.1.5] - 2026-12-08

### New
- **agent pane 的 ACP 畫面。** 在這台電腦上的 Space 裡執行 Claude Code、Codex、Gemini 或 OpenCode 的 pane，標頭的分割、放大、關閉旁邊多了一個 ACP 按鈕。按下去，pane 會切換成這個 agent 的 ACP（Agent Client Protocol）session，由 Yuzora 來畫：串流進來的回覆與思考、每一次工具呼叫與它的 diff、計畫，以及附帶選項的權限詢問。在下方的輸入框打字，按 Enter 送出。標頭的按鈕可以切回 TUI，TUI 一直在執行；ACP session 會留著，下次切換時接著用。關閉 ACP pane 會結束它的 session。這個畫面透過你的登入 shell，在 pane 的資料夾啟動 agent 的 ACP adapter：Claude Code 是 `npx -y @agentclientprotocol/claude-agent-acp`，Codex 是 `npx -y @zed-industries/codex-acp`，另外兩個是 `gemini --acp` 與 `opencode acp`。
- **Files：快速開啟與搜尋變快了。** 快速開啟的比對、資料夾列表與檔案內容搜尋改用多個執行緒。在一台 M 系列 Mac 上、有 60,000 個檔案的資料夾裡，比對輸入的名稱從 17 到 36 ms 降到 1.6 到 2.6 ms，列出資料夾從 640 ms 降到 180 ms，沒有 ripgrep 時的內容搜尋從 8.7 秒降到 2.3 秒。結果與排列順序都和以前相同。
- **跟上 Herdr 0.1.20。** Herdr 自己的 layout（`main`，在 Settings › Mods & Templates › Layouts）換成 Herdr 的新外觀：tab、標頭與程式是同一個平面，顏色跟著執行中的程式。它沒有狀態列，所以不會顯示效能 chip。Settings › Look 裡的 Pane gaps、Sidebar button、Space marks 與 Helpers 只對那個 layout 有效。Yuzora 的 layout 沒有改變。Kitty 圖片會照它的位置偏移與堆疊順序顯示。在 `settings.json` 把 `terminal_rtl` 設成 `true`，希伯來文與阿拉伯文就會以正確的順序顯示。在 Windows 上，終端機可以在 WSL 裡執行：在 Settings › Machines 選一個 distro，再重新啟動 Yuzora。新的 `app.restart` 指令會重新啟動 Yuzora，並和結束時一樣先詢問未儲存的檔案。設定檔存不進去時，Setup 仍然會使用你選的 herdr-core。What's new 的標題改成 Yuzora。給 layout 與 mod 作者：layout 可以在 Settings › Look 宣告自己的選項、使用圓角與 pane 外框，也可以嵌入單純的 Files 或 Changes。mod 可以讀取終端機的列、選取精確的範圍、送出按鍵，也能知道 agent 的狀態何時改變。Herdr 0.1.19 與 0.1.20 沒有新增預設按鍵，改過 `keys.json` 的人不用補任何東西。

### Fixed
- Settings › Mods & Templates 會為你改過的內建 mod 提供 Reset。以前那一列只會說下次啟動時會還原。
- Windows 上的 Settings › Mods & Templates：安裝含有 `nul.old` 這類名稱（裝置名稱、句點、任意文字）layout 的套件，不會再卡住。layout 名稱的第一個句點會改成連字號。
- 在其他機器上，以名為 `-` 的資料夾新增 Space，會開啟那個資料夾。以前會開啟你前一個所在的資料夾。
- Git：在你還沒信任的資料夾，repo 設定裡沒有值的 `protocol.allow` 不允許任何傳輸方式，和 git 的讀法一樣。以前 Yuzora 會略過這一行，允許 file、git、http、https 與 ssh。
- 資料庫：透過 socket 資料夾（以 `/` 開頭的 host）連線的 PostgreSQL，已存的密碼只會送到完全相同的資料夾。以前 `/s` 與 `/S` 會被當成同一個 host。
- SSH：`known_hosts` 會當成樣式來讀的名稱（含有 `*`、`?` 或 `,`，或以 `!`、`|` 開頭），Yuzora 不會替它信任主機金鑰。以前信任名為 `*` 的主機，等於替所有主機信任了那把金鑰。
- 看起來像佔位符的名稱，在訊息裡會照原樣顯示。以前 rebase 到名為 `{name}` 的 branch 時，訊息會變成「Rebase 'main' onto 'main'」。
- Settings › Mods & Templates 會列出其他機器上的所有模板，不論內容裡有什麼。以前含有 0x1e 位元組的模板會讓清單在那裡中斷；在 Debian 或 Ubuntu 上，有一個讀不到的模板就會讓整份清單顯示成被截斷。隱藏的模板（`.name.md`）在那裡和在本機一樣會列出來，標示成 hc 不會執行的模板。
- 工作區側欄：摺疊一個 worktree 列不會再連帶摺疊另一列。
- Git：名稱以換行開頭的變更檔案，在 commit 的檔案清單裡會保留原本的名稱。

## [0.1.4] - 2026-11-26

### New
- **替 pane 取名。** 在終端機上按右鍵選 Rename，或在命令面板執行 Rename pane，就能替目前的 pane 取名。Yuzora 的 pane 標頭會顯示這個名稱，取代原本顯示的程式或工具。
- **多 29 種語言有語法顏色。** 編輯器、Markdown 的程式碼區塊與 Git 的 diff 現在會替 C#、XML、C、C++、Java、Kotlin、Swift、Ruby、PHP、Lua、Zig、Scala、Dart、Elixir、PowerShell、Dockerfile、Makefile、INI、Properties、Diff、Svelte、Nix、Protobuf、CMake、R、Erlang、Clojure、Perl 與 Batch 上色，總共 43 種語言。`Default.aspx.cs`、`Site.Master.cs` 這類檔案會當成 C#，`.config`、`.csproj`、`.resx`、`.xaml` 會當成 XML。`.aspx`、`.ascx`、`.master`、`.cshtml` 與 `.razor` 以 HTML 上色：標籤、屬性與字串有顏色，`<% %>` 與 `@{ }` 裡的伺服器程式碼沒有。
- **跟上 Herdr 0.1.18。** Shift+點擊可以延伸終端機裡的選取範圍。`pane.resize` 用鍵盤調整 pane 的大小，`agent.select` 依 agent 在清單中的位置跳到它。兩者都沒有預設按鍵，請自己加進 `keys.json`。在 `settings.json` 寫 `font_weight_bold` 可以設定終端機粗體字的字重。Cmd+點擊（Windows 與 Linux 是 Ctrl+點擊）可以開啟帶行號範圍或 `#L` 錨點的檔案連結，也能開啟 Cursor 與 VS Code 的遠端連結。toast 會顯示完整的訊息。Remove worktree 會告訴你 worktree 已被鎖定，並在刪除資料夾之前先停止這個 Space 裡的程式。名稱以 emoji 開頭的 Space，在 Spaces 清單與 Go to space or tab 裡會顯示完整的 emoji。tab 列、pane 標頭與狀態列的徽章仍然顯示名稱的第一個字母。名稱含有句點、冒號或 emoji 的 mod 或 layout 不會再讓 Yuzora 當掉。在 WSL 上，按滑鼠中鍵又能貼上剪貼簿的內容了。agent 會讀你寫在 `~/.config/yuzora/AGENTS.local.md` 的筆記，Yuzora 絕不寫入這個檔案。如果你在 Settings › General 打開了 Herdr 的 Files 與 Changes 面板，它們在大型 repo 裡用的 CPU 少很多，切換 Space 時也跟得上，程式碼也改用你的終端機字級顯示。給 layout 與 mod 作者：layout 的 `link_handlers` 讓 mod 接手終端機裡的 Cmd+點擊，pane 外框的 `veil` 會讓你不在的 pane 變淡，mod 也可以在命令面板加入項目，並用 `pickFiles` 開啟系統的檔案選擇器。Herdr 0.1.17 與 0.1.18 沒有新增預設按鍵，改過 `keys.json` 的人不用補任何東西。

### Fixed
- Files：在沒有 `sh` 的 Windows 機器上的遠端 Space，側欄可以列出資料夾、依名稱找檔案，並以唯讀方式開啟檔案與圖片。它透過 Windows PowerShell 讀取那台機器。以前側欄在那裡連一個資料夾都列不出來。

## [0.1.3] - 2026-11-18

### New
- **丟掉未儲存的變更之前，Yuzora 會先問你。** 檔案有未儲存的變更時，關閉它所在的 pane、tab 或 Space、關閉視窗、結束 App，或重新啟動套用已下載的更新之前，Yuzora 都會先開一個對話框，讓你選 Save、Don't Save 或 Cancel。Enter 是 Save，Esc 是 Cancel。檔案存不了的時候，對話框不會關，原因寫在檔名下方。同一個檔案開在兩個 pane 時，關掉其中一個不會詢問。Space 還在詢問時，Remove worktree 不會刪除任何東西：先回答對話框，再到 Remove worktree 按一次 Enter。
- **Files 側欄可以複製、貼上與再製。** 在檔案或資料夾上按右鍵，選 Copy、Paste 或 Duplicate。Paste 會把複本放進你按右鍵的資料夾，或放在你按右鍵的檔案旁邊；Duplicate 則放在原本的項目旁邊。名稱已經被用掉時，`notes.txt` 的複本會依序取名為 `notes copy.txt`、`notes copy 2.txt`，不會蓋掉任何東西。複本要完整做好才會出現，複製失敗也不會留下任何東西。連結複製後仍然是連結。在 macOS 上，複本會保留 Finder 標籤、其他延伸屬性與隔離標記。Copy 的內容只記在 Yuzora 裡，不會放到系統剪貼簿，而且 Paste 只能貼在複製來源的那台機器上。
- **遠端 Space 也能 Move to Trash。** 在其他機器上，Yuzora 會用那台機器的 `gio trash` 或 `trash` 指令；兩個都沒有時，就把檔案搬進你在那台機器上家目錄的垃圾桶（`~/.local/share/Trash`），並附上檔案管理員還原時需要的資訊。它絕不會直接刪除檔案。
- **可以從連結安裝 mod 與 layout。** Settings › Mods & Templates 的 Install from link… 接受 `owner/repo`、GitHub 網址，或 herdr.dev/mods、herdr.dev/layouts 的頁面。GitHub 網址可以指定分支、tag 或 commit 與資料夾（`…/tree/<ref>/<資料夾>`）。檔案一律從 GitHub 下載，不會從 herdr.dev 下載，下載後會先列出 repo、分支、資料夾與 commit。在你按下「I trust it: install」之前，什麼都不會安裝。
- Mods 與 Templates 合併成一個設定頁「Mods & Templates」，分成 Mods、Layouts、Templates 三個分頁。原本開啟 Templates 頁的指令（例如 `app.settings {"section": "templates"}`）現在會開到 Templates 分頁。執行 `tab.new --mod yuzora-settings-templates` 的腳本要改成 `--mod yuzora-settings-mods --props '{"tab":"templates"}'`。如果你改過舊的 Templates 頁，你的版本會保留下來，成為你自己的一頁，上述指令也會開到它。
- **每個有狀態列的 layout 都有 CPU 與記憶體 chip。** 它在 `main` 狀態列、`win98` 工作列，以及你自己 layout 狀態列的最右端。沒有狀態列的 layout（例如 `terminals`）不顯示。不會寫入你的 layout 檔。
- **跟上 Herdr 0.1.16。** macOS 的選單列多了 File、Edit、View、Window 與 Help 選單，Cmd+M 把視窗縮到最小，Cmd+A 全選終端機裡的文字。Settings 可以調整終端機的字重、行高、字元寬度與捲動速度。在 `settings.json` 寫 `"copy_on_select": false` 可以關掉選取即複製。放大（zoom）一個 pane 時，鍵盤輸入也會跟著到那個 pane。反覆編輯 mod 不會再讓所有 mod 壞掉。pane 放大時也能用 pane 導覽鍵，放大會跟著你到下一個 pane。macOS 上按滑鼠中鍵不再貼上；Linux 上會貼上你最後選取的文字。用套件管理工具安裝的 herdr-core 不再由 App 更新，有新版時 Settings 會告訴你。如果你在 macOS 上改過 `keys.json`，請自己加上 `"cmd-m": "window.minimize"` 與 `"cmd-a": "terminal.select_all"`。

### Fixed
- Files：檔案在磁碟上被刪除時，它的 pane 會提供 Save it again。Yuzora 看到檔案被刪除之後，如果檔案又被放回原處，Save it again 不會再蓋掉它，而是和其他在磁碟上改過的檔案一樣，當成已變更處理。

## [0.1.2] - 2026-11-13

### New
- **Git diff 的程式碼照編輯器的規則上色。** 並排與合併檢視、深色與淺色主題都適用。切換主題時，開著的 diff 會跟著換色。
- **Git diff 可以逐字元選取文字。** 從任一個字元拖到另一個字元，可以跨行，Copy 複製的就是選取的文字，tab 原樣保留。以前只能整行選取。從行號開始拖曳仍然選取整行。點行號挑行、右鍵選單與整行複製照舊。
- Git diff 並排檢視：只有一側有的行，對面空白的那一半改用該變更的顏色，比變更行淡一階，和 JetBrains IDE 一樣。以前是灰色。
- Git diff：只改空白的地方（例如 tab 換成空格、多一個空格）會在行內標出。Whitespace 設成 Trim 或 Ignore 時，該設定忽略的空白不標。
- 檔案的分頁顯示檔案的圖示，和 Files 側欄給它的圖示相同，不再顯示 Space 的徽章。終端機、agent 與其他工具的分頁維持徽章。
- Git 模式變快。暫存、取消暫存、捨棄與提交在每次寫入 index 之後，不再重新檢查資料夾的 Git 設定。在一台 Mac 上用一個大型 repo 量測：提交連同檢查從約 290 ms 降到約 130 ms，檔案歷史的前幾列從約 440 ms 降到約 130 ms，在 Yuzora 外面改的檔案從約 315 ms 降到約 65 ms 就顯示。

### Fixed
- 使用 Yuzora layout 時，換成 Yuzora 以外的顏色主題，側邊欄旁不再出現洋紅色的線，資源用量 popover 也能正常打開。
- Git：包含 untracked 檔案的 stash 會把它們從工作樹拿走，pop 時再放回來。以前檔案留在原地，pop 因為不能覆寫它們而失敗，stash 也留著。Smart checkout 用的就是這種 stash，所以只要有 untracked 檔案，每次切換分支都會留下一個「yuzora: smart checkout of …」的 stash。stash 的「Keep index」會保留 index。以前它在變更已經 stash 之後才失敗。
- Git：macOS 啟動資料夾監看比較慢的時候，開啟 repo 不再跟著等上好幾秒。
- Git：信任資料夾之前的檢查，現在看得到 index 項目帶有 git 自己不會寫出的 mode 位元的 submodule。這種 index 來自 git 以外，例如解開的壓縮檔。

## [0.1.1] - 2026-11-12

### New
- **Settings › Database 可以設定每個結果保留幾列。** 查詢或讀取資料表時，讀到這個列數就停止。預設是 100,000，可以設成 100 到 5,000,000。下一次查詢或讀取資料表時套用新的值。以前要自己改 `settings.json`。

### Fixed
- Git：從 Git 側欄的分支按鈕打開的分支 popup，會列出動作（Update project、Pull…、Fetch、Push…、New branch… 等）以及分支與 tag。以前只看得到搜尋框。Pull 沒有其他按鈕，所以完全按不到。清單比 popup 長的時候，在 popup 裡捲動。
- Git：在 Git 側欄的 repo 選擇器裡，還沒按方向鍵就按 Enter 時，不再丟掉你釘選的 repo。釘選的 repo 不在清單上時會這樣，可能是它讀不到，或清單在它之前就被截斷。現在選擇器會關閉，釘選保留。
- Git diff：右鍵選單的某一項失敗時（例如複製沒有成功），選單會關閉，並用 toast 說明原因。以前錯誤畫在選單裡的一列，被 popup 的高度切掉。
- 資料庫：pane 的 SQL 分頁還有你執行中的陳述式時，在側欄點另一張資料表會先詢問。可以讓它繼續執行，或停止它並開啟資料表。以前會不問就停止，在 SQL Server 上這會讓它的交易 rollback。
- 更新：更新裝不上時，Settings › Updates 只在那一版還在等待安裝時說明原因。以前下載了更新的版本之後，舊的原因還留在頁面上。啟動時的失敗，會算在之後 Yuzora 第一個找到的待安裝版本上。
- macOS：應用程式選單的名稱是 Yuzora，項目是 Hide Yuzora 與 Quit Yuzora，命令面板是 Quit Yuzora。以前寫的是 Herdr。在命令面板輸入「herdr」仍然找得到這一項。
- 數量是 1 的時候，大部分改用單數：狀態列的「1 pane · 1 Space」與「1 agent」、Git 的「1 change」與「1 commit to push」、Database 的「1 row affected」，以及各個 Git pane 提示裡的「1 file has conflicts.」。
- 999,500 到 999,999 的數量不再寫成 `1000k`。Git 側欄的行數寫 `999k`，Database 側欄的列數寫 `1M`。

## [0.1.0] - 2026-11-12

### New
- **開檔改開在自己的 tab。** 在 Files 點檔案、搜尋結果或剛建立的檔案，會在目前 tab 之後開一個新 tab。已經開著的檔案會直接切過去，重新啟動後還原出來的 tab 也一樣。要像以前一樣分割目前的 tab，請在檔案上按右鍵選 Open to the Side。在 Files 重新命名圖片時，它的 pane 會換成新名稱。
- **在其他機器的 Space 編輯並儲存檔案。** 遠端 Space 的檔案不再一律唯讀。存檔會一次換掉原檔，保留權限與擁有者。開啟之後檔案在那台機器上被改過的話，會顯示衝突，不會蓋掉。存檔需要那台機器有 `sh`，而且兩邊的 herdr-core 都要 0.1.19 以上。超過 8 MiB 的檔案不能在遠端存檔，8 到 16 MiB 的檔案以唯讀開啟。存檔保留不了擁有者或群組的檔案，以及只能透過 ACL 或附屬群組寫入的檔案，也會以唯讀開啟。
- **在其他機器的 Space 新增檔案、新增資料夾與重新命名。** Files 側欄的工具列、右鍵選單與按鍵，在遠端也能新增與重新命名，做法和本機一樣。名稱已被檔案、資料夾或連結佔用時，會以「already exists」拒絕，不會取代任何東西。只改大小寫的重新命名，在不分大小寫的檔案系統上可以成功。新建的檔案與資料夾，權限和那台機器自己用 `touch`、`mkdir` 建立的相同。開著的文件若是被改名的檔案，或在被改名的資料夾底下，會連同未存的修改移到新路徑，下一次存檔就寫到那裡。遠端刪除還不能用。
- **從 Git diff 複製。** 點一列即可選取，Shift＋點另一列可延伸選取。Cmd+C（Windows 與 Linux 是 Ctrl+C）會複製選取的行，內容是檔案原文，保留 tab 與行尾空白，不含行號與 `+`、`-`。並排 diff 的選取屬於你點的那一側。在列上按右鍵可選 Copy、Copy hunk 與 Copy as patch。
- **拖曳選取 diff 的列。** 在一列的文字上按下並拖過其他列即可選取，選取屬於按下的那一側。指標停在列表上緣或下緣附近時，列表會自動捲動。Cmd+C 複製選取的內容。
- **對話框、popup 與 toast 會淡入。** 對話框與 popup 在 120 ms 內淡入並移動 6 px 到定位，toast 則是 160 ms。右側 dock 的選取框會滑到你選的模式，資源用量條會平滑變到新的長度，設定頁的開關會滑動。系統開啟「減少動態效果」時，一律直接出現。在 macOS 與 Windows 上，Yuzora 只在啟動時讀取這個設定。Linux 上這個設定來自 desktop portal，沒有 portal 的 session 一律照常播放動畫。
- **跟上 Herdr 0.1.15。** 終端機的列高和 Ghostty 一樣，同樣大小的視窗放得下更多列。macOS 上可以把檔案和截圖拖進終端機。終端機大量輸出時不再卡住整個視窗。tab 很多時，tab bar 會捲到目前的 tab。Spaces 側欄在大型 repo 裡立刻把 worktree 分組。

### Fixed
- Files：切換 Space 時不再先出現「Loading files…」。看過的資料夾會立刻顯示上次的樹，展開的資料夾與選取都保留，並在背景重新讀取；沒看過的資料夾在 Git 回應之前就先列出檔案。用每次呼叫都多加 100 ms 的模擬遠端機器量測，切回它的 Space 到樹出現的時間，從 927 到 968 ms 降到 130 ms 以內（debug build，畫面約每 60 ms 取樣一次）。
- Files：右鍵的 Rename…、New file…、New folder… 會立刻顯示輸入框，不再出現「This view could not be re-rendered」。新增檔案、新增資料夾、重新命名或移到垃圾桶失敗時，通知會先寫原因，例如「notes.txt already exists」。
- Git：切換專案後，Git 模式在下一個 frame 就跟上。以前每秒才檢查一次，中間還會先出現空白的「Reading the repository…」。看過的 repo 會立刻顯示上次的狀態，在同一個 repo 裡 `cd` 也不會重置清單。在兩個看過的本機專案之間切換，從 153 到 1047 ms（14 次）降為 82 到 101 ms（7 次）（debug build，畫面約每 60 ms 取樣一次）。狀態列的分支也會立刻跟上，不再每 2 秒才更新。
- Git：每個按鈕都只作用在畫出它的那個 repo。每個 repo 各有自己的 commit 訊息、作者與 amend，在一個 repo 打的訊息不會再被提交到另一個 repo。離開時會取消正在詢問的 Discard。按 Yes 時會先重新讀取 Git，變更已不是當初詢問的那一個就什麼都不刪。給 mod 作者：`yuzora:git` 的 `messages()` 不再回傳 `authors`。
- Git：開著多個專案時，Graph 以及 diff、merge、rebase pane 會留在目前的 Space，不再跳回最先開過它們的那個專案。每個 Space 各有自己的一份。更新之後，beta.4 留下的 diff 請求不會再顯示另一個專案的檔案。
- Git：並排 diff 左右各佔一半寬度。拖曳中間的分隔線可以在 15% 到 85% 之間調整，雙擊回到一半。所有 diff 共用這個比例，重新啟動後也保留。長行留在自己那一側，兩側一起橫向捲動，行太寬時底部會出現捲軸。
- Git：並排 diff 在重新讀取後（存檔、stage、commit、fetch 之後）會保留橫向捲動位置。Yuzora 曾經忙到量不完某一長行時，橫向捲動範圍不會再一直過寬。
- Git：已追蹤的檔案在 index 裡的內容讀不出來時（例如必要的 filter 執行失敗，像是沒有安裝 git-lfs），不再被當成新檔案開啟，diff pane 會顯示錯誤。以前對這種檔案按 Discard 全部，會把檔案刪掉。
- Database：資料表的編輯可以存檔了。列讀完就能編輯，不必等總列數，存檔也不再排在總列數後面。Cmd+S（Windows 與 Linux 是 Ctrl+S）可以存檔，儲存格編輯框開著時也可以。存檔卡在連線或別處持有的列鎖時，可以按 Stop 停止，訊息會說明是否可能已經存入。工具列的 Stop 只停自己的語句，不會停掉進行中的存檔。表格會說明為什麼不能編輯，存檔失敗時可以展開看伺服器的完整訊息，窄的 pane 裡 Discard 與 Write back 也不會被切掉。
- Database：SQL Server 上，trigger 回傳列不再讓存檔回滾；伺服器關掉閒置連線後的第一次存檔，會重新連線並完成。含 `geography`、`geometry` 或 `hierarchyid` 欄位的表會顯示錯誤，不再一直載入。PostgreSQL 上，Stop 會送到這條連線所在的伺服器，不再送到按下當時主機名稱指向的位址。輸入法還在組字的文字，在按 Write back 或離開儲存格時不會被存進去。
- Database：SQL Server 的 `datetime`、`smalldatetime` 儲存格，年份在前的日期（例如 `2024-01-06 10:00`、`20240106`）不論登入語言，都照輸入的樣子存入。Yuzora 無法確定怎麼讀的日期，會在送出前拒絕。PostgreSQL 的資料表以 `datestyle = ISO` 與 `extra_float_digits = 3` 讀寫，所以用時區縮寫（例如 `CST`）讀出的 `timestamptz` 寫回時不會再差好幾個小時，以浮點數為主鍵的列也找得到。SQL 分頁維持伺服器自己的設定，和 `psql` 一致。
- Database：清空沒有「空值」的型別（數字、布林、日期與時間、`uuid`、`inet`、`json`）的儲存格，會存成 NULL，而且存檔前儲存格就顯示 NULL。以前 SQL Server 會存成 0 或 1900-01-01，PostgreSQL 多半拒絕。文字儲存格仍存成空字串。
- Database：資料表改用自己的連線讀寫。SQL 分頁裡的 `SET`、暫存表與 `USE` 不再影響資料表的讀取與存檔。在會自己開交易（`IMPLICIT_TRANSACTIONS`）的 SQL Server 上，資料表現在也能存檔。
- Database：已經開著資料表時，在側欄再點另一張表，不再出現「This view could not be re-rendered」，也不會停在「Loading…」。pane 會換成點到的表，有未儲存的編輯時會先詢問。
- Database：資料表 pane 的 SQL 分頁裡，資料表還在讀取時（例如在等 SQL 分頁留下沒提交的交易），按 Run 或 Cmd+Enter 不再毫無反應。Run 會先停掉那個讀取再執行 SQL，所以 COMMIT 只要按一次。自己執行中的語句不會被停掉，SQL 分頁會寫明要先按 Stop。有未存的編輯（包括存檔途中）時會先詢問。
- Database：資料表存檔時，在 Yuzora 送出 COMMIT 之前按 Stop，一定不會存入，即使 app 忙到沒能及時注意到這次 Stop 也一樣。以前會存進去，然後說資料庫可能已經存了。SQL Server 上，另一個連線同時在建立或刪除資料表時，瀏覽資料庫物件或開表不會再因為「deadlocked … Rerun the transaction」（Msg 1205）而失敗，Yuzora 會再讀一次。
- Database：開表時，列不再等表的結構資訊才出現，結構資訊每次開表也只讀一次（以前讀兩次）。在來回 50 ms、連線已經開著的情況下，500 列的表第一批列在 PostgreSQL 是 116 ms、SQL Server 是 67 ms，以前是 341 ms 與 354 ms（debug build，中位數）。沒有延遲的資料庫上感覺不出差別。在主鍵讀回來之前按 Stop，會立刻結束載入，已讀的列保留為唯讀。開表途中欄位被改過的資料表也會以唯讀開啟。
- SSH：修改 Yuzora 自建主機的位址、port、使用者或跳板主機之後，它會成為一台新的主機，Yuzora 會結束到舊位址的連線與它的 tunnel，存著的密碼跟著過去。屬於舊位址的 SFTP pane、傳輸與開啟編輯的檔案會回報沒有這台主機，請從新的主機重新開啟。以前 SFTP 會繼續在舊的伺服器上操作，清單卻顯示新的位址。
- Windows：從開始功能表捷徑啟動的 Yuzora 可以自己更新。以前用這種方式啟動時，更新一定失敗。更新裝不上時，Settings › Updates 會說明原因與該怎麼做，按 Restart 會出現一則通知，點下去就開那一頁。如果你是把 0.1.0 覆蓋安裝在 beta 上，請重新開機一次。beta 啟動的 herdr-core 還握著 Yuzora 的安裝資料夾，會讓第一次自動更新失敗，直到它結束為止。重新開機會結束它，裡面的終端機也會一起結束。不想重新開機的話，可以在 Yuzora 以外的終端機執行 `hc server stop`。它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣。
- 更新：更新提示改寫 `Yuzora <version> is ready`，不再是 `Herdr <version> is ready`。從 beta 更新到 0.1.0 時看到的仍是舊字樣。

## [0.1.0-beta.4] - 2026-11-10

### New
- **右側 dock。** 有側邊 panel 的 layout（main，以及預設的 yuzora）會在 panel 旁多一條 40px 的模式列，放 Files、Git、Database、SSH；沒有 panel 的 layout（terminals、win98、自訂）則在右緣有抽屜，點模式就在 window 裡開啟。切換 Space 時，開著的模式保持不動；換 layout 也不會再讓 Yuzora 的功能消失。
- **左側改用 Herdr 原生的 Spaces 與 Agents。** 預設的 yuzora layout 左側現在是 Herdr 原生的 Spaces 與 Agents 清單（左上角顯示「Herdr」），Files、Git、Database、SSH 移到右側 dock。在 Yuzora 設定的 Space 顏色會顯示在左側清單的頭像上。改過 `yuzora.json` 的使用者會保留舊版並命名為 `yuzora-edited`；沒改過的會自動換成新版。
- **每個 layout 可設定 dock，啟動時也可指定。** 設定 › Mods › Layouts 可讓每個 layout 把右側 dock 設為 Auto、Drawer 或 Off，優先於 layout 檔自己的設定。設定 › General › When Yuzora opens 可指定啟動時 dock 開在 Files、Git、Database 或 SSH，或維持收起。
- **`Cmd+Alt+B`（macOS）／`Ctrl+Alt+B` 開關右側 dock。** 沒改過的 beta.2、beta.3 `keys.json` 會自動更新成新的預設（包含 Herdr 的終端搜尋 Cmd/Ctrl+F）；改過的不會動，請自行加上 `"cmd-alt-b": "yuzora-modebar.toggle"`（或 `ctrl-alt-b`）。
- **同步官方 herdr-app v0.1.14。** herdr-core 連線錯誤會顯示原因並可重試、新增終端搜尋（Cmd/Ctrl+F）與捲動指令、pane 有捲軸、mod 可用 `pane.swap`，Add machine 也改為告知要執行的指令。herdr-core 的需求不變（0.1.11 以上、generation 1）。v0.1.14 有一步沒有沿用：更新後下載 Herdr 的 core 安裝腳本並直接執行，把仍是單一執行檔的 herdr-core 補成 Herdr Core app。Yuzora 不會自行執行下載來的腳本；需要的話請自己執行官方的 herdr-core 安裝程式。

### Fixed
- Git：開著的 repo 的 `.git` 不見時，fetch、push、status 等 Git 指令不會再往上找到外層的 repo 並在那裡執行。往上搜尋由 `GIT_CEILING_DIRECTORIES` 擋住；上一層路徑含 `:` 或 `;`、無法設定 ceiling 時，每個指令執行前會先問 Git 找到的是哪個 repo，不是這個就拒絕。Git hook 不會多繼承 `GIT_DIR`。
- Git Log：極長的 commit 訊息在較慢的機器上，不會再被 render 時間上限中斷（改成每個段落一個文字元素）。

## [0.1.0-beta.3] - 2026-11-05

### New
- **整個 App 介面只剩英文，語言設定已移除。** 已存的中文設定或語系不會報錯，只是改成英文。
- **Git 側欄 repo 選擇器。** 一個 Space 有多個 repo 時，可以選要看哪一個（預設跟隨 focus，也可釘選；每個 Space 記住各自的選擇）。找 repo 不執行 Git，選中的 repo 照常經過信任關卡。指令：`yuzora-sidebar-git.pick-repo`。
- **Git Log 詳情可調整大小。** 詳情可以捲動，上下比例可以拖曳調整，雙擊恢復預設。詳情顯示完整的 commit 訊息（上限 2000 行）。
- **更簡潔的 tab 列與側欄。** 移除「新增 pane ▾」選單、兩個分割鈕與「下一個 layout」，並取消 `layout.switch` 的預設快捷鍵（⌘⇧L／Ctrl+Shift+L）。要開新增 pane 選單，請自行綁定 `yuzora-shell-tabs.new-pane`（是點，不是冒號）；`keys.json` 裡舊的預設綁定會被略過。

### Fixed
- Windows 上執行 Git、檔案與遠端指令時，不再連續跳出 console 視窗。
- tab 列恢復只列出目前 Space 的 tab（與 Herdr 相同），不再列出所有 Space 的 tab。
- 並排的 Git diff：左右各自依該側最長的一行決定寬度（新增檔案空白的左欄不再佔掉最長一行的寬度），點行號選行時也照實際的欄寬判斷是哪一側。
- 信任的資料夾：`trusted.json` 一次只讓一個寫入者修改（thread 與 process 都一樣，用 `trusted.json.lock` 上鎖），並整份取代，所以同時信任的資料夾不會再被蓋掉，同一時間讀清單的指令也不會把資料夾當成未信任。
- 未信任的資料夾：Changes 面板的 diff 與 Commit、worktree 對話框的 Enter，在執行 Git 前會再確認一次資料夾是否信任（面板上次讀取之後，設定可能多了程式）；Files 面板執行的 Git 不連任何 remote（包括本機的），所以 2.44 以前的 Git 也不會替 partial clone 去抓物件。
- 信任檢查：repo 設定和 submodule 掃描在同一個 shell 裡讀，每次檢查只要一次 git 呼叫（遠端一次 `hc exec`），回答裡沒有設定的 exit code 時當成讀不到；Changes 面板 refresh 自動開啟的 diff 不再多問一次。
- Files：macOS 與 Windows 上，根目錄 `.gitignore` 或 `.git/info/exclude` 忽略的資料夾（build 的 `target/`、`node_modules/`）裡的變動，不再喚醒 Files 側欄與面板。
- Files（Windows）：寫入被 ignore 的資料夾，不再被當成資料夾本身的變動回報（原本每批 build 都讓面板重載一次）；資料夾被建立、刪除或改名時仍會回報。
- 狀態列：Git 分支資訊在遠端機器上只要一次來回（原本三次），本機則兩項讀取並行。
- 遠端 Git 讀取：diff 中彼此不相依的讀取（index 項目、blob、種類、HEAD、modes）、log 的 refs 與 repo 的進行中操作狀態改成同時發出，不再循序（unstaged diff 5 → 2 輪、staged 4 → 2 輪、refs 3 → 1 輪）；diff 的 index 側改用該項目的 object id 讀取，內容與檢查過的項目是同一份。
- Windows：安裝程式詢問移除舊版全機安裝時，改為說明舊版資料會保留、但目前尚不會自動帶入連線與設定。
- Windows：SFTP「編輯」不再於 30 秒後關掉記事本；設定頁可把模板移到資源回收筒、在檔案總管中顯示檔案。
- Windows：編輯器、Markdown、圖片窗格會在檔案於磁碟上變更時重新載入；SFTP 本機面板顯示 `C:\…` 路徑。
- 在本機執行程式（Git、搜尋、腳本）時不再多等輪詢：`git --version` 這類呼叫在 Windows 上從約 52 ms 降到 29 ms，在 macOS 上從約 53 ms 降到 8 ms。
- Git diff pane：只有變動可能碰到自己的檔案、改名前的檔案、它們的上層資料夾或底下的路徑，或任何 `.gitattributes` 時才重新載入，不再因為 repo 裡任何變動就重讀；無法判斷變動的路徑時（git 寫了 index 或 refs、rescan）照舊重新載入。
- 信任檢查（本機，macOS 與 Linux）：單純 repo 的答案會保留，條件是 `HEAD`、`index`、`config`、`config.worktree`、`objects/`、`refs/`、`remotes/`、`branches/` 都沒變，`.git` 與 `commondir` 也仍指向同一組 dir；index 裡有 gitlink、有 `modules/` 資料夾、設定含 `include`、index 是 split 或 sparse（是否讀 shared index 由 git 自己回答）、檔案系統的 kernel 不自己維護 change time（只在 APFS、HFS+、ext2/3/4、XFS、Btrfs、tmpfs、ZFS、F2FS 上保留；FAT、exFAT 與網路檔案系統不保留），或檔案在掃描前 3 秒內或掃描當中變動過，就每次都掃描。未信任資料夾開 diff 從 74 ms 降到約 38 ms；Files reload 的檢查原本 47 ms、8 個行程，現在都是 0。
- Git 側欄：+／− 數字與按鈕不會再被過長的檔名蓋住，6 位數的行數會縮寫成 `150k`。
- app home 的 `herdr.d.ts` 原本把 mod 指令快捷鍵示範成冒號寫法，照著寫會讓整份 `keys.json` 失效，現在改成點。

## [0.1.0-beta.2] - 2026-11-04

### New
- Yuzora 改以 herdr-app 為基底：預設 Yuzora 版面（左側 5 個模式的側欄、模式列、狀態列）與 yuzora-dark 主題。
- Yuzora 主題改用品牌的藍與青，並新增淺色版 yuzora-light；預設跟隨系統的淺色／深色模式。
- 不再傳送任何使用資料；意見回饋改開 GitHub Issues。
- 工作區側欄：Spaces／Agents 分頁、每台機器的 scope chip（LED 顯示連線狀態）、「需要注意」區，以及機器 → Space → worktree → Agent 的樹；Agent 狀態同時以顏色與形狀表示。
- 新增 Space 會先選資料夾（遠端機器輸入路徑並在那台機器上確認），Space 以資料夾命名、終端機從那裡開始；同一個資料夾已有 Space 時直接切換過去。
- 模式列顯示各模式的徽章數；tab 列每個 tab 帶 Space 徽章與狀態，「＋ 新增 pane」可把工具 pane、終端機、Agent 混合分割進同一個 tab。
- pane 標頭與外框：focus 時邊框變亮，Agent 需要回覆時邊框與標頭轉為琥珀色；狀態列顯示 pane／Space／Agent 數、需要回覆數、目前分支 ↑↓ 與 HERDR 版本。
- 歡迎、新功能、意見回饋畫面改為 Yuzora 品牌；介面字型改用系統字型。
- 與官方 Herdr 共用 herdr-core 時：版本不符的畫面改用 Yuzora 的名稱並說明 core 是共用的；core 重新啟動後若變成 Yuzora 不能用的版本（例如 Herdr 換成新一代），Yuzora 不會接上，並一直顯示原因（點一下開啟更新頁），恢復後自動重連。
- SSH / SFTP 模式：列出 ~/.ssh/config、Yuzora 自建主機與 herdr machines，顯示連線狀態與延遲；首次連線確認主機金鑰指紋，金鑰變更時警告。
- SFTP 雙欄傳輸：本機 ↔ 主機各自瀏覽，→／← 或拖放傳輸，佇列顯示進度與速度，可取消、重試並從中斷處續傳，可保留權限與時間；遠端檔案可在本機文字編輯器開啟，存檔時自動上傳。
- 主機快速動作：開啟 SFTP、新終端機、HERDR Session、已知主機管理。資料庫還不能經由 SSH tunnel 連線。
- 視窗右下角顯示這台電腦上 Yuzora 的 CPU 與記憶體用量（App 本體、herdr-core 的終端機與 Agent、Yuzora 啟動的工具），點擊展開各類明細；取樣出問題時顯示 ⚠。
- App 改由 Yuzora 的 GitHub Releases 自我更新：每小時檢查，更新清單的簽章與 SHA-256 都通過才會安裝，下次重新啟動時套用。beta 版只會更新到正式版（0.1.0 以後），不會更新到其他 beta，beta 請手動下載。
- 安裝檔：macOS 是 `Yuzora_<version>_aarch64.dmg`（僅 Apple Silicon，ad-hoc 簽章，第一次開啟要在「隱私權與安全性」按「強制打開」）、Windows 是免系統管理員權限的 `Yuzora_<version>_x64-setup.exe`、Linux 是 tar.gz 加 `install`。命令列程式叫 `yuzora`。
- 設定改從 Yuzora 的「一般」頁開啟，並新增「Yuzora」分組列出各功能的設定頁；隱私頁說明 Yuzora 不收集也不傳送任何資料。
- 一般設定：語系（跟隨系統、English、繁體中文）、主題、字型與大小、縮放、終端機剪貼簿寫入。
- Agent 模板：在設定裡管理各台機器的 herdr-core 模板（表單編輯、存檔前檢查、移到垃圾桶），並能「從模板啟動」到指定的 Space 與 tab。
- MOD 管理：列出內建、已修改、複製與個人的 mods 與 layouts 及其錯誤；可複製、在資料夾中顯示、檢查、還原、切換 layout，並在顯示信任警告後從資料夾安裝。
- 資料庫：側欄「資料庫」模式支援 PostgreSQL、SQL Server、SQLite 連線（密碼存在系統鑰匙圈）、資料庫切換與 schema 樹；資料表 pane 有資料（虛擬捲動表格、排序、複製、編輯儲存格並在單一交易內寫回）、結構（欄位、索引、外鍵、DDL）與 SQL 分頁；SQL pane 可執行選取或整段、多個結果集、取消與歷史紀錄。
- 檔案側欄：跟隨目前 pane 的 repo，顯示 git 標記與依類型上色的檔案 icon；新增、重新命名、刪除到垃圾桶、複製路徑、在 Finder 中顯示；檔名模糊搜尋與內容搜尋（有 ripgrep 就用，否則用內建搜尋）。
- 程式碼編輯器：14 種語言的 tree-sitter 上色、存檔衝突檢查、搜尋與取代；檔案在磁碟上被修改時自動重新載入，有 Agent 在改同一個檔案時會提示。
- Markdown 預覽（與編輯器即時同步，可切換原始碼）與圖片／SVG 檢視。repo 的 SVG 在獨立的行程裡畫，有時間與記憶體上限，超過時顯示佔位圖，圖片檢視會說明原因（Markdown 預覽只有佔位圖）。遠端 Space 的檔案可以瀏覽與唯讀開啟。
- Git（以 IntelliJ IDEA 為基準）：側欄 Git 模式可暫存、提交（amend、sign-off、略過 hooks、訊息歷史與範本）、推送；diff pane 可暫存或捨棄單一 hunk 或選取的行；提交紀錄與分支圖、篩選與右鍵操作；分支 popup（smart checkout、merge、rebase、比較）；三方合併解衝突；互動式 rebase；Annotate；stash、tag、remote、worktree、patch 管理；Git 設定頁。
- Git 會先問是否信任資料夾：信任前，不執行任何會啟動 repo 自己的設定指定的程式（filter、SSH 指令、remote helper）的 Git 指令，包括 Git 為還沒 checkout 的 submodule 留在 `.git/modules` 裡、或從那裡指向的 git 資料夾的設定，push（branch 或 tag）也要等信任後才會檢查或推送 submodule；partial clone 也會先問，因為它讀取時會向 remote 抓缺少的物件（Linux 上 Files 面板的資料夾監看也會等信任）。信任前，Yuzora 自動執行的讀取維持離線；背景 fetch 與你自己按下的 fetch、pull、push 信任前只用 Git 內建的傳輸，不用 remote helper，在設定會執行程式的資料夾也要等信任。背景 fetch 不跑 hook；你自己執行的 Git（例如 commit、push）一般 hook 照常執行。
- 未信任的資料夾：在 Git 模式信任資料夾之前，Yuzora 不會在那裡執行任何可能啟動 repo 自己設定的程式（filter、fsmonitor hook）的 Git 指令。Changes 與 Files 面板、worktree 對話框會顯示資料夾還沒有信任，Spaces 清單只從 refs 讀取分支與 ↑↓；Linux 上監看這類資料夾時，也不再向 Git 查詢被忽略的資料夾。
- 同步 herdr-app 上游到 f6fe216（v0.1.12 之後）：可選用終端機字型連字（`settings.json` 的 `font_ligatures`，預設關閉）、快捷鍵說明再按一次就關閉，並修正 pane 程式的啟動尺寸、焦點框與控制鍵別名等問題。
