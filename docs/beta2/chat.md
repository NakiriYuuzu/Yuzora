# 在同一個 tab 並排 Chat 和 Terminal

1. 在 **Settings › Mods & Templates › Layouts** 選內建的 `yuzora-chat`。舊版自行複製的 layout 仍保留當時的切換方式。
2. 在左邊啟動 `claude`、`agy`、`codex` 或 `pi`，用標頭的向右分割按鈕新增一個 pane。
3. 點左邊的 **Chat**，右邊保留 **Terminal**。右邊也可以啟動另一個 agent 再切到 Chat。一般 shell 會保留終端機。
4. 切回 **Terminal** 就能操作同一個 CLI。焦點在 Chat 時也可以按 `⌘⇧J` 或 `Ctrl+Shift+J`。切換不會重新啟動 agent。

收合右側邊欄後，最下方仍顯示 Yuzora 在本機的 CPU 和記憶體用量與走勢。點擊可開啟[效能監視](perf.md)，移動滑鼠對照同一時間的讀值，點一下固定取樣點。下方可在 **CPU** 和 **Memory** 間切換排序。也可用 `yuzora do yuzora-perf.toggle` 開關明細。

## 輸入與附件

- **Enter** 送出，**Shift+Enter** 換行。輸入 `@` 找檔案、`/` 找指令。輸入框空白時用上下鍵取回這個 pane 送過的訊息。
- 在 Codex 的輸入框開頭或空白後輸入 `$`，接著打技能名稱或說明來縮小清單。用上下鍵選擇，按 **Tab** 或點選後繼續輸入，**Esc** 關閉清單。優先列出[目前工作階段提供的技能](https://developers.openai.com/codex/skills/)，包括外掛。尚未收到清單時會先讀取該機器上專案與使用者的技能目錄。
- 按 **＋** 或把檔案拖進 Chat，一次最多八個。一般檔案預設傳路徑。按附件上的 **Path** 改成 **Text** 可直接附上最多 16 KiB 的 UTF-8 內容，再按一次切回路徑。送出前可按 **×** 移除。
- 在本機，Claude Code、Codex 和 agy 會逐張接收 PNG、JPEG、GIF 或 WebP。Chat 確認 CLI 顯示附件後才送出。若 CLI 沒有確認，請切到 Terminal 查看原始輸入。pi 接收圖片路徑，能否讀取取決於該模型與已啟用的工具。
- 遠端 Space 請用 `@` 選遠端檔案，或將本機小檔案切成 **Text**。Chat 不會把本機路徑當成遠端路徑。

### 檢視圖片

對話中的圖片和 Mermaid 圖放在固定 **320 × 200** 的框內，原比例置中。圖片太大會縮小，小圖保留原尺寸。只有當欄位放不下時，外框才會跟著縮小。

點一下附件縮圖、訊息或工具結果裡的圖片，就會在獨立的 **880 × 620** 預覽窗開啟該張圖。**Fit** 顯示全圖，**1:1** 顯示點陣圖原尺寸。按 **＋**、**−** 逐級縮放，放大後可拖曳圖片或用觸控板和滾輪平移。按 **Esc** 或右上角的 **×** 回到原本的對話。

## 模型、思考與上下文

點輸入框下方的模型名稱，窄 pane 可點星形圖示。第一列選模型，第二列 **Reasoning effort** 選強度。操作會打開原 CLI 的選單，保留 Chat 草稿。以當下帳號、版本和模型提供的選項為準。選單標示 **This session** 時，選擇只套用在目前的 session。

把游標移到模型清單上，用滾輪、觸控板或 ↑／↓ 移動反白列。Page Up／Page Down 逐頁移動。點模型或按 Enter 才會確認，Esc 返回。pi 的選單若提供 **Scope**，可以點它或按 Tab 在全部模型與限定清單間切換。

| CLI | 模型 | 思考強度 | 剩餘上下文 |
| --- | --- | --- | --- |
| Claude Code | `/model` | `/effort` | 依設定的視窗上限與最後一次請求的 token 數換算，或讀取[狀態列](https://code.claude.com/docs/en/statusline)的剩餘比例 |
| Antigravity CLI（agy） | `/model` | `/effort` | 從[輸入框分隔線的 `ctx` 指標](https://antigravity.google/docs/settings/?tab=cli)換算剩餘比例 |
| Codex | `/model` | 選模型後選強度 | 讀取底部狀態列的 context 欄位 |
| pi | `/model` | `/thinking` | 從底部狀態列的使用率換算 |

圓環只顯示剩餘上下文比例。帳戶的每週用量不參與計算。沒有可信的數值時，僅保留可用的查詢入口。登入、帳號權限或無法識別的選單可在 Terminal 完成。

從內建聊天版面的選單啟動本機預設 `claude` 或 `agy` 時，Yuzora 只對這次啟動加上狀態資訊，保留現有 Claude 狀態列和 agy 其他指標。Claude 的新對話在第一次 API 回覆後才可能有數字。已設定 [`CLAUDE_CODE_AUTO_COMPACT_WINDOW`](https://code.claude.com/docs/en/env-vars) 時會優先使用這個上限，避免自訂狀態列重複換算。手動從 shell 啟動的 agy 可在 `/config` 的 **Usage Indicators** 勾選 **Context window**。遠端、WSL 和帶參數的自訂啟動保留原指令。

Chat 不會在背景輸入 `/context`。點 Claude 或 agy 的圓環會主動查詢並改用 CLI 回報的可用空間。Claude 的報告會額外扣掉自動壓縮的預留空間，所以百分比可能比狀態列低。

## 閱讀與操作

- 點 **Reasoning** 或有摘要的 **Context compacted** 可展開與收合。思考內容限於 CLI 寫進對話的可見摘要。
- 執行中的工具會展開，全部完成後先保留最後一筆結果。回覆開始顯示文字或圖片時，工具會收成一列。點各標題可分別查看參數、輸出和圖片，點整組標頭可收合整組。長輸出可在區塊內捲動，單筆最多保留 60,000 個字元。右鍵可複製該工具的結果。
- 最後一則回覆下方可以複製文字、在這個 pane 暫時標示有幫助或沒幫助，或把上一次的提示放回輸入框。標記不會傳給服務商。取回提示時會保留現有草稿，請自行確認附件再送出。較早的訊息可按右鍵複製。
- **Approval required** 保留 CLI 實際提供的授權範圍和順序。一般提問會列出實際選項。可點選，或在輸入框空白時按 1–9。送出時會重新比對目前問題和選項。**Esc** 取消目前選單，執行中可用停止按鈕。
- 對話支援 CLI 紀錄中的點陣圖片、agy 目前對話的上傳檔，以及本機工作資料夾內獨立成行的 Markdown 圖片，例如 `![預覽](images/result.png)`。不自動連線到圖片網址。每張圖片最多 8 MiB、約 1,678 萬像素，超過限制或格式不支援時保留文字或顯示無法預覽。
- 同一資料夾同時開多個本機 pi 時，若能指定 `pi --session-id <id>`，每個 pane 請用不同的 ID。沒有 ID 時，Chat 會比對該終端機的訊息。紀錄無法唯一歸屬時，新 pane 可能暫時沒有歷史。

## 從 CLI 控制

執行 `yuzora ls` 取得 terminal 位址。以下範例假設左邊是 `t1`、右邊是 `t2`，兩邊都已啟動支援的 agent。

```sh
yuzora do layout.switch --name yuzora-chat
yuzora do pane.focus --terminal t1
yuzora do yuzora-chat.chat
yuzora do pane.focus --terminal t2
yuzora do yuzora-chat.terminal
```

`yuzora do yuzora-chat.toggle` 只切換有焦點的 pane。開發版可將指令的 `yuzora` 換成 `herdr-app`。開發與驗收請依 [隔離執行規則](lanes.md) 使用暫存 App home 與獨立 hc session。

## GPUI 元件對照

這些元件以 Kokonut UI 的設計為參考，實作在 [yuzora-chat mod](../../app/defaults/mods/yuzora-chat/)，使用 GPUI 原生畫面和事件。執行時不依賴 React 或 shadcn。

| 設計參考 | GPUI 實作 | 用途 |
| --- | --- | --- |
| [AI Composer](https://kokonutui.com/docs/ai/ai-composer) | [ai-composer.js](../../app/defaults/mods/yuzora-chat/ai-composer.js) | 輸入、附件與送出 |
| [AI Model Selector](https://kokonutui.com/r/ai-model-selector.json) | [ai-model-selector.js](../../app/defaults/mods/yuzora-chat/ai-model-selector.js) | 選模型和思考強度 |
| [AI Chat](https://kokonutui.com/r/ai-chat.json) | [ai-chat.js](../../app/defaults/mods/yuzora-chat/ai-chat.js) | 對話、Markdown、圖片與分頁 |
| [AI Reasoning](https://kokonutui.com/r/ai-reasoning.json) | [ai-reasoning.js](../../app/defaults/mods/yuzora-chat/ai-reasoning.js) | 思考摘要 |
| [AI Tool Calls](https://kokonutui.com/r/ai-tool-calls.json) | [ai-tool-calls.js](../../app/defaults/mods/yuzora-chat/ai-tool-calls.js) | 工具狀態與結果 |
| [AI Tool Approval](https://kokonutui.com/r/ai-tool-approval.json) | [ai-tool-approval.js](../../app/defaults/mods/yuzora-chat/ai-tool-approval.js) | 權限選項 |
| [AI Context Meter](https://kokonutui.com/r/ai-context-meter.json) | [ai-context-meter.js](../../app/defaults/mods/yuzora-chat/ai-context-meter.js) | 剩餘上下文 |
| [AI Checkpoint](https://kokonutui.com/r/ai-checkpoint.json) | [ai-checkpoint.js](../../app/defaults/mods/yuzora-chat/ai-checkpoint.js) | 壓縮分隔線與摘要 |
| [AI Message Queue](https://kokonutui.com/r/ai-message-queue.json) | [ai-message-queue.js](../../app/defaults/mods/yuzora-chat/ai-message-queue.js) | 等待回答的問題與選項 |

[視窗](../../app/src/window/yuzora_chat.rs) 讓每個 pane 的 header mod 在切到 Chat 時佔滿該 pane。每個副本各有一個輸入框、虛擬清單和連線。共用的 [Rust 服務](../../app/crates/yuzora-chat/src/lib.rs) 會檢查目標終端和前景程序。圖片只傳遞短效代號，由 [原生元件](../../app/src/yuzora/chat.rs) 在背景載入。

### 回歸測試

在 `app/` 下執行。先依根目錄的建置與隔離規則設定環境。

```sh
cargo test --locked -p yuzora-chat
cargo test --locked -p herdr-app --bin herdr-app -- window::tests::yuzora_chat
bun test scripts/yuzora-chat-*.test.ts scripts/yuzora-render-effects.test.ts
cargo build --locked -p herdr-app
scripts/yuzora/check-mods yuzora-chat yuzora-chat-pane
```
