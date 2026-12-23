# Changelog

<samp><a href="CHANGELOG.md">English</a> · 繁體中文</samp>

## [0.1.12] - 2026-12-24

各 agent 的提問都能在聊天裡回答，模型和思考強度在同一處切換，agent 的其他畫面也能直接在聊天裡操作。

### 新增

- **聊天會顯示 pi 的提問。** pstack、`@vanillagreen/pi-questions`、`@juicesharp/rpiv-ask-user-question` 和 pi 範例 `questionnaire` 的提問工具都有卡片，包含選項、分頁和自行填寫的欄位。
- **模型和思考強度在同一個面板。** 點模型名稱就能選模型並調整強度，超過八個模型時可以搜尋。按鈕顯示 agent 確認過的結果，在 agent 自己的清單裡選的也會同步。切換時，agent 自己的選單不會再出現在聊天裡。
- **agent 的其他畫面。** Codex 的 `/config` 這類畫面會顯示在聊天裡，畫面提到的按鍵都有按鈕，能輸入文字時也有欄位。聊天不認得的畫面會原樣顯示，並提供方向鍵、Enter、Esc、文字欄位和 **Open the terminal**。
- **agent 結束時會在聊天裡說明。** 對話會保留，並提供回到終端機的按鈕，寫到一半的訊息也不會消失。

### 改善

- **提問與選單。** 卡片把完整的問題和選項分開顯示。問題太長時，實際在問的那一句會固定顯示在選項上方。複選、多頁和自行填寫的回答都支援 Claude Code、Codex、Antigravity 和 pi。問題已經關閉時，寫好的答案會回到輸入框。
- **授權。** 完整的請求下方列出 agent 提供的全部選項，字句和順序都不變。有一部分無法顯示時，卡片會說明，並停用允許執行的選項。輸入框空白時按 Enter 不會允許任何請求：請點選項、按數字，或先用方向鍵移到選項。新的卡片在半秒內不接受回答，原本要點上一張卡片的第二下不會誤按允許。
- **思考與工具調用。** 思考和夾在中間的查詢會收成一列，並顯示所花的時間。其他工具調用從一開始就只佔一列，執行中顯示正在跑的工具，之後顯示圖示、次數、失敗數與拒絕數。點那一列會列出各次調用，再點其中一項可看參數和輸出。
- **agent 執行時更省資源。** 在 Mac 上和 0.1.11 相比，App 執行的指令數在回覆逐字出現時少 35%，執行工具時少 40%，agent 思考時少 44%，打字時少 20%。閒置時的用量和之前差不多。

### 修正

- **長問題保持完整。** Claude Code 提問裡的段落和編號清單不會再變成選項。
- **長清單可以捲動。** 問題、選項、模型和面板超出可用高度時，原本會被截斷而且無法捲動。
- **Codex 不等待回答的提問。** 回答會以一則訊息送給 Codex，一次提出多題時也一樣。按 Esc 或 × 會收起卡片，不再顯示錯誤。
- **按下停止也不會遺失文字。** agent 還沒讀到的訊息，以及取消提問時寫好的答案，都會回到輸入框。之前會留在 agent 自己的輸入框，或直接消失。
- **每個 Codex pane 只顯示自己的對話。** 同一資料夾有兩個 Codex 時，pane 可能顯示另一個的訊息和提問。現在會先保持空白，確定是自己的對話才顯示。在 macOS 和 Linux 上也支援自訂的 `CODEX_HOME`。
- **訊息只會送出一次。** agent 比較慢才收下訊息時，聊天會說明正在確認，確定沒收到才把文字還給你。
- **Codex 可搭配任何狀態列。** 不論狀態列顯示什麼，聊天都能找到 Codex 的輸入框，也能列出超過九個模型，而且不會把訊息接在你於終端機輸入的文字後面。
- **斜線指令。** 指令的回應在終端機時，聊天會提示。Claude Code 的 `/context` 結果會直接顯示在對話裡。agent 不認得的指令會回到輸入框，並說明原因。
- **Antigravity 沒有畫出來的提問。** hook 讓 Antigravity 沒有畫出問題時，聊天會顯示那個問題，說明無法回答，並可以取消。

### 已知限制

- Antigravity 沒有只套用在目前工作階段的選項，所以會把你選的模型和思考強度存成預設值。
- Codex 只回報目前模型的思考強度。其他模型在切換前會顯示同一份清單，切換後顯示 Codex 實際使用的強度。
- 在聊天裡選擇的同一瞬間又在終端機按鍵時，那個選擇仍可能送到下一個提問。
- 在 Windows 上，要等終端機本身的程式結束，聊天才會發現 agent 已經結束。
- 在 Windows 上使用自訂的 `CODEX_HOME` 時，聊天找不到 Codex 的對話。
- 在很矮的 pane 裡，agent 會省略部分請求內容、選項或模型清單，因此無法從聊天允許請求或切換模型。請把 pane 拉高，或到終端機操作。

### 安裝說明

- 0.1.0 到 0.1.11 會自己更新到 0.1.12，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 到 0.1.11 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.11：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.12 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.12，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.12-linux-x86_64.tar.gz` 與 `yuzora-0.1.12-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 四個 agent 都在 Mac 實測過。Windows 和 Linux 由自動化建置和測試涵蓋，本版沒有在實體 Windows 或 Linux 電腦上驗收。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.11] - 2026-12-21

同一個分頁可以一邊聊天、一邊操作終端機。每個 pane 保留自己的對話、草稿和控制項。收合右側邊欄後，底部仍看得到 CPU 和記憶體用量。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.10 會自己更新到 0.1.11，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.11，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **每個 pane 獨立切換 Chat 和 Terminal。** 在內建的 `yuzora-chat` 版面分割分頁後，點各自的標頭就能切換。Claude Code、Antigravity、Codex 和 pi 都會繼續執行。
- **在輸入框附檔和選模型。** 可拖入檔案或按加號。可捲動瀏覽目前 agent 的模型清單，並選擇思考強度。在 Codex 輸入 `$` 即可搜尋技能，句中也能用。
- **直接看圖。** 照片、截圖與圖表會依原比例放進固定外框。點一下開啟較大的預覽，可縮放與平移。按 Esc 回到草稿。
- **對照 CPU 和記憶體用量。** 點右側工具列底部的任一讀值可看最近 30 次取樣。移動滑鼠對照同一時間的兩項用量，點一下固定取樣點，也能依 CPU 或記憶體替目前的行程排序。

### 改善

- **跟上工具調用進度。** 執行中的項目會自動展開。全部完成後只展開最後一筆結果，回覆開始時收合整組。點開工具列，再點各標題即可查看參數、輸出與圖片。
- **對話有更多閱讀空間。** 聊天會使用 pane 可用的寬度。思考摘要、上下文壓縮紀錄、權限請求與提問都有各自的操作方式。
- **直接查看剩餘上下文。** Yuzora 會讀取可取得的工作階段上限和 CLI 上下文指標，過程中不會代為送出指令。使用 Claude Code 和 Antigravity 時，點圓環仍可手動查詢 `/context`。

### 修正

- **回覆送到正確的 pane。** 切換焦點、同時開啟多個聊天，或在等待回覆時關閉 agent，草稿與授權仍會對應原本的終端機。
- **聊天啟動與重連。** 各聊天 pane 共用同一個服務，送出前會檢查 agent 與終端機是否仍對應目前對話。

### 已知限制

- 新標頭隨內建聊天版面提供。先前複製的個人版面仍保留原本的控制項。
- agent 需要提供相容的對話紀錄或狀態列。自訂啟動方式、遠端工作階段或極窄的終端機可能只有部分控制項，或沒有上下文百分比。手動查詢結果可能另外扣除壓縮保留空間。
- 聊天可預覽本機檔案和內嵌圖片，對話中的圖片網址不會自動下載。單次工具輸出最多保留 60,000 個字元。
- 更新前，Yuzora 0.1.3 與更早的版本可能顯示上游 Herdr 0.1.11 的說明。這次更新的是 Yuzora 0.1.11。

### 安裝說明

- 0.1.0 到 0.1.10 會自己更新到 0.1.11，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 到 0.1.10 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.10：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.11 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.11，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.11-linux-x86_64.tar.gz` 與 `yuzora-0.1.11-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 四個 agent 都在 Mac 實測過。Windows 和 Linux 由自動化建置和測試涵蓋，本版沒有在實體 Windows 或 Linux 電腦上驗收。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.10] - 2026-12-11

聊天 layout 只重畫有變動的部分：agent 工作時 CPU 用量約為原本的三分之一，對話串不再閃爍，回覆會從開頭逐字出現。你打的字會在聊天與終端機之間跟著走，也能從聊天貼上圖片。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.9 會自己更新到 0.1.10，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.10，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **草稿在聊天與終端機之間跟著走。** 使用 Claude Code 與 pi 時，切到聊天會把你在 agent 輸入框打的內容搬進輸入框，切回終端機會把輸入框的文字放回 agent 的輸入框，不會按下 Enter。工作中的 pi 的草稿也搬得過來。很長的草稿會分段放回，agent 才不會把它收成一個無法編輯的貼上標記。
- **在輸入框貼上圖片。** 在聊天裡貼上圖片：Claude Code 透過它自己的貼圖按鍵收到，輸入框會以小標籤顯示 `[Image #N]`。pi 收到的是圖片的路徑文字。
- **回覆從開頭逐字出現。** 新回覆會在整則回覆所需的空間裡逐詞淡入。比對話串還高的回覆，開頭會對齊對話串頂端，較短的回覆放在底部，逐字出現的過程中畫面不捲動。
- **給 mod 作者。** `entity.cached()` 掛上一個不會隨父 view 的 render 重畫的巢狀 view。`TextView.markdown` 的 `.stream_fade(ms)` 讓串流進來的文字淡入。`scroll_to_item(i, "start")` 把 virtual list 某一列的開頭捲到頂端。App 指令 `terminal.send_text {text, terminal?}` 把文字放進終端機，不按 Enter。

### 改善

- **聊天更省資源。** 對話串只在有變動時重畫，不再隨每一行串流輸出、每一格 spinner 或輸入框的每次按鍵重畫。在 Mac 上以每半秒寫出一個回合的 agent 量測：agent 工作時，聊天的 CPU 用量從 31–32% 降到 11–12%；打字時從 12.2–12.7% 降到 9.5–9.9%。

### 修正

- **agent 工作時，聊天不再閃爍。**（#323）
- **閒置的聊天保持連線。** 之前每 30 秒會重新連上聊天服務，每次對話串都會變空白再跳回底部。收起來的聊天也會搶走終端機的鍵盤，打斷正在終端機裡組字的輸入法（拼音、注音）。（#323）
- **Windows 上的 `/config`** 會在一秒內以面板顯示在聊天裡，不再每 2.5 秒重讀一次歷史並移動它的選取位置。面板顯示時送出的訊息會被拒絕，不會再切換選取中的設定。方向鍵、空白鍵、PgUp、PgDn 與 Esc 會交給面板，Close 一次只按一層 Esc。
- **同一個資料夾裡已有另一個 pi 在工作時，新啟動的 pi** 會顯示自己的聊天，而不是另一個 pi 的對話。

### 已知限制

- 比對話串還高的回覆開頭對齊頂端之後，對話串就不再跟隨。agent 之後加上的內容出現在下方，膠囊按鈕會帶你過去，直到你送出下一則訊息為止。
- 比 agent 輸入框還高的草稿會留在終端機：它顯示在輸入框上方，無法在那裡編輯，按 ✕ 會清空它。使用 Claude Code 時，在聊天貼上的圖片會排在輸入框文字的前面。
- 聊天服務重新啟動時，對話串仍會跳回底部。
- 更新：安裝這次更新之前，0.1.3 與更早的版本會把 Herdr 0.1.10 的說明（kitty 圖片、會追蹤滑鼠的程式裡的 hover，以及 Herdr 的其他修正）當成這次更新的說明。Herdr 有自己的版號。0.1.4 到 0.1.9 顯示的是 Yuzora 的說明。
- 0.1.9 的已知限制仍然適用，但這個版本修好的「每 30 秒重新連線」除外。

### 安裝說明

- 0.1.0 到 0.1.9 會自己更新到 0.1.10，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 到 0.1.9 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.9：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.10 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.10，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.10-linux-x86_64.tar.gz` 與 `yuzora-0.1.10-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過，它的草稿、圖片與 `/config` 修改也由作者在實體 Windows 11 電腦上驗收過（Claude Code 與 pi）。Windows 的安裝、更新與解除安裝，以及 Linux 的 `install`，只有 CI runner 上的自動化檢查。沒有人在實體 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.9] - 2026-12-09

聊天 layout 現在真的能在 Windows 上使用，找得到從終端機 shell 啟動的 agent，輸入框也能叫回送過的訊息、停止 agent、回答它的問題。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.8 會自己更新到 0.1.9，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.9，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **在聊天裡輸入。** 輸入框是空的時候，上下鍵可以叫回在這個畫面送過的最近 50 則訊息。Esc 會停止 agent，Stop 會顯示正在停止。agent 工作中也能送出已經打好的內容。每個終端機各自保留草稿。`/` 選單開著時 Enter 不會送出，還不能送出的內容會留在輸入框，並顯示一則可以關掉的提示。
- **回答 agent。** 沒有輸入任何內容時，1 到 9 選擇 agent 問題的答案，Esc 取消。很長的問題可以捲動，旁邊有 Cancel 按鈕。終端機面板（例如 `/usage`）的文字可以選取，面板也接受 PgUp、PgDn、Tab 與 Enter。
- **閱讀對話串。** 離開底部時，會出現一顆回到底部的膠囊按鈕，有新內容時顯示「New messages」。右鍵可以複製一列，你的訊息與錯誤可以選取。展開的工具呼叫會顯示完整指令與最多 40 行輸出。畫出來是空的 Mermaid 圖會直接說明。
- **沒有內容可顯示時。** 聊天服務沒在執行時，畫面提供 Retry 與 Switch to Terminal。agent 還沒寫出 session 時，顯示「Waiting for <agent> session…」與 Refresh。agent 結束後，顯示「Agent session ended」與 Back to Terminal。
- **按鍵。** 在聊天裡按 ⌘⇧J（Windows 與 Linux 是 Ctrl+Shift+J）切換到終端機，標頭的 Terminal 區塊也會標示。在 `keys.json` 綁定 `yuzora-chat.chat` 可以開啟目前 agent 的聊天，綁定 `yuzora-chat.toggle` 可以在聊天與終端機之間切換。

### 修正

- **Windows 上的聊天連得上了。** 0.1.8 會停在「Starting the chat service…」，接著說聊天沒有回應。聊天服務每條連線 5 秒後就斷開，畫面之後又把服務送來的每則訊息都讀成空的。
- **從終端機 shell 啟動的 agent。** 在 Windows 上，herdr-core 會把終端機的 shell 當成裡面執行的程式。聊天在 shell 本身底下找 Claude Code 的 session，找不到，對話一則也不顯示。現在會看 shell 底下的程序，Claude Code、Codex 與 Antigravity 都適用。
- **Windows 上的 Antigravity。** Yuzora 會向 Windows 查是哪個程式握著 Antigravity 的檔案，所以它的聊天不再是空的。
- **Linux 上的聊天** 從 `/proc` 讀取終端機底下的程序、它們的啟動時間與握著的檔案，和 macOS 用它自己的工具查的一樣。
- **Windows 與 Linux 上的 Mermaid 圖** 改用這台電腦有的無襯線與等寬字型（Segoe UI、Noto、Liberation 或 DejaVu）。
- **同一個 tab 裡有好幾個 agent。** 只有取得焦點的 pane 會把它的聊天叫回來。之前是最後畫出的 pane 勝出。
- **Windows 上的 mod 又讀得到位元組。** `Buffer.from(uint8Array)`、`buf.toString()` 與 `Buffer.concat` 讀不到任何位元組，而把字串讀進 Yuzora 時會寫過一個變數的範圍。QuickJS 的 Windows binding 把 `size_t` 宣告成 32 位元；在 Herdr 自己的修正到來之前，Yuzora 帶著一份修正過的副本。

### 已知限制

- 在 Windows 上，聊天無法向 herdr-core 問出終端機裡在跑哪個程式。它以 Herdr 為這個 pane 顯示的 agent 為準，並在終端機的 shell 底下尋找。還沒開啟自己 session 的 agent（例如啟動失敗的），可能會顯示那個資料夾裡同種 agent 最新的 session。
- 沒有任何動靜時，聊天每 30 秒會重新連上它的服務，並重新讀一次 session。
- 在另一台機器與 WSL 裡，聊天會在那裡執行 `sh`、`stat`、`find` 與 `ps`，Linux 與 macOS 都有這些程式。沒有 `sh` 的機器（Windows 機器）上的 agent，聊天會是空的。`@` 在那裡最多列出 50,000 個檔案，而且只依照資料夾本身的 `.gitignore`。
- 更新：安裝這次更新之前，0.1.3 與更早的版本會把 Herdr 0.1.9 的說明（macOS 上更新後保留 Herdr 的 Apple 簽章，以及 Herdr 的其他修正）當成這次更新的說明。Herdr 有自己的版號。0.1.4 到 0.1.8 顯示的是 Yuzora 的說明。
- 0.1.8 的已知限制仍然適用，但這個版本修好的項目（Windows 上的 Antigravity，以及沒有人實際跑過的 Windows 聊天）除外。

### 安裝說明

- 0.1.0 到 0.1.8 會自己更新到 0.1.9，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 到 0.1.8 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.8：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.9 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.9，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.9-linux-x86_64.tar.gz` 與 `yuzora-0.1.9-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過，它的聊天也在實體 Windows 電腦上驗收過（Claude Code 與 Antigravity，herdr-core 在 Windows 本機）。Windows 的安裝、更新與解除安裝，以及 Linux 的 `install`，只有 CI runner 上的自動化檢查。沒有人在實體 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.8] - 2026-12-09

聊天 layout 可以在 Windows 上使用，另一台機器的 Space 裡的 agent 也能用。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.7 會自己更新到 0.1.8，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.8，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 修正

- **Windows 上的聊天。** 聊天 layout 可以在 Windows 上使用，herdr-core 在 Windows 本機（預設）或在 WSL 裡都可以。它的服務在 Yuzora 裡面執行，不會開出主控台視窗。herdr-core 看不出終端機裡在跑什麼時，聊天以 Herdr 為這個 pane 顯示的 agent 為準。之前 layout 只會說 Windows 上還不能使用聊天。
- **另一台機器上的 agent 也能聊天。** 另一台機器的 Space 裡，agent 的 pane 也有 Chat | Terminal 切換。聊天透過 herdr-core 讀取那台機器上的 agent session，`/` 與 `@` 列出的也是那台機器的指令與檔案。聊天顯示在畫面上時，agent 工作中每 0.7 秒、其他時候每 2 秒檢查一次有沒有新內容。之前這些 pane 沒有 Chat 切換。

### 已知限制

- 在另一台機器與 WSL 裡，聊天會在那裡執行 `sh`、`stat`、`find` 與 `ps`，Linux 與 macOS 都有這些程式。沒有 `sh` 的機器（Windows 機器）上的 agent，聊天會是空的。`@` 在那裡最多列出 50,000 個檔案，而且只依照資料夾本身的 `.gitignore`。
- Windows 上 herdr-core 在 Windows 本機執行時，Antigravity 的聊天會是空的，因為 Windows 查不出程式開著哪些檔案。Claude Code、Codex 與 pi 可以使用。
- Windows 上 herdr-core 在 Windows 本機執行時，herdr-core 看不出終端機裡在跑什麼程式、在哪個資料夾。這時聊天會取 Herdr 為這個 pane 顯示的 agent，在終端機開啟時的資料夾裡、終端機開啟之後寫入的最新 session。那個資料夾裡有兩個同種 agent 時，可能顯示同一段對話；在別的資料夾啟動的 agent，聊天會是空的；在較早開啟的終端機裡啟動的 agent，在寫出自己的 session 之前，可能顯示那個資料夾上一段對話。
- Windows 上的聊天只做過 Windows 版的建置檢查，還沒有人在實體 Windows 機器上試過。
- 更新：安裝這次更新之前，0.1.3 與更早的版本會把 Herdr 0.1.8 的說明（macOS 上 Option 可以當 Alt 用，以及 Herdr 的其他變更）當成這次更新的說明。Herdr 有自己的版號。0.1.4 到 0.1.7 顯示的是 Yuzora 的說明。
- 0.1.7 的已知限制仍然適用，但這個版本修好的兩項（另一台機器上與 Windows 上的聊天）除外。

### 安裝說明

- 0.1.0 到 0.1.7 會自己更新到 0.1.8，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 到 0.1.7 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.7：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.8 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.8，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.8-linux-x86_64.tar.gz` 與 `yuzora-0.1.8-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.7] - 2026-12-09

Yuzora 內建了聊天 layout。在這個 layout 裡，agent 的 pane 可以把 agent 的 session 顯示成對話，並提供輸入框，也能從 pane 的標頭切回它的終端機。Settings › Updates 可以選擇 Yuzora 的更新方式，Yuzora 也跟上了 Herdr 0.1.21。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.6 會自己更新到 0.1.7，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.7，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **聊天 layout。** 在 Settings › Mods & Templates › Layouts 選 `yuzora-chat`。它的配置和 Herdr 的 main layout 相同，每個 Antigravity、Claude Code、Codex 或 pi 的 pane 標頭會多一個 Chat | Terminal 切換。聊天畫面讀取 agent 自己的 session，顯示它的回覆（包含 Markdown、程式碼與 Mermaid 圖）、思考過程與工具呼叫。在輸入框寫的內容會送進 agent 的終端機，就像你在那裡打字一樣。每個 tab 顯示該 tab 裡 agent 的對話。新安裝的預設仍是 Yuzora layout。
- **聊天畫面會顯示 agent 正在工作。** 送出訊息後，下方會顯示 Thinking，工具執行時顯示 Working，直到回覆出現。長回覆送進來時、切換 tab 或在 Chat 與 Terminal 之間切換時，以及輸入框變高時，對話串都會停在原位。

### 變更

- **跟上 Herdr 0.1.21。** 在 Settings › Updates 選擇 Yuzora 的更新方式：Automatic（預設，和以前一樣）、Notify only（有新版時通知你，由你決定何時下載與重新啟動）或 Off（只有按 Check now 時才檢查）。在 `settings.json` 寫 `"updates": "off"`，或在 Yuzora 的環境變數設定 `HERDR_APP_NO_UPDATE=1`，都會關閉更新。這個環境變數也會關閉 Yuzora 內的 herdr-core 更新。更新仍然只來自本 repo 的 release，並以 release 金鑰簽章。在 Herdr 的 layout 與聊天 layout 裡，tab 放不下時，tab 列兩側會顯示隱藏的 tab 數量，取代捲軸。點數字就能跳到那些 tab。macOS 上，終端機或 mod 快速重繪時，捲動與打字不再卡住。在忙碌的全螢幕程式裡，滑鼠滾輪與觸控板捲動保持順暢。Herdr 0.1.21 沒有新增預設按鍵，改過 `keys.json` 的人不用補任何東西。

### 已知限制

- 聊天畫面讀的是這台電腦磁碟上的 session，所以其他機器上 Space 裡的 agent 沒有 Chat 切換。
- Windows 尚未支援聊天畫面，因為那裡的 herdr-core 在 WSL 裡執行。這個 layout 會顯示這項說明，而不是聊天畫面。
- 如果你之前把獨立的 `yuzora-chat` 套件複製進 app home，這次更新會把你的那份放到一旁：mod 變成 `yuzora-chat-edited` 與 `yuzora-chat-pane-edited`（會跳出通知），layout 變成 `yuzora-chat.json.before-0.1.7`，由內建的版本取代。不需要時，請刪掉這些副本，以及 app home 裡那個套件的 `yuzora-chat/bin` 資料夾。
- 更新：安裝這次更新之前，0.1.3 與更早的版本會把 Herdr 0.1.7 的說明（Herdr 遇到較舊的 Nerd Font 圖示不再當住）當成這次更新的說明。Herdr 有自己的版號。0.1.4 到 0.1.6 顯示的是 Yuzora 的說明。
- 0.1.6 的已知限制仍然適用。

### 安裝說明

- 0.1.0 到 0.1.6 會自己更新到 0.1.7，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 到 0.1.6 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.6：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.7 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.7，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.7-linux-x86_64.tar.gz` 與 `yuzora-0.1.7-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.6] - 2026-12-09

0.1.5 替 agent pane 加上的 ACP 畫面已經移除。它會在 TUI 旁邊另外啟動一個 agent 的 session，所以從來看不到你在 TUI 裡進行的對話。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.5 會自己更新到 0.1.6，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.6，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 移除

- **ACP 畫面。** agent pane 的標頭不再有 ACP 按鈕。標頭回到 0.1.4 的樣子：pane 的名稱、資料夾、agent 的狀態，以及分割、放大、關閉。`yuzora-acp` mod 與 `yuzora:acp` 模組都已移除，`yuzora:files` 裡 `Markdown` 元件的 `text` prop 也一起拿掉了，它只有 ACP 畫面在用。如果你沒有改過 `yuzora-acp`，更新時會把它從 app home 移除。

### 已知限制

- 如果你改過內建的 `yuzora-acp` mod，你的那份會留在 app home，而且因為 `yuzora:acp` 已經不在，它無法載入。請把 app home 的 `mods` 資料夾裡的 `yuzora-acp` 刪掉。
- 結束 0.1.5 時正在顯示 ACP 畫面的 pane，它的 agent 終端機可能會留在 herdr-core 裡繼續執行，卻沒有 pane。`hc ls` 會列出它，`hc kill <終端機>` 可以結束它。沒有人試過這種情況。
- 更新：安裝這次更新之前，0.1.3 與更早的版本會把 Herdr 0.1.6 的說明（給從 herdr 過來的人的歡迎畫面、一眼看完的更新狀態）當成這次更新的說明。Herdr 有自己的版號。0.1.4 與 0.1.5 顯示的是 Yuzora 的說明。
- 0.1.5 的已知限制仍然適用，ACP 畫面的那幾條除外。

### 安裝說明

- 0.1.0 到 0.1.5 會自己更新到 0.1.6，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 到 0.1.5 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.5：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.6 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.6，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.6-linux-x86_64.tar.gz` 與 `yuzora-0.1.6-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.5] - 2026-12-08

agent 的 pane 可以切換成 ACP 畫面：同一個 agent 的 session 改由 Yuzora 來畫，包含它的回覆、工具呼叫與 diff、計畫、權限詢問，以及一個輸入框。Settings 可以 Reset 你改過的內建 mod。在大型資料夾裡，Files 的快速開啟與搜尋變快了。Yuzora 跟上了 Herdr 0.1.20。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.4 會自己更新到 0.1.5，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.5，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **agent pane 的 ACP 畫面。** 在這台電腦上的 Space 裡執行 Claude Code、Codex、Gemini 或 OpenCode 的 pane，標頭的分割、放大、關閉旁邊多了一個 ACP 按鈕。按下去，pane 會切換成這個 agent 的 ACP（Agent Client Protocol）session，由 Yuzora 來畫：串流進來的回覆與思考、每一次工具呼叫與它的 diff、計畫，以及附帶選項的權限詢問。在下方的輸入框打字，按 Enter 送出。標頭的按鈕可以切回 TUI，TUI 一直在執行；ACP session 會留著，下次切換時接著用。關閉 ACP pane 會結束它的 session。這個畫面透過你的登入 shell，在 pane 的資料夾啟動 agent 的 ACP adapter：Claude Code 是 `npx -y @agentclientprotocol/claude-agent-acp`，Codex 是 `npx -y @zed-industries/codex-acp`，另外兩個是 `gemini --acp` 與 `opencode acp`。

### 變更

- **Files：快速開啟與搜尋變快了。** 快速開啟的比對、資料夾列表與檔案內容搜尋改用多個執行緒。在一台 M 系列 Mac 上、有 60,000 個檔案的資料夾裡，比對輸入的名稱從 17 到 36 ms 降到 1.6 到 2.6 ms，列出資料夾從 640 ms 降到 180 ms，沒有 ripgrep 時的內容搜尋從 8.7 秒降到 2.3 秒。結果與排列順序都和以前相同。
- **跟上 Herdr 0.1.20。** Herdr 自己的 layout（`main`，在 Settings › Mods & Templates › Layouts）換成 Herdr 的新外觀：tab、標頭與程式是同一個平面，顏色跟著執行中的程式。它沒有狀態列，所以不會顯示效能 chip。Settings › Look 裡的 Pane gaps、Sidebar button、Space marks 與 Helpers 只對那個 layout 有效。Yuzora 的 layout 沒有改變。Kitty 圖片會照它的位置偏移與堆疊順序顯示。在 `settings.json` 把 `terminal_rtl` 設成 `true`，希伯來文與阿拉伯文就會以正確的順序顯示。在 Windows 上，終端機可以在 WSL 裡執行：在 Settings › Machines 選一個 distro，再重新啟動 Yuzora。新的 `app.restart` 指令會重新啟動 Yuzora，並和結束時一樣先詢問未儲存的檔案。設定檔存不進去時，Setup 仍然會使用你選的 herdr-core。What's new 的標題改成 Yuzora。給 layout 與 mod 作者：layout 可以在 Settings › Look 宣告自己的選項、使用圓角與 pane 外框，也可以嵌入單純的 Files 或 Changes。mod 可以讀取終端機的列、選取精確的範圍、送出按鍵，也能知道 agent 的狀態何時改變。Herdr 0.1.19 與 0.1.20 沒有新增預設按鍵，改過 `keys.json` 的人不用補任何東西。

### 修正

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
- 更新：列出名為 `.` 或 `..` 檔案的 manifest 會被拒絕。App 只讀有簽章的 manifest，所以這是第二道防線。

### 已知限制

- ACP 畫面：它是同一個資料夾裡、這個 agent 的第二個 session。它看不到 TUI 裡的對話，TUI 也看不到它的。
- ACP 畫面：只在這台電腦上的 Space 裡有。其他機器上的 Space 裡的 pane 沒有 ACP 按鈕。
- ACP 畫面：只用一個會講 ACP 的替身 agent 測試過。沒有人用真的帳號透過它執行 Claude Code、Codex、Gemini 或 OpenCode，也沒有人在 Windows 上試過。
- ACP 畫面：第一次切換到 Claude Code 或 Codex 時，會用 `npx` 下載它們的 adapter，所以需要 Node.js 與網路。Gemini 與 OpenCode 需要有 ACP 模式的版本。
- ACP 畫面：卡在啟動中或工作中的 session 還沒有 Restart 按鈕。只有 agent 結束之後才會出現 Restart。
- ACP 畫面：Yuzora 重新啟動後，還沒顯示過的 ACP tab 不會載入它的畫面。這時關閉它，agent 的終端機會繼續執行。關閉之前請先切到那個 tab 一次。
- ACP 畫面：pane 顯示 ACP 畫面時，側欄的 Agents 清單不會列出這個 agent。把 pane 切回 TUI 後就會再出現。
- 更新：安裝這次更新之前，0.1.3 與更早的版本會把 Herdr 0.1.5 的說明（拖曳 pane、偷看終端機）當成這次更新的說明。Herdr 有自己的版號。0.1.4 顯示的是 Yuzora 的說明。
- WSL：沒有人試過在 WSL distro 裡執行終端機時，搭配 Yuzora 的 Files、Git、資料庫或 SSH 模式。
- 0.1.4 的已知限制仍然適用。

### 安裝說明

- 0.1.0 到 0.1.4 會自己更新到 0.1.5，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 與 0.1.4 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.4：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.5 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.5，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.5-linux-x86_64.tar.gz` 與 `yuzora-0.1.5-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.4] - 2026-11-26

Files 側欄可以讀取 Windows 機器上的遠端 Space，即使那台機器沒有 `sh`。你可以替 pane 取名，Yuzora 的 pane 標頭會顯示這個名稱。編輯器與 Git 的 diff 多了 29 種語言的語法顏色，包含 C# 與 ASP.NET 的檔案。Yuzora 跟上了 Herdr 0.1.18。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.3 會自己更新到 0.1.4，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.4，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **替 pane 取名。** 在終端機上按右鍵選 Rename，或在命令面板執行 Rename pane，就能替目前的 pane 取名。Yuzora 的 pane 標頭會顯示這個名稱，取代原本顯示的程式或工具。
- **多 29 種語言有語法顏色。** 編輯器、Markdown 的程式碼區塊與 Git 的 diff 現在會替 C#、XML、C、C++、Java、Kotlin、Swift、Ruby、PHP、Lua、Zig、Scala、Dart、Elixir、PowerShell、Dockerfile、Makefile、INI、Properties、Diff、Svelte、Nix、Protobuf、CMake、R、Erlang、Clojure、Perl 與 Batch 上色，總共 43 種語言。`Default.aspx.cs`、`Site.Master.cs` 這類檔案會當成 C#，`.config`、`.csproj`、`.resx`、`.xaml` 會當成 XML。`.aspx`、`.ascx`、`.master`、`.cshtml` 與 `.razor` 以 HTML 上色：標籤、屬性與字串有顏色，`<% %>` 與 `@{ }` 裡的伺服器程式碼沒有。

### 變更

- **跟上 Herdr 0.1.18。** Shift+點擊可以延伸終端機裡的選取範圍。`pane.resize` 用鍵盤調整 pane 的大小，`agent.select` 依 agent 在清單中的位置跳到它。兩者都沒有預設按鍵，請自己加進 `keys.json`。在 `settings.json` 寫 `font_weight_bold` 可以設定終端機粗體字的字重。Cmd+點擊（Windows 與 Linux 是 Ctrl+點擊）可以開啟帶行號範圍或 `#L` 錨點的檔案連結，也能開啟 Cursor 與 VS Code 的遠端連結。toast 會顯示完整的訊息。Remove worktree 會告訴你 worktree 已被鎖定，並在刪除資料夾之前先停止這個 Space 裡的程式。名稱以 emoji 開頭的 Space，在 Spaces 清單與 Go to space or tab 裡會顯示完整的 emoji。tab 列、pane 標頭與狀態列的徽章仍然顯示名稱的第一個字母。名稱含有句點、冒號或 emoji 的 mod 或 layout 不會再讓 Yuzora 當掉。在 WSL 上，按滑鼠中鍵又能貼上剪貼簿的內容了。agent 會讀你寫在 `~/.config/yuzora/AGENTS.local.md` 的筆記，Yuzora 絕不寫入這個檔案。如果你在 Settings › General 打開了 Herdr 的 Files 與 Changes 面板，它們在大型 repo 裡用的 CPU 少很多，切換 Space 時也跟得上，程式碼也改用你的終端機字級顯示。給 layout 與 mod 作者：layout 的 `link_handlers` 讓 mod 接手終端機裡的 Cmd+點擊，pane 外框的 `veil` 會讓你不在的 pane 變淡，mod 也可以在命令面板加入項目，並用 `pickFiles` 開啟系統的檔案選擇器。Herdr 0.1.17 與 0.1.18 沒有新增預設按鍵，改過 `keys.json` 的人不用補任何東西。

### 修正

- Files：在沒有 `sh` 的 Windows 機器上的遠端 Space，側欄可以列出資料夾、依名稱找檔案，並以唯讀方式開啟檔案與圖片。它透過 Windows PowerShell 讀取那台機器。以前側欄在那裡連一個資料夾都列不出來。

### 已知限制

- Files：在沒有 `sh` 的 Windows 機器上，Files 只能讀取。存檔、New file、New folder、Rename、Paste、Duplicate 與 Move to Trash 在那裡都會被拒絕，檔案一律以唯讀方式開啟。
- Files：在這種機器上，超過 260 個字元的路徑可能打不開。Yuzora 不使用 Windows 為長路徑準備的 `\\?\` 寫法。
- Files：在這種機器上，依名稱找檔案不會用 ripgrep。在你信任的 Git repo 以外，或那台機器沒有 Git 時，結果會包含被忽略的檔案，搜尋結果也會註明。
- Files：PATH 上有 `sh` 的 Windows 機器（例如裝了 Git Bash）仍然透過 `sh` 讀取，和 0.1.3 一樣。
- Git 模式與模板：只有 Files 會透過 PowerShell 讀取。Git 模式與模板在其他機器上仍然執行 `sh`，和 0.1.3 一樣。
- Files：讀取沒有 `sh` 的 Windows 機器這件事，只在 Windows CI runner 上執行過它的 PowerShell 腳本。沒有人透過 herdr-core 在實體的 Windows 機器上試過。
- 語法顏色：`.aspx`、`.cshtml` 與 `.razor` 只以 HTML 上色。Visual Basic、Vue、Haskell、OCaml、Objective-C、Terraform、GraphQL、Julia 與 Groovy 的檔案打開時仍然沒有顏色。
- 更新：安裝這次更新之前，0.1.3 會把 Herdr 0.1.4 的說明（agent 的優先排序、釘選與摺疊）當成這次更新的說明。Herdr 有自己的版號，0.1.3 把 Herdr 的 0.1.4 條目當成了這一版。更新之後，Settings › Updates 的 What's new 顯示的就是這一版的說明。從 0.1.4 起，Yuzora 只顯示自己的條目。
- 0.1.3 的已知限制仍然適用。

### 安裝說明

- 0.1.0 到 0.1.3 會自己更新到 0.1.4，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。0.1.3 在結束或重新啟動之前會詢問未儲存的變更。更早的版本不會，請先存好檔案，再結束或重新啟動它們。
- **Windows 上的 0.1.0 到 0.1.3：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.4 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.4，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.4-linux-x86_64.tar.gz` 與 `yuzora-0.1.4-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.3] - 2026-11-18

關閉、結束 App 或套用更新會丟掉未儲存的變更時，Yuzora 會先問你。Files 側欄可以複製、貼上與再製，遠端 Space 也能移到垃圾桶。Mods 與 Templates 合併成一個設定頁，可以從 GitHub 或 herdr.dev 的連結安裝 mod 與 layout。CPU 與記憶體 chip 會出現在每個有狀態列的 layout。Yuzora 跟上了 Herdr 0.1.16。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 到 0.1.2 會自己更新到 0.1.3，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.3，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **丟掉未儲存的變更之前，Yuzora 會先問你。** 檔案有未儲存的變更時，關閉它所在的 pane、tab 或 Space、關閉視窗、結束 App，或重新啟動套用已下載的更新之前，Yuzora 都會先開一個對話框，讓你選 Save、Don't Save 或 Cancel。Enter 是 Save，Esc 是 Cancel。檔案存不了的時候，對話框不會關，原因寫在檔名下方。同一個檔案開在兩個 pane 時，關掉其中一個不會詢問。Space 還在詢問時，Remove worktree 不會刪除任何東西：先回答對話框，再到 Remove worktree 按一次 Enter。
- **Files 側欄可以複製、貼上與再製。** 在檔案或資料夾上按右鍵，選 Copy、Paste 或 Duplicate。Paste 會把複本放進你按右鍵的資料夾，或放在你按右鍵的檔案旁邊；Duplicate 則放在原本的項目旁邊。名稱已經被用掉時，`notes.txt` 的複本會依序取名為 `notes copy.txt`、`notes copy 2.txt`，不會蓋掉任何東西。複本要完整做好才會出現，複製失敗也不會留下任何東西。連結複製後仍然是連結。在 macOS 上，複本會保留 Finder 標籤、其他延伸屬性與隔離標記。Copy 的內容只記在 Yuzora 裡，不會放到系統剪貼簿，而且 Paste 只能貼在複製來源的那台機器上。
- **遠端 Space 也能 Move to Trash。** 在其他機器上，Yuzora 會用那台機器的 `gio trash` 或 `trash` 指令；兩個都沒有時，就把檔案搬進你在那台機器上家目錄的垃圾桶（`~/.local/share/Trash`），並附上檔案管理員還原時需要的資訊。它絕不會直接刪除檔案。
- **可以從連結安裝 mod 與 layout。** Settings › Mods & Templates 的 Install from link… 接受 `owner/repo`、GitHub 網址，或 herdr.dev/mods、herdr.dev/layouts 的頁面。GitHub 網址可以指定分支、tag 或 commit 與資料夾（`…/tree/<ref>/<資料夾>`）。檔案一律從 GitHub 下載，不會從 herdr.dev 下載，下載後會先列出 repo、分支、資料夾與 commit。在你按下「I trust it: install」之前，什麼都不會安裝。
- **每個有狀態列的 layout 都有 CPU 與記憶體 chip。** 以前只有 Yuzora 自己的 layout 有。現在它在 `main` 狀態列的最右端（指令提示的右邊）、`win98` 工作列的最右端，以及你自己底部有狀態列的 layout 裡。它會配合狀態列的外觀，點一下照樣打開明細。沒有狀態列的 layout（例如 `terminals`）不顯示 chip。隱藏狀態列時 chip 也一起隱藏。不會寫入你的 layout 檔。

### 變更

- Mods 與 Templates 合併成一個設定頁「Mods & Templates」，分成 Mods、Layouts、Templates 三個分頁。原本開啟 Templates 頁的指令（例如 `app.settings {"section": "templates"}`）現在會開到 Templates 分頁。執行 `tab.new --mod yuzora-settings-templates` 的腳本要改成 `--mod yuzora-settings-mods --props '{"tab":"templates"}'`。如果你改過舊的 Templates 頁，你的版本會保留下來，成為你自己的一頁，上述指令也會開到它。
- **跟上 Herdr 0.1.16。** macOS 的選單列多了 File、Edit、View、Window 與 Help 選單，Cmd+M 把視窗縮到最小，Cmd+A 全選終端機裡的文字。Settings 可以調整終端機的字重、行高、字元寬度與捲動速度。在 `settings.json` 寫 `"copy_on_select": false` 可以關掉選取即複製。放大（zoom）一個 pane 時，鍵盤輸入也會跟著到那個 pane。反覆編輯 mod 不會再讓所有 mod 壞掉。pane 放大時也能用 pane 導覽鍵，放大會跟著你到下一個 pane。macOS 上按滑鼠中鍵不再貼上；Linux 上會貼上你最後選取的文字。用套件管理工具安裝的 herdr-core 不再由 App 更新，有新版時 Settings 會告訴你。如果你在 macOS 上改過 `keys.json`，請自己加上 `"cmd-m": "window.minimize"` 與 `"cmd-a": "terminal.select_all"`。

### 修正

- Files：檔案在磁碟上被刪除時，它的 pane 會提供 Save it again。Yuzora 看到檔案被刪除之後，如果檔案又被放回原處，Save it again 不會再蓋掉它，而是和其他在磁碟上改過的檔案一樣，當成已變更處理。

### 已知限制

- 未儲存的變更：系統送出的結束會直接關掉 Yuzora，不會詢問，未儲存的變更也會遺失。macOS 上包括從 Dock 或 App 切換器結束、登出與關機；Windows 上包括登出與關機。選單列的 Quit Yuzora 與 Cmd+Q 會詢問。
- 未儲存的變更：agent、腳本與 `yuzora do` 關閉 pane、tab 與 Space 時不會詢問。被它們關掉的 pane 裡的檔案，未儲存的變更會留在記憶體裡，你下次結束 App 時會被問到。它們執行的結束、更新或關閉視窗也不會詢問，Yuzora 結束時這些變更就會遺失。在 macOS 上，它們關掉視窗之後，你自己按 Quit 也不會詢問。
- 未儲存的變更：對話框開著的時候，再一次的關閉或結束會被略過。回答對話框之後再做一次。
- Files：Copy、Paste 與 Duplicate 目前只在右鍵選單裡，還沒有快捷鍵。
- Files：自己沒有寫入權限的資料夾（mode 0555）不能複製，本機與其他機器都一樣。在 macOS 與 Linux 上，本機的複製會拒絕連同自己超過 64 層的資料夾（「Too many folders inside each other」）。
- Files：Yuzora 在複製途中結束，或其他機器上的複製被中止而且清不掉時，目標資料夾裡可能留下一個隱藏的 `.yuzora-save-…` 資料夾。第二種情況 toast 會告訴你。
- Files：在其他機器上，`gio trash` 與 `trash` 都沒有或都搬不了檔案時，Move to Trash 不會搬和家目錄垃圾桶不在同一顆磁碟上的檔案（「The trash is on another disk」）。在那台機器上的複本，保留的是它的 `cp -RP` 會保留的東西。在 Linux 上，本機的複本只保留內容與權限，不保留延伸屬性。
- Settings：Install from link 會把名稱帶 `/` 的分支（例如 `feature/x`）讀成分支 `feature` 加上資料夾 `x`。這種分支請改用 commit 的網址（`…/tree/<commit>/<資料夾>`），預設分支則可以用 `…/tree/HEAD/<資料夾>`。搬移或改名過的 repo 不會自動跟過去，請用它的新網址。
- Settings：更新前開在 tab 裡的舊 Templates 頁，更新後會顯示載入失敗。請關掉它，改開 Settings › Mods & Templates。
- Windows：本機的 Copy、Paste 與 Duplicate、Install from link，以及未儲存變更的對話框，都只有為 Windows 建置過，沒有任何測試或人在 Windows 上跑過。
- 資源 chip：它佔狀態列 150px，視窗窄時狀態列自己的項目會先被切掉。只有分頁區下方最後一個、高度不超過 56px 的 mod 列才算狀態列；底部的列比較高、是 stack 或是一排 block 的 layout 不會有 chip。你自己複製的 `win98` layout 開 Large Fonts 時，zoom 小於 1 就沒有 chip，因為 win98 會寫入較高的工作列。停靠在狀態列下方的 mod 會把 chip 拿走，太高時就沒有 chip。
- 0.1.2 的已知限制仍然適用。

### 安裝說明

- 0.1.0 到 0.1.2 會自己更新到 0.1.3，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。更新前的版本還不會詢問未儲存的變更，請先存好檔案，再結束或重新啟動它。
- **Windows 上的 0.1.0 到 0.1.2：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.3 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.3，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。Tauri 版的原始碼在 0.1.2 之後已從本 repo 移除，留在 git 歷史裡（tag `v0.1.2`）。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.3-linux-x86_64.tar.gz` 與 `yuzora-0.1.3-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.2] - 2026-11-13

Git diff 的程式碼有顏色了，可以逐字元選取文字，只有一側有的行與只改空白的地方也標得更清楚。Git 模式的反應變快。檔案的分頁顯示檔案自己的圖示。Yuzora 以外的顏色主題不再在側邊欄旁畫出洋紅色的線。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 與 0.1.1 會自己更新到 0.1.2，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.2，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **Git diff 的程式碼照編輯器的規則上色。** 並排與合併檢視、深色與淺色主題都適用。切換主題時，開著的 diff 會跟著換色。
- **Git diff 可以逐字元選取文字。** 從任一個字元拖到另一個字元，可以跨行，Copy 複製的就是選取的文字，tab 原樣保留。以前只能整行選取。從行號開始拖曳仍然選取整行。點行號挑行、右鍵選單與整行複製照舊。

### 變更

- Git diff 並排檢視：只有一側有的行，對面空白的那一半改用該變更的顏色，比變更行淡一階，和 JetBrains IDE 一樣。以前是灰色。
- Git diff：只改空白的地方（例如 tab 換成空格、多一個空格）會在行內標出。Whitespace 設成 Trim 或 Ignore 時，該設定忽略的空白不標。
- 檔案的分頁顯示檔案的圖示，和 Files 側欄給它的圖示相同，不再顯示 Space 的徽章。終端機、agent 與其他工具的分頁維持徽章。
- Git 模式變快。暫存、取消暫存、捨棄與提交在每次寫入 index 之後，不再重新檢查資料夾的 Git 設定。在一台 Mac 上用一個大型 repo 量測：提交連同檢查從約 290 ms 降到約 130 ms，檔案歷史的前幾列從約 440 ms 降到約 130 ms，在 Yuzora 外面改的檔案從約 315 ms 降到約 65 ms 就顯示。

### 修正

- 使用 Yuzora layout 時，換成 Yuzora 以外的顏色主題，側邊欄旁不再出現洋紅色的線，資源用量 popover 也能正常打開。
- Git：包含 untracked 檔案的 stash 會把它們從工作樹拿走，pop 時再放回來。以前檔案留在原地，pop 因為不能覆寫它們而失敗，stash 也留著。Smart checkout 用的就是這種 stash，所以只要有 untracked 檔案，每次切換分支都會留下一個「yuzora: smart checkout of …」的 stash。stash 的「Keep index」會保留 index。以前它在變更已經 stash 之後才失敗。
- Git：macOS 啟動資料夾監看比較慢的時候，開啟 repo 不再跟著等上好幾秒。
- Git：信任資料夾之前的檢查，現在看得到 index 項目帶有 git 自己不會寫出的 mode 位元的 submodule。這種 index 來自 git 以外，例如解開的壓縮檔。

### 已知限制

- Git：在大型 repo 上還有三個操作超過 250 ms，時間花在 git 本身。它們是 blame（約 330 ms）、在首屏之後載入整張分支圖（約 470 ms），以及帶著未提交的變更跨很多個 commit 切換分支（約 700 ms）。
- Git diff：開啟非常大的檔案的 diff 會比 0.1.1 慢，因為上色要把兩側整份讀過。
- Git diff 合併檢視：從一行第一個字元之前開始的選取，會連同該行的 − 或 + 標記一起畫上選取色。
- 0.1.1 的已知限制仍然適用。

### 安裝說明

- 0.1.0 與 0.1.1 會自己更新到 0.1.2，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。
- **Windows 上的 0.1.0 或 0.1.1：** 如果你是在 beta 上覆蓋安裝，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.2 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.2，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.2-linux-x86_64.tar.gz` 與 `yuzora-0.1.2-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.1] - 2026-11-12

修正版。Git 的分支 popup 重新列出動作、分支與 tag，Pull 找得到了；設定多了 Database 頁，可以改列數上限；數量是 1 的時候大部分改用單數。0.1.1 是 Windows 上的 Yuzora 第一個自己安裝的更新。

> **升級前請先看。** macOS、Linux 與 Windows 上的 0.1.0 會自己更新到 0.1.1，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.1，這兩種情況都請手動下載安裝程式。詳見下方〈安裝說明〉。

### 新增

- **Settings › Database 可以設定每個結果保留幾列。** 查詢或讀取資料表時，讀到這個列數就停止。預設是 100,000，可以設成 100 到 5,000,000。下一次查詢或讀取資料表時套用新的值。以前要自己改 `settings.json`。

### 修正

- Git：從 Git 側欄的分支按鈕打開的分支 popup，會列出動作（Update project、Pull…、Fetch、Push…、New branch… 等）以及分支與 tag。以前只看得到搜尋框。Pull 沒有其他按鈕，所以完全按不到。清單比 popup 長的時候，在 popup 裡捲動。
- Git：在 Git 側欄的 repo 選擇器裡，還沒按方向鍵就按 Enter 時，不再丟掉你釘選的 repo。釘選的 repo 不在清單上時會這樣，可能是它讀不到，或清單在它之前就被截斷。現在選擇器會關閉，釘選保留。
- Git diff：右鍵選單的某一項失敗時（例如複製沒有成功），選單會關閉，並用 toast 說明原因。以前錯誤畫在選單裡的一列，被 popup 的高度切掉。
- 資料庫：pane 的 SQL 分頁還有你執行中的陳述式時，在側欄點另一張資料表會先詢問。可以讓它繼續執行，或停止它並開啟資料表。以前會不問就停止，在 SQL Server 上這會讓它的交易 rollback。
- 更新：更新裝不上時，Settings › Updates 只在那一版還在等待安裝時說明原因。以前下載了更新的版本之後，舊的原因還留在頁面上。啟動時的失敗，會算在之後 Yuzora 第一個找到的待安裝版本上。
- macOS：應用程式選單的名稱是 Yuzora，項目是 Hide Yuzora 與 Quit Yuzora，命令面板是 Quit Yuzora。以前寫的是 Herdr。在命令面板輸入「herdr」仍然找得到這一項。
- 數量是 1 的時候，大部分改用單數：狀態列的「1 pane · 1 Space」與「1 agent」、Git 的「1 change」與「1 commit to push」、Database 的「1 row affected」，以及各個 Git pane 提示裡的「1 file has conflicts.」。
- 999,500 到 999,999 的數量不再寫成 `1000k`。Git 側欄的行數寫 `999k`，Database 側欄的列數寫 `1M`。

### 已知限制

- Git：分支 popup 的清單用滾輪或觸控板捲動，不顯示捲軸，和 repo 選擇器一樣。用上下方向鍵移動時，反白的列不會自動捲進畫面。
- 還有三處數量是 1 時仍是複數：rebase 停下來時的「1 files have conflicts.」、Git 側欄提交檢查的「1 files still have conflicts.」，以及 merge pane 的「1 conflicted files」。
- 0.1.0 的已知限制仍然適用。

### 安裝說明

- 0.1.0 會自己更新到 0.1.1，macOS 與 Linux 上的 beta.2 到 beta.4 也會。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。
- **Windows 上的 0.1.0：** 這是 Yuzora 在 Windows 上第一個自己安裝的更新。如果你是在 beta 上覆蓋安裝 0.1.0，之後還沒重新開機過，這次更新可能會先失敗一次：beta 版啟動的背景程式（herdr-core）還握著 Yuzora 的安裝資料夾。Settings › Updates 會說明這個原因。請重新開機，或在 Yuzora 以外的終端機執行 `hc server stop`（它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣），再重新啟動 Yuzora。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新。它可能會顯示 `Herdr 0.1.1 is ready`，但按 Restart 不會安裝。請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案）。裝完請重新開機一次，原因同上一條。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.1，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.1-linux-x86_64.tar.gz` 與 `yuzora-0.1.1-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過，所以 Windows 上從 0.1.0 更新到 0.1.1 只在 CI runner 上跑過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上。

## [0.1.0] - 2026-11-12

以 herdr-app 為基底的新 Yuzora 第一個正式版。Files 可以在其他機器上編輯、新增與重新命名檔案，開檔改開在自己的 tab；Git 切換專案更快，diff 左右各半、可以複製；Database 的資料表編輯可以存檔；對話框、popup 與 toast 會淡入。從 0.1.0 起，Windows 上的 Yuzora 會自己更新。

> **升級前請先看。** macOS 與 Linux 上的 beta.2 到 beta.4 會自己更新到 0.1.0。Windows 上的 beta 無法自己更新，Tauri 版（v0.0.19、0.1.0-beta.1）也不會提供 0.1.0，這兩種情況都請手動下載安裝程式。Tauri 版的設定與資料不會搬過來。詳見下方〈安裝說明〉。

### 變更

- **開檔改開在自己的 tab。** 在 Files 點檔案、搜尋結果或剛建立的檔案，會在目前 tab 之後開一個新 tab。已經開著的檔案會直接切過去，重新啟動後還原出來的 tab 也一樣。要像以前一樣分割目前的 tab，請在檔案上按右鍵選 Open to the Side。在 Files 重新命名圖片時，它的 pane 會換成新名稱。
- **跟上 Herdr 0.1.15。** 終端機的列高和 Ghostty 一樣，同樣大小的視窗放得下更多列。macOS 上可以把檔案和截圖拖進終端機。終端機大量輸出時不再卡住整個視窗。tab 很多時，tab bar 會捲到目前的 tab。Spaces 側欄在大型 repo 裡立刻把 worktree 分組。

### 新增

- **在其他機器的 Space 編輯並儲存檔案。** 遠端 Space 的檔案不再一律唯讀。存檔會一次換掉原檔，保留權限與擁有者。開啟之後檔案在那台機器上被改過的話，會顯示衝突，不會蓋掉。存檔需要那台機器有 `sh`，而且兩邊的 herdr-core 都要 0.1.19 以上。超過 8 MiB 的檔案不能在遠端存檔，8 到 16 MiB 的檔案以唯讀開啟。存檔保留不了擁有者或群組的檔案，以及只能透過 ACL 或附屬群組寫入的檔案，也會以唯讀開啟。
- **在其他機器的 Space 新增檔案、新增資料夾與重新命名。** Files 側欄的工具列、右鍵選單與按鍵，在遠端也能新增與重新命名，做法和本機一樣。名稱已被檔案、資料夾或連結佔用時，會以「already exists」拒絕，不會取代任何東西。只改大小寫的重新命名，在不分大小寫的檔案系統上可以成功。新建的檔案與資料夾，權限和那台機器自己用 `touch`、`mkdir` 建立的相同。開著的文件若是被改名的檔案，或在被改名的資料夾底下，會連同未存的修改移到新路徑，下一次存檔就寫到那裡。遠端刪除還不能用。
- **從 Git diff 複製。** 點一列即可選取，Shift＋點另一列可延伸選取。Cmd+C（Windows 與 Linux 是 Ctrl+C）會複製選取的行，內容是檔案原文，保留 tab 與行尾空白，不含行號與 `+`、`-`。並排 diff 的選取屬於你點的那一側。在列上按右鍵可選 Copy、Copy hunk 與 Copy as patch。
- **拖曳選取 diff 的列。** 在一列的文字上按下並拖過其他列即可選取，選取屬於按下的那一側。指標停在列表上緣或下緣附近時，列表會自動捲動。Cmd+C 複製選取的內容。
- **對話框、popup 與 toast 會淡入。** 對話框與 popup 在 120 ms 內淡入並移動 6 px 到定位，toast 則是 160 ms。右側 dock 的選取框會滑到你選的模式，資源用量條會平滑變到新的長度，設定頁的開關會滑動。系統開啟「減少動態效果」時，一律直接出現。在 macOS 與 Windows 上，Yuzora 只在啟動時讀取這個設定。Linux 上這個設定來自 desktop portal，沒有 portal 的 session 一律照常播放動畫。

### 改善

- Files：切換 Space 時不再先出現「Loading files…」。看過的資料夾會立刻顯示上次的樹，展開的資料夾與選取都保留，並在背景重新讀取；沒看過的資料夾在 Git 回應之前就先列出檔案。用每次呼叫都多加 100 ms 的模擬遠端機器量測，切回它的 Space 到樹出現的時間，從 927 到 968 ms 降到 130 ms 以內（debug build，畫面約每 60 ms 取樣一次）。
- Git：切換專案後，Git 模式在下一個 frame 就跟上。以前每秒才檢查一次，中間還會先出現空白的「Reading the repository…」。看過的 repo 會立刻顯示上次的狀態，在同一個 repo 裡 `cd` 也不會重置清單。在兩個看過的本機專案之間切換，從 153 到 1047 ms（14 次）降為 82 到 101 ms（7 次）（debug build，畫面約每 60 ms 取樣一次）。狀態列的分支也會立刻跟上，不再每 2 秒才更新。
- Database：開表時，列不再等表的結構資訊才出現，結構資訊每次開表也只讀一次（以前讀兩次）。在來回 50 ms、連線已經開著的情況下，500 列的表第一批列在 PostgreSQL 是 116 ms、SQL Server 是 67 ms，以前是 341 ms 與 354 ms（debug build，中位數）。沒有延遲的資料庫上感覺不出差別。在主鍵讀回來之前按 Stop，會立刻結束載入，已讀的列保留為唯讀。開表途中欄位被改過的資料表也會以唯讀開啟。

### 修正

- Files：右鍵的 Rename…、New file…、New folder… 會立刻顯示輸入框，不再出現「This view could not be re-rendered」。新增檔案、新增資料夾、重新命名或移到垃圾桶失敗時，通知會先寫原因，例如「notes.txt already exists」。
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
- SSH：修改 Yuzora 自建主機的位址、port、使用者或跳板主機之後，它會成為一台新的主機，Yuzora 會結束到舊位址的連線與它的 tunnel，存著的密碼跟著過去。屬於舊位址的 SFTP pane、傳輸與開啟編輯的檔案會回報沒有這台主機，請從新的主機重新開啟。以前 SFTP 會繼續在舊的伺服器上操作，清單卻顯示新的位址。
- Windows：從開始功能表捷徑啟動的 Yuzora 可以自己更新。以前用這種方式啟動時，更新一定失敗。更新裝不上時，Settings › Updates 會說明原因與該怎麼做，按 Restart 會出現一則通知，點下去就開那一頁。Windows 上還在用 beta 的人，請先看下方〈安裝說明〉。
- 更新：更新提示改寫 `Yuzora <version> is ready`，不再是 `Herdr <version> is ready`。從 beta 更新到 0.1.0 時看到的仍是舊字樣。

### 已知限制

- Files：切回 Space 時，樹會從頂端開始顯示，不會保留捲動位置。
- Files：遠端 Space 裡，Files 側欄讀 Git 狀態仍要對那台機器依序呼叫四次，所以 Git 標記會比樹晚出現。
- Git diff：Copy as patch 一律把檔案模式寫成 100644，所以新增的可執行檔或符號連結，套用後會變成一般檔案。含非 UTF-8 位元組的檔案，patch 可能套不上，通知卻顯示已複製。`diff.renames=copies` 時，來源檔也被修改的 copy 會寫成 rename。在最後一行沒有換行的 CRLF 檔案加行時，補上的行尾是 LF。
- Settings 對話框、歡迎畫面、What's new 與 dock 的抽屜視窗出現時不會淡入，關閉任何東西也沒有動畫。
- Git：merge pane 的 Edit 會把區塊裡的 tab 顯示成四個空白，按 Use 也會照這樣寫入。需要保留 tab 的檔案（例如 Makefile），請改選其中一側，或用編輯器修改檔案。
- SFTP：重試的傳輸，或是再傳一次到同一個目的地，會從 `.part` 檔的大小接續，不比對內容，和 OpenSSH 的 `reget`、`reput` 相同。來源在傳輸中斷後改過，或主機已經改指到另一台伺服器的話，請先刪掉 `.part` 檔。
- Database：同一個 pane 的 SQL 分頁有沒結束的交易時，可能擋住這個 pane 的資料表。SQL Server 上，資料表會一直等到你按 Stop。SQLite 上，約 5 秒後存檔失敗。請先按 Stop，再到 SQL 分頁執行 COMMIT 或 ROLLBACK。
- Database：一個 pane 現在最多用三條連線：SQL 分頁、資料表，以及計算總列數時的那一條。連線數上限很緊的登入上，SQL 分頁或資料表可能失敗並顯示「too many connections」。
- Database：伺服器在存檔時改過的值（四捨五入或定序轉換），表格裡仍顯示你輸入的樣子。
- Database：沒有儲存密碼的連線，重新啟動後側欄只會說缺少密碼，不會詢問。重新連上之後，原本開著的 pane 要按 Run 才會載入。
- Database：還不支援經由 SSH tunnel 連線。設定了 tunnel 的連線會回傳錯誤，不會改成直接連線。
- Database：開表之後、存檔之前，欄位被改名或兩個欄位互換名稱的話，存檔可能寫到錯的欄位。欄位可能變動時，請先重新整理資料表再編輯。
- Database：SQL Server 上，`rowversion` 欄與 temporal 資料表看得見的 period 欄看起來可以編輯，改了之後存檔會被伺服器拒絕。
- Database：沒有在 Azure SQL、Always Encrypted 欄位、CLR 使用者定義型別與 memory-optimized 資料表上驗證過。
- 依賴套件：`tokio`、三個 `zstd` crate 與 `rusqlite` 已升到安全公告指定的版本。`rusqlite` 0.41.1 內建 SQLite 3.54.1（RUSTSEC-2026-0459）。`rsa` 0.10.0-rc.18（Marvin 計時攻擊公告，RUSTSEC-2023-0071）與 `crypto-bigint` 0.7.5 維持原版本，目前沒有紀錄到修正版。SSH 用它們處理 RSA 金鑰與只提供 RSA 的主機。
- Files：在其他機器上存檔逾時的話，檔案旁邊可能留下名為 `.yuzora-save-<hex>` 的資料夾，裡面是新的內容。Files 與搜尋不會列出它，但 `git status` 會，`git add -A` 也會把它加進去。Yuzora 不會自動刪除它。確認沒有存檔正在寫那個資料夾之後，在那台機器上用 `rm -r` 刪掉。
- Files：tab 的名稱是開檔當時的檔名，檔案重新命名後也不會跟著變。tab 開著時被重新命名的檔案，重新啟動後那個 tab 會顯示「Can't open this file」，請從 Files 再開一次。
- Files：在其他機器上重新命名資料夾時，如果那台機器的 `mv` 是沒有 `--no-copy` 的 GNU coreutils（8.32，例如 Ubuntu 22.04），就需要那台機器有 `perl`。沒有的話，檔案系統只能用複製來完成的改名，會在新名稱留下一份複製。Yuzora 會回答「already exists」或說資料夾被複製或被換掉，舊資料夾可能還在。

### 安裝說明

- macOS 與 Linux 上的 beta.2 到 beta.4 會自己更新到 0.1.0。Yuzora 啟動 10 秒後檢查一次，之後每小時一次，下次重新啟動 Yuzora 時套用。
- **Windows 上還在用 beta（0.1.0-beta.2 到 beta.4）的人：** beta 版在 Windows 上無法自動更新，請先完全關閉 Yuzora，再從這個 release 下載 `Yuzora-windows-x64-setup.exe`，直接執行覆蓋安裝（beta 還開著時，安裝程式可能無法取代它的檔案），裝完請重新開機一次。beta 版啟動了一個背景程式（herdr-core），它還握著 Yuzora 的安裝資料夾，會讓 0.1.0 之後的第一次自動更新失敗，直到它結束為止；重新開機會結束它，裡面的終端機也會一起結束。不想重新開機的話，可以在 Yuzora 以外的終端機執行 `hc server stop`：它會結束所有終端機與裡面執行的 agent，和重新開機的損失一樣。從 0.1.0 起，Yuzora 會自己更新。
- 0.1.0 的更新清單刻意不列 Windows。Windows 上的 beta 無法安裝更新，列了只會讓它顯示一個永遠裝不上的更新。請照上一條手動安裝 0.1.0。
- Tauri 版（v0.0.19、0.1.0-beta.1）不會提供 0.1.0，請自行下載安裝。這是另一個 App，Tauri 版的設定與資料不會搬過來：資料庫連線、SSH 主機與設定要重新設定。Tauri 版的檔案原封不動，重新安裝 Tauri 版就能回去用。新 App 沒有 Browser、Companion 與 AgentZone，編輯器也沒有 LSP。Windows 的安裝程式會詢問是否移除舊版的全機安裝。
- macOS App 僅支援 Apple Silicon，請下載 `Yuzora-macos-aarch64.dmg`。App 只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下。到「系統設定 › 隱私權與安全性」按「強制打開」，或在終端機執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`。只對從本 repo Releases 下載的 DMG 這樣做。更新之後，macOS 可能會再詢問一次麥克風、相機或資料夾的存取權限。
- Windows 的 `Yuzora-windows-x64-setup.exe` 是免系統管理員權限的個人安裝程式。Authenticode 尚未啟用，SmartScreen 可能出現警告，請點「其他資訊 › 仍要執行」。
- Linux（實驗性）提供 `yuzora-0.1.0-linux-x86_64.tar.gz` 與 `yuzora-0.1.0-linux-aarch64.tar.gz`，解開其中一個後執行 `yuzora/install`。
- 這個版本在實體 Mac 上手動驗收過。Windows 與 Linux 只有 CI runner 上的自動化檢查（Windows 是安裝、更新兩次與解除安裝，Linux 是執行 `install`），沒有人在實體的 Windows 或 Linux 機器上試過。
- 需要 herdr-core 0.1.11 以上。沒有安裝時，第一次開啟的畫面會提供安裝。在其他機器上存檔需要兩邊的 herdr-core 都是 0.1.19 以上，較舊時存檔會被拒絕，並提示更新。

## [0.1.0-beta.4] - 2026-11-10

工具移到右側 dock，左側改用 Herdr 原生的 Spaces 與 Agents，並同步官方 herdr-app 到 v0.1.14。

### 新增

- **右側 dock。** 有側邊 panel 的 layout（main，以及預設的 yuzora）會在 panel 旁多一條 40px 的模式列，放 Files、Git、Database、SSH；沒有 panel 的 layout（terminals、win98、自訂）則在右緣有抽屜，點模式就在 window 裡開啟。切換 Space 時，開著的模式保持不動；換 layout 也不會再讓 Yuzora 的功能消失。
- **左側改用 Herdr 原生的 Spaces 與 Agents。** 預設的 yuzora layout 左側現在是 Herdr 原生的 Spaces 與 Agents 清單（左上角顯示「Herdr」），Files、Git、Database、SSH 移到右側 dock。在 Yuzora 設定的 Space 顏色會顯示在左側清單的頭像上。改過 `yuzora.json` 的使用者會保留舊版並命名為 `yuzora-edited`；沒改過的會自動換成新版。
- **每個 layout 可設定 dock，啟動時也可指定。** 設定 › Mods › Layouts 可讓每個 layout 把右側 dock 設為 Auto、Drawer 或 Off，優先於 layout 檔自己的設定。設定 › General › When Yuzora opens 可指定啟動時 dock 開在 Files、Git、Database 或 SSH，或維持收起。
- **`Cmd+Alt+B`（macOS）／`Ctrl+Alt+B` 開關右側 dock。** 沒改過的 beta.2、beta.3 `keys.json` 會自動更新成新的預設（包含 Herdr 的終端搜尋 Cmd/Ctrl+F）；改過的不會動，請自行加上 `"cmd-alt-b": "yuzora-modebar.toggle"`（或 `ctrl-alt-b`）。
- **同步官方 herdr-app v0.1.14。** herdr-core 連線錯誤會顯示原因並可重試、新增終端搜尋（Cmd/Ctrl+F）與捲動指令、pane 有捲軸、mod 可用 `pane.swap`，Add machine 也改為告知要執行的指令。herdr-core 的需求不變（0.1.11 以上、generation 1）。v0.1.14 有一步沒有沿用：更新後下載 Herdr 的 core 安裝腳本並直接執行，把仍是單一執行檔的 herdr-core 補成 Herdr Core app。Yuzora 不會自行執行下載來的腳本；需要的話請自己執行官方的 herdr-core 安裝程式。

### 修正

- Git：開著的 repo 的 `.git` 不見時，fetch、push、status 等 Git 指令不會再往上找到外層的 repo 並在那裡執行。往上搜尋由 `GIT_CEILING_DIRECTORIES` 擋住；上一層路徑含 `:` 或 `;`、無法設定 ceiling 時，每個指令執行前會先問 Git 找到的是哪個 repo，不是這個就拒絕。Git hook 不會多繼承 `GIT_DIR`。
- Git Log：極長的 commit 訊息在較慢的機器上，不會再被 render 時間上限中斷（改成每個段落一個文字元素）。

### 已知限制

- 抽屜 window 裡，Files 的「顯示隱藏檔」設定每次開啟 window 都會重置。
- README 的截圖仍是舊版的左側，之後會重拍。

### 安裝說明

- beta.3 不會自動更新到 beta.4（beta 版只會更新到正式版）。請到 GitHub 的 `v0.1.0-beta.4` Pre-release 自行下載，直接覆蓋安裝在 beta.3 上。
- macOS App 僅支援 Apple Silicon，只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下：到「系統設定 › 隱私權與安全性」按「強制打開」（或執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`）。
- Windows 使用免系統管理員權限的 NSIS 安裝程式 `Yuzora_<version>_x64-setup.exe`。Authenticode 尚未啟用，可能出現 SmartScreen 提示。
- Linux（實驗性）提供 x86_64 與 aarch64 的 `yuzora-<version>-linux-<arch>.tar.gz`，解開後執行 `yuzora/install`。只通過 CI，尚未實機試過。
- beta.2 的已知限制仍然適用。

## [0.1.0-beta.3] - 2026-11-05

修正 beta.2 的問題（以 Windows 為主），並讓大型資料夾與遠端機器上的 Git、Files 更快。

> **介面只剩英文，語言設定已移除。** beta.2 是最後一個有中文介面的版本：從 beta.3 起，App 內所有文字（包括 What's new 裡的更新說明）都只有英文。已存的中文設定或語系不會報錯，只是改成英文。README、CHANGELOG 與 release notes 仍有中英兩種版本。

### 變更

- **整個 App 介面只剩英文，語言設定已移除。** 已存的中文設定或語系不會報錯，只是改成英文。README、CHANGELOG 與 release notes 仍有中英兩種版本。
- tab 列移除「新增 pane ▾」選單與兩個分割鈕，側欄移除「下一個 layout」；`layout.switch` 的預設快捷鍵（⌘⇧L／Ctrl+Shift+L）取消，指令面板也隱藏 Next layout。新增 pane 選單現在要用自己綁定的快捷鍵或 `yuzora do yuzora-shell-tabs.new-pane` 開啟，綁定寫法是 `yuzora-shell-tabs.new-pane`（是點，不是冒號）。升級後，`keys.json` 裡舊的預設綁定會被略過。

### 新增

- 同一個 Space 有多個 repo 時，Git 側欄頂端可以選擇要看哪一個：預設跟隨 focus，也可以釘選，每個 Space 記住各自的選擇。找 repo 只看檔案系統，不執行 Git；選中的 repo 照常經過信任關卡。指令是 `yuzora-sidebar-git.pick-repo`。
- Git Log 的詳情可以捲動，也可以拖曳調整上下比例，雙擊恢復預設。詳情現在顯示完整的 commit 訊息（上限 2000 行）。

### 改善

- 檢查資料夾是否需要信任，現在只要一次 Git 呼叫（遠端機器少一次來回），Changes 面板每次 refresh 也只檢查一次，不再是兩次。
- macOS 與 Windows 上，build 寫入 `target/`、`node_modules/` 這類被 ignore 的資料夾時，Files 側欄與面板不再每次都重新載入。
- Windows 上，寫入被 ignore 的資料夾不再因資料夾本身的變動讓面板每批 build 重載一次；資料夾被建立或刪除時仍會顯示。
- 狀態列的 Git 資訊在遠端機器上只要一次來回，不再是三次。
- 遠端機器上，開啟 diff 的來回次數從 5 次（unstaged）或 4 次（staged）降到 2 次，Git log 讀取 refs 也從 3 次降到 1 次：彼此不相依的讀取改成同時發出。
- 在本機執行程式（Git、搜尋、腳本）時不再多等輪詢：`git --version` 這類呼叫在 Windows 上從約 52 ms 降到 29 ms，在 macOS 上從約 53 ms 降到 8 ms。
- 開著的 Git diff 不再因為 repo 裡任何變動就重新載入，只有它自己的檔案（或改名前的檔案）可能變動時才會。
- Git：本機（macOS 與 Linux）尚未信任的資料夾裡，開 diff 與 Files 重新整理不再每次都重新掃描 repo；只要答案來源的檔案沒變就沿用上次結果。遠端機器與 Windows 上的資料夾、有 submodule、設定含 `include` 或 index 是 split／sparse 的 repo，以及放在 FAT、exFAT 或網路磁碟上的 repo，仍每次掃描。

### 修正

- Windows 上執行 Git、檔案與遠端指令時，不再連續跳出 console 視窗。
- tab 列恢復只列出目前 Space 的 tab（與 Herdr 相同），不再列出所有 Space 的 tab。
- Git：並排 diff 的左右兩側現在各自依該側最長的一行決定寬度，新增檔案的內容會直接出現，不再被空白的左欄推到畫面外。
- Git：同時信任兩個資料夾時，兩個都會留在清單裡；正在信任資料夾時執行的 Git 指令，也不會再讀到寫一半的清單。
- Git：資料夾的 Git 設定在 Yuzora 上次檢查之後才多了會執行的程式（例如 Git LFS 的 filter）時，Changes 面板的 diff 與 Commit、worktree 對話框現在會在執行 Git 前再確認一次信任；Files 面板的 Git 標記與搜尋即使用 2.44 以前的 Git，也不會去抓物件。
- Windows：安裝程式詢問移除舊版全機安裝時，改為說明舊版資料會保留、但目前尚不會自動帶入連線與設定。
- Windows：SFTP「編輯」不再於 30 秒後關掉記事本；設定頁可把模板移到資源回收筒、在檔案總管中顯示檔案。
- Windows：編輯器、Markdown、圖片窗格會在檔案於磁碟上變更時重新載入；SFTP 本機面板顯示 `C:\…` 路徑。
- Git 側欄：+／− 數字與按鈕不會再被過長的檔名蓋住，6 位數的行數會縮寫成 `150k`。
- 寫進 app home 的 `herdr.d.ts` 原本把 mod 指令快捷鍵示範成冒號寫法（`mod:command`），照著寫會讓整份 `keys.json` 失效，現在改成點。

### 安裝說明

- beta.2 不會自動更新到 beta.3（beta 版只會更新到正式版）。請到 GitHub 的 `v0.1.0-beta.3` Pre-release 自行下載，直接覆蓋安裝在 beta.2 上。
- macOS App 僅支援 Apple Silicon，只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下：到「系統設定 › 隱私權與安全性」按「強制打開」（或執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`）。
- Windows 使用免系統管理員權限的 NSIS 安裝程式 `Yuzora_<version>_x64-setup.exe`。Authenticode 尚未啟用，可能出現 SmartScreen 提示。
- Linux（實驗性）提供 x86_64 與 aarch64 的 `yuzora-<version>-linux-<arch>.tar.gz`，解開後執行 `yuzora/install`。只通過 CI，尚未實機試過。
- beta.2 的已知限制仍然適用。

## [0.1.0-beta.2] - 2026-11-04

Yuzora 改以 [herdr-app](https://github.com/herdrdev/herdr-app)（Rust、GPUI、libghostty、QuickJS mods）為基底重寫成原生 App。終端機與 agent 改由 herdr-core（`hc`）執行，關掉視窗也會繼續；介面依新設計重做。

### 新增與改善

- 工作區側欄：Spaces／Agents 分頁、每台機器的 scope chip（LED 顯示連線狀態）、「需要注意」區，以及機器 → Space → worktree → agent 的樹；agent 狀態同時以顏色與形狀表示（工作中、需要回覆、完成、閒置）。
- 新增 Space 時先選資料夾（遠端機器輸入路徑並在那台機器上確認），Space 以資料夾命名；同一個資料夾已有 Space 時直接切換過去。
- 混合分割：「＋ 新增 pane」把工具 pane、終端機或 agent 放在目前 pane 的右側或下方，同一個 tab 裡可以混排；tab 列每個 tab 帶 Space 徽章與狀態，agent 需要回覆時 pane 邊框與標頭轉為琥珀色。
- 狀態列顯示 pane／Space／agent 數、需要回覆數、目前分支 ↑↓ 與 HERDR 版本；右下角顯示這台電腦上 Yuzora 的 CPU 與記憶體用量（App、herdr-core 的終端機與 agent、Yuzora 啟動的工具），點擊展開明細。
- Git 以 IntelliJ IDEA Community 為基準、採 staging area 模式：側欄的變更、暫存與 commit，可逐塊與逐行暫存的 diff（開在對話框裡，按「保留」移到 pane），提交紀錄與分支圖、分支、push、三方合併、互動式 rebase、annotate，以及 stash、tag、remote、worktree、submodule、patch。repo 自己的 Git 設定會執行程式的資料夾，在你信任之前，Yuzora 不執行任何可能啟動那些程式的 Git（Git 模式、檔案樹與 Spaces 清單都一樣）。（信任前，Yuzora 自動執行的讀取維持離線；背景 fetch 與你自己按下的 fetch、pull、push 只用 Git 內建的傳輸，不用 remote helper，在設定會執行程式的資料夾也要等信任。背景 fetch 不跑 hook；你自己執行的 Git（例如 commit、push）一般 hook 照常執行。）
- 檔案與編輯器：跟著目前 pane 的 repo 的檔案樹，有 Git 標記與檔案 icon，可以新增、重新命名、刪除到垃圾桶、複製路徑、在 Finder 中顯示；檔名與內容搜尋；14 種語言 tree-sitter 上色的程式碼編輯器（存檔前檢查衝突、尋找與取代、磁碟上的變更即時跟上，有 agent 在改同一個檔案時會提示）；跟著編輯器即時更新的 Markdown 預覽；圖片與 SVG 檢視。repo 的 SVG 在獨立的行程裡畫，有時間與記憶體上限；畫不出來時，圖片 pane 顯示佔位圖和原因，Markdown 預覽顯示佔位圖。
- 資料庫：PostgreSQL、SQL Server、SQLite 連線（密碼存在系統鑰匙圈）、資料庫切換與 schema 樹；資料表 pane 有資料（虛擬捲動表格、排序、複製、編輯儲存格並在單一交易內寫回）、結構（欄位、索引、外鍵、DDL）與 SQL 分頁；SQL pane 可執行多個結果集、取消與查看歷史紀錄。
- SSH／SFTP：列出 `~/.ssh/config`、Yuzora 自建主機與 herdr machines，顯示連線狀態與延遲；首次連線以指紋確認主機金鑰，金鑰變更時警告；SFTP 雙欄傳輸可以拖放、取消、重試、續傳，並保留權限與時間；遠端檔案可用本機文字編輯器開啟，存檔時自動上傳。
- 設定：「一般」頁（語系、主題、字型與大小、縮放、終端機剪貼簿寫入），以及列出各功能設定頁的「Yuzora」分組；隱私頁說明 Yuzora 不收集也不傳送任何資料。
- Agent 模板：在設定裡管理各台機器的 herdr-core 模板（表單編輯、存檔前檢查、移到垃圾桶），並能啟動到指定的 Space 與 tab。
- MOD 管理：列出內建、已修改、複製與個人的 mods 與 layouts 及其錯誤；可複製、檢查、切換或還原 layout，並在顯示信任警告後從資料夾安裝。Yuzora 自己的介面就是 mods，可以複製後修改。
- 深色與淺色主題（yuzora-dark、yuzora-light），預設跟隨系統；介面支援英文與繁體中文。
- 與官方 Herdr 共用 herdr-core：版本不符的畫面改用 Yuzora 的名稱並說明 core 是共用的；core 重新啟動後若變成 Yuzora 不能用的版本，Yuzora 不會接上，並一直顯示原因，恢復後自動重新連線。
- 更新改由本 repo 的 GitHub Releases 提供：每小時檢查，更新清單的簽章與 SHA-256 都通過才會安裝，重新啟動時套用。beta 版只會更新到正式版（0.1.0 以後），不會更新到其他 beta。
- 不再傳送任何使用資料；意見回饋改開 GitHub Issue。
- 命令列程式叫 `yuzora`，不會蓋掉官方 Herdr 的 `herdr-app`。

### 已移除

- Browser、Companion（手機遠端控制）與 AgentZone 不在 beta.2；編輯器不提供 LSP。

### 已知限制

- beta.1 的資料不會自動搬過來：資料庫連線、SSH 主機與設定需要重新設定；beta.1 的檔案原封不動，回到 beta.1 仍可使用。
- Git：模式列的 Git 變更數與狀態列的 Git 摘要，要先打開過一次 Git 模式才會開始更新；遠端機器上的 repo 沒有檔案監看，Yuzora 以外的變更約 25 秒內才會反映；信任資料夾只管 Yuzora 自己執行的 Git；終端機裡執行的程式（包括 agent）不受影響。
- 資料庫還不能經由 SSH tunnel 連線；遠端機器上的檔案在這一版只能瀏覽與唯讀開啟。
- beta 版不提供更新通道設定，只會更新到正式版。（正式版可在 `~/.config/yuzora/yuzora/settings.json` 的 `update.channel` 改成也收 Pre-release，設定頁還沒有選項。）
- app home 已經有 layout 時（例如用過開發版），不會自動加入新的介面元件（例如右下角的資源用量），要重設 layout 才會出現。
- 和 Herdr 同時使用時，在任一邊關閉收養來的 Space、tab 或 pane，會結束那邊的終端機；只要任一個 App 開著，`hc server stop` 後 core 會在一秒內重新啟動。
- Windows 的遠端模板、垃圾桶與 SSH agent，以及 Windows、Linux 上與 Herdr 共用 core 的行為，只通過 CI 編譯與測試，尚未實機驗證。

### 安裝說明

- macOS App 僅支援 Apple Silicon，只有 ad-hoc 簽章，沒有 Apple Developer ID 簽章或公證，所以第一次開啟會被 Gatekeeper 擋下：到「系統設定 › 隱私權與安全性」按「強制打開」（或執行 `xattr -dr com.apple.quarantine /Applications/Yuzora.app`）。每次更新後 macOS 可能會再詢問一次麥克風、相機或資料夾權限。
- Windows 改用免系統管理員權限的 NSIS 安裝程式 `Yuzora_<version>_x64-setup.exe`（安裝到 `%LOCALAPPDATA%\Programs\Yuzora`），不再出 MSI；安裝完會詢問是否移除 beta.1 的全機安裝。Authenticode 尚未啟用，可能出現 SmartScreen 提示。
- Linux（實驗性）提供 x86_64 與 aarch64 的 `yuzora-<version>-linux-<arch>.tar.gz`，解開後執行 `yuzora/install`；目前只通過 CI，尚未在實機上驗證。
- 需要 herdr-core 0.1.11 以上；沒有安裝時，第一次開啟的畫面會提供安裝。
- 從 0.0.x 或 0.1.0-beta.1 升級：請自行下載安裝 beta.2。舊版 App 的更新不會提供 beta.2，要等 0.1.0 Stable 才能在舊版 App 裡更新到新版。

## [0.1.0-beta.1] - 2026-10-26

### 新增與改善

- 新增實驗性的 Companion（手機遠端控制），預設關閉，需到「設定 → Companion」開啟。已配對的手機可以檢視 HERDR Agent、瀏覽 Spaces，並唯讀查看 Git 的狀態、歷史與 diff；桌面授予操作權限後，手機才能送出輸入。Agent 等待輸入或完成時，手機可收到 Web Push 通知（需先加入主畫面；通知內容不含終端機輸出）。
- Yuzora 內建 Tailscale 節點，這台電腦不必安裝 Tailscale App；手機需要安裝 Tailscale 並登入同一個帳號。使用前要在 tailnet 啟用 HTTPS 憑證，節點名稱與 tailnet 名稱會公開記錄在 Certificate Transparency log。
- 手機以 QR code 配對，兩邊核對確認碼後註冊 passkey，之後每次連線都要通過 passkey。操作權限由桌面逐一授予（15 分鐘、1 小時或 8 小時），手機端還要再用 passkey 確認；可隨時撤銷單一裝置。啟用期限可選 1 小時、8 小時或直到結束 Yuzora。
- 手機的輸入與接管會在桌面顯示通知並記錄到 Logs；HERDR 終端機的輸入寫入現在有時限，對方不再讀取時會中止並提示，不再無限等待。
- 隨附 HERDR 升級到 0.9.5。
- 從系統開啟檔案與資料夾：在 Finder 以「打開方式」選擇 Yuzora、把檔案或資料夾拖到 Dock 圖示、用 `open -a Yuzora`，或在其他平台以命令列參數啟動，都會直接在 Yuzora 開啟。檔案會開成分頁；資料夾會切換到根目錄相同的本機 Space，沒有的話會建立新的 Space。Yuzora 已在執行時再次開啟也會送到同一個視窗，工作區信任提示與未儲存變更的確認照常出現。Windows 上第二次啟動會交給已在執行的 Yuzora。
- macOS：Yuzora 會出現在文字、圖片與資料夾的「打開方式」清單中；`.rs`、`.go`、`.jsx`、`.kt`、`.vue`、`.svelte`、`.scss`、`.lock`、`.env` 這九種沒有其他 App 認領的副檔名，會以 Yuzora 作為預設開啟程式，其他檔案類型的預設 App 不變。
- 編輯器可以直接預覽 PDF：`.pdf` 分頁不再顯示二進位提示，改為可捲動的 PDF 檢視器，本機與 SSH 工作區都能用。支援縮放（按鈕、Ctrl／⌘＋滾輪、符合寬度）與跳頁，縮放、窗格大小改變或檔案被外部改寫時會保留目前閱讀位置。
- 切換工作面時保留各自的狀態：HERDR 終端機與 Browser 切走再回來不會重新載入，頁面維持原樣；Markdown 文件／原始碼、PDF、檔案等的捲動位置與縮放，以及編輯器的復原歷史，在切換分頁、Space 或工作區後都會保留。
- macOS 的 ⌘Z／⇧⌘Z 現在會復原與重做編輯器內容（過去連縮排都無法復原）；搜尋框、取代欄位與 Markdown 文件編輯器則維持系統原生的復原。
- HERDR 無法連上某個 Session（例如以系統管理員身分執行的 Windows server）時，會顯示「無法連線」並附上 HERDR 回報的原因，不再誤判成「已停止」，也不再提示用 `herdr session attach` 啟動；這類 Session 不提供啟動、停止或刪除已儲存版面，以免誤刪仍在執行的 Session。
- 新增可自訂的 ⌘／Ctrl＋Shift＋F 快捷鍵，開啟命令面板搜尋工作區檔案內容；輸入框提示也改成「搜尋檔案內容、執行命令…」。若你已經把這組按鍵綁給其他功能，原本的設定會保留，新的預設則自動空出。
- Browser：在網址列輸入網址但載入失敗時，會顯示「無法載入 …」，不再靜默退回上一頁；輸入本機或 UNC 路徑會說明原因，不再嘗試開成 `https:///…`；點擊網址列仍會全選，即使焦點剛才在網頁內。
- Git：push、pull、fetch 與背景自動 fetch 後，Git Log 會原地更新已載入的範圍，`origin/*` 標籤不再過期，選取的 commit、詳情與已載入的頁數也不會被重置。
- 資料庫查詢結果的列號會跨頁連續，並依位數自動加寬。
- Agent 的 Attention 通知改為顯示 Agent 或分頁名稱，不再是 pane ID；以資料夾建立 Space 時，會記住離開的 Space，回去時還原原本的分頁。
- 刪除檔案的確認視窗現在顯示相對路徑，並說明刪除後無法復原。

### 效能

- 切換回 HERDR 終端機與 Browser 不再重新建立畫面；終端機的滑鼠 hover 狀態只在實際有 hover 時才重繪整個畫面；背景分頁的終端機大量輸出時不再在背景暫存與處理，切回時直接顯示最新畫面。
- 程序資源取樣（狀態列與資源用量）的 CPU 大幅降低，閒置時單次取樣由約 7.5 ms 降到約 0.06 ms。
- 登入 shell 環境變數探測、SQLite 分頁查詢等路徑也一併減少不必要的工作。

### 修正

- 編輯器與檔案：
  - 關閉分割群組時，若其中有只存在該群組的未儲存內容，會先詢問儲存或捨棄，不再直接遺失。
  - 本機儲存改為先寫入暫存檔再替換，儲存中途失敗不會留下被截斷的原檔。
  - 檔名含反斜線的 POSIX 檔案，刪除、重新命名與複製不再作用到錯誤的檔案；重新命名、刪除、貼上與拖放遇到非同步完成時，不再覆蓋較新的內容或作用到被取代的工作區。
  - 圖片被外部改寫後會重新載入，也可在背景分頁按 ↻；「縮放至適合」不再把大圖放大到超出視窗。
  - 「以外部程式開啟」改走工作區授權，不再一律失敗，失敗時也會顯示原因；程式與指令碼為了安全不會被外部開啟，仍可在檔案管理員中顯示。
  - 外部變更衝突視窗與合併工具不再以過期的讀取結果覆寫較新的內容；macOS 上檔案樹右鍵後的鍵盤複製貼上也能正確作用在選取的項目。
  - 檔案樹中已收合的資料夾，在檔案變動後會重新列出；編輯 `.git/info/exclude` 後，檔名搜尋會立即套用新的排除規則。
- Git：
  - 取消暫存已暫存的重新命名不再留下半套索引狀態；暫存也不再誤報錯誤。
  - 強制 Push 的 lease 針對你看到的遠端 commit，而不是自動 fetch 後的追蹤分支；不會強推一個分支從未整合過的 commit。
  - 合併工具遇到非 UTF-8、帶 BOM 的 UTF-16 或符號連結衝突時會拒絕處理，不再改寫成 UTF-8 或透過連結寫入；CRLF 檔案的片段套用位置也已修正。
  - 上游分支已刪除時不再被自動改寫追蹤設定或推到錯誤的遠端分支；分支名稱與 heads／remotes 命名空間相同時，Tracked 標籤與遠端選擇不再錯亂；Git 根目錄路徑尾端有空白時，不再作用到相似名稱的另一個 repo。
  - 排隊中的同 repo 寫入不再佔滿全部執行名額而拖慢其他讀取與其他 repo；結束 Yuzora 時不再有 Git 作業在清理後才啟動。
  - 狀態列在非 repo 資料夾或載入中不再顯示 `main`；合併工具標題列避開 macOS 紅綠燈按鈕。
  - Stash 套用鎖定完整的 commit，在其他 Git 工具同時改動 stash 清單時不會套用到別筆。
- 資料庫：
  - 「執行目前語句」在游標位於結尾註解時，不再誤執行下一句；PostgreSQL 的 dollar-quoted 字串內含分號時不再被錯誤拆開。
  - 交易狀態（開啟中的交易）依連線追蹤，SQLite 與 MSSQL 中斷後正確清除；MSSQL 回傳多個結果集時會報錯，不再與第一個結果集混在一起。
  - 多筆表格編輯具原子性，失敗時不會留下部分更新；SQLite 產生欄位不再被當成可編輯；欄位快取在表格清單重新載入後會更新。
  - 結果排序在混合型別、無限值與含毫秒的時間戳時順序正確；查詢歷史不再被截斷後仍被當成完整 SQL 重播，MSSQL 批次重播不再把後面的語句併進前一段。
  - 取消查詢、結果頁切換與斷線的各種競態已修正，連線中斷時儲存格編輯會顯示結果而不是消失；在儲存格編輯器按 ⌘／Ctrl＋A 只會選取儲存格文字。
- SSH／SFTP：
  - 金鑰需要密碼時，會詢問 passphrase；開啟 SFTP 或中斷連線不再互相卡住；SFTP 底層連線停止後可自動恢復。
  - 多檔上傳時的覆寫確認不再互相取消；下載、重新命名在選好目的地或父資料夾後，不會受之後的導覽影響；下載完成後本機面板會刷新；雙擊資料夾只會進入一層，不再連進下一層子資料夾；本機與遠端的「回上一層」按鈕也有不同的名稱。
  - SSH 連線完成時不再覆蓋你較晚的主機選擇。
- HERDR 與終端機：
  - 結束 Yuzora 或釋放終端機連線時，不會因其他程序持有管線而無限等待（約 1.5 秒內完成）；原生 client 關閉後不會留下殭屍程序。
  - 終端機的連結只會在本機存在對應檔案時才開啟，遠端 pane 輸出的路徑不再被當成本機檔案；滑過 UNC 路徑也不再主動探測網路主機。
  - 事件觸發的快照更新不再被正在進行的更新丟棄，已結束 pane 的 Attention 不會復活；Session 重新連線或伺服器版本改變後會重新協商相容性；HERDR 啟動失敗後可以重試。
  - 新增 Space 時使用建立當下選定的 Session，不再被中途的自動切換改掉；Agent 切換器、最近使用順序與還原後循環不再選到已移除或錯誤的 Agent；快速連點 pane 切回原焦點時不再被忽略。
  - 原生 Session 畫面的輸入在 pane 與外掛尚未就緒時不會被吞掉；中文輸入法標點在原生對話中不再遺失；終端機貼上與複製的順序、重新連線時的貼上目標都已修正。
  - 字型載入前後或螢幕縮放（DPR）改變時，終端機會重新量測與適配；Agent 完成通知不再沿用先前的已讀狀態，延後的通知會遵守最新的通知偏好。
- 搜尋與設定：
  - 檔案內容搜尋在大小寫不同的非 ASCII 字元、單檔超過 500 筆比對、空白範圍的「下一個」與預覽反白上，結果與位置都已修正；搜尋被拒絕時不再卡在載入狀態。
  - 快捷鍵衝突檢查在 macOS 上能區分 Command 與 Control；Browser 分頁快捷鍵與目前工作面一致；窄視窗中兩個左側欄快捷鍵會互斥，不會同時擠壓畫面。
  - 命令面板關閉後焦點會回到原處；「設定」的搜尋框不再跳出自動填入建議；記錄設定以原子方式寫入，寫入失敗不再讓重啟後回到預設值，Logs 的來源選單會包含後來才出現的來源。
- 啟動與安全：
  - 啟動時，若 shell 設定檔啟動的背景程序一直持有輸出管線，Yuzora 不再卡住無法啟動。
  - 未受信任的工作區，檔案監看不再執行該 repo 設定的 Git 指令；授予或撤銷信任會立即生效。
  - Browser 開啟的外部網頁，不再讀得到你已授權工作區中的檔案內容。
  - macOS 上「在檔案管理員顯示」對 `.app` 等套件改為在上層資料夾中選取，不再啟動它；「設定 → 安全性」的「同步外部變更」與「確認具破壞性的 git 操作」原本切換無效，現在標示為固定開啟。
  - 更新安裝失敗後按「重試」時，若有未儲存的文件會顯示提示，不再沒有反應。

### 已知限制

- macOS Beta 沒有 Developer ID 發行者身分、notarization 或 Gatekeeper 信任，首次開啟時可能被警告或阻擋；只應從 Yuzora 官方 GitHub Pre-release 下載。
- Companion 為實驗性功能：尚未在真實的 iPhone、Android 與 Windows／Linux 桌面上完成驗收。
- 啟用 Companion 等同授予這台電腦帳號遠端 shell 權限，請只在信任的 tailnet 上、於需要的期間內啟用。
- Companion 只在 Yuzora 執行且已啟用期間運作；節點名稱改變後，已配對的手機必須重新配對。
- 設定與疑難排解見 `docs/operations.md`。
- 從系統開啟檔案：`.ts` 與 `.mts` 不會出現在 macOS 的「打開方式」清單，因為系統把它們視為影片格式（MPEG-2 Transport Stream）；Windows 檔案總管的右鍵選單與 Finder 資料夾的「服務」項目尚未提供。從 Dock 拖放尚未實機驗證，Windows 與 Linux 的開檔整合僅通過編譯。
- PDF 預覽暫不支援選取文字、搜尋、連結與表單；未內嵌的標準字型會改用系統字型；各頁尺寸差異很大時，還原的捲動位置可能在頁面量測完成前稍有偏移。
- Browser 載入失敗提示：新 Browser 工作階段的第一次導覽沒有上一頁可比對，不會偵測失敗；Windows（WebView2）不回報載入狀態，不顯示失敗提示；Linux 會顯示 WebKitGTK 自己的錯誤頁，提示很少出現。
- 強制 Push 需要明確的推送目標與分支的 reflog，缺少時會拒絕而不是退回無保護的強推；原子儲存會讓檔案換成新的 inode，硬連結會被拆開，mode 與 owner 以外的延伸屬性不會帶過去。
- MSSQL 仍以每個 `;` 切分批次，`DECLARE @x …; SELECT @x;` 會遺失變數；同一批次內的 `BEGIN … COMMIT` 在後續 `COMMIT` 出錯前，交易旗標會一直保留。
- 即時 HERDR 與 Companion 的 Windows、Linux 行為，以及 macOS 以外的程序管線與持有者相關修正，目前只通過 CI 編譯與單元測試，尚未實機驗證；自己用管理員權限執行 HERDR server 時，Yuzora 只能顯示「無法連線」，不會自動處理。
- 編輯器的「復原到存檔內容」後，未儲存圓點仍會保留；Markdown 文件編輯器的復原歷史不會跨分頁保留。

## [0.0.19] - 2026-10-10

### 新增與改善

- 「HERDR 工具」重新設計為「HERDR 動作」：開啟後先問「你想做什麼？」，以任務卡列出開隔離分支（Worktree）、啟動 Agent、傳訊息給 Agent、搬移 Pane、管理 Session 與開啟完整 Session 畫面，每張卡進入單一目的的表單；暫時無法使用的動作會直接寫出原因（例如 Session 尚未連線、HERDR 版本不支援、沒有 Pane 或 Agent）。頂端固定顯示「作用於：主機 › Session」。啟動 Agent 時名稱會自動產生，參數與送出按鍵收進「進階」。所有動作也可從 ⌘K 命令面板執行（輸入「HERDR」），並與側欄選取的 Session 一致；Pane 右鍵會依是否已有 Agent 提供「啟動 Agent」或「傳訊息給 Agent」。通知開關移到「設定 → HERDR」。
- 從 Finder／檔案總管把檔案拖到側邊欄檔案樹，會複製到游標下的資料夾（落在檔案上則複製到該檔案所在的資料夾，落在空白處則複製到工作區根目錄），拖曳時會標示目標資料夾；同名檔案自動改名。本機與 WSL 工作區都支援，WSL 需要同版本的 Yuzora helper。檔案樹空白處也能按 ⌘／Ctrl＋V 把 Finder 複製的檔案貼到根目錄。SSH 工作區暫不支援匯入，拖放到檔案樹時仍在編輯器開啟。
- Claude Code 等 Agent 在 HERDR 終端機以 fullscreen 模式執行時，滑鼠移動也會轉送給程式，hover 效果可正常顯示（需要 HERDR 0.9.3 以上；遠端需搭配同版本的 Yuzora helper）。

### 效能

- Git：被 `.gitignore` 忽略的目錄（例如 `target/`、`dist/`）在建置時大量寫入，不再觸發 Git 狀態重新整理，Git 狀態也更新得更快；檔案監看佇列加大，建置期間不再因佇列溢出而整個工作區重新掃描。
- HERDR：閒置時的 Session 清單改用 12 秒快取，背景 `herdr` 子程序由每分鐘約 15 次降到約 5 次；終端機輸出的 frame 處理量約為原本 2 倍；Session 快照處理時間減少約三分之一；某個 Agent 狀態改變時，其他終端機分頁不再跟著重繪；不同 Session 的能力檢查不再互相等待。
- 切換編輯群組時，側邊欄檔案樹不再整棵重新繪製（1,000 個檔案時 CPU 約減少四分之三）。
- 輸入文字時，快捷鍵判斷只在按鍵組合相符後才檢查對話框狀態，畫面元素很多時的輸入 CPU 約減少 90%。
- Browser 預覽含多個 iframe 時，未變動的狀態不再反覆傳送（64 個 iframe 時 CPU 約減少 89%）。
- 閒置時的檔案監看與狀態列資源取樣幾乎不再消耗 CPU；macOS 啟動時讀取登入 shell 環境變數由約 54 ms 縮短到約 11 ms。
- 終端機切換分頁時的輸出佇列、全文搜尋、資料庫大量查詢結果、Git 狀態解析與遠端 helper 連線的 CPU 用量也一併降低；開過大量不支援語法標示的檔案類型後，不再累積快取項目。

### 修正

- Claude Code 的吉祥物 Clawd 與其他方塊字元（U+2580–U+259F）在 HERDR 終端機中不再破碎或出現縫隙：這些字元改由 Yuzora 依格子大小直接繪製，不再依賴字型。
- HERDR 快照更新進行中又收到新事件時，會在完成後立即補一次更新，不必等到下一個事件或 12 秒後的定期同步。
- 部分對話框（例如「加入 Herdr Session」）的文字不再模糊：對話框改用版面置中，內容高度帶小數時不會再落在半個像素上。

### 已知限制

- Claude Code 在預設（非 fullscreen）模式下不會開啟滑鼠回報，任何終端機都無法點擊 Clawd；需要在 Claude Code 中執行 `/tui fullscreen`。
- 在 Yuzora 以外啟動或停止的 HERDR Session，最多約 16 秒後才會反映在側欄；在 Yuzora 內操作則立即更新。
- macOS App 僅支援 Apple Silicon，未使用 Apple Developer ID 簽章或公證；首次開啟仍可能出現 Gatekeeper 提示。

## [0.0.18] - 2026-10-08

### 新增與改善

- 加入遠端 HERDR Session 改用 HERDR 原生的 machines：「加入 Session」新增 Machines 分頁，可從 Yuzora 新增已儲存的 SSH 主機（在內嵌終端執行官方設定流程）、查看狀態、重新命名、停用與移除；遠端 Session 的即時畫面在官方 client 中開啟，側欄 Agents 也會列出各主機上的 Agent 狀態。原本透過 Yuzora SSH 連線加入遠端 HERDR 的方式標示為舊路徑，可一鍵轉成 HERDR machine。需要 HERDR 0.9.2 以上。
- 設定 → HERDR：錯誤改為可讀的說明，並保留可複製的診斷內容；切換本機來源後可立即重新啟動 Yuzora；自訂路徑失效時可一鍵改回隨附版本。
- HERDR 終端機的點擊、拖曳與雙擊會轉送給啟用滑鼠回報的程式（例如 Claude Code、`vim` 的 `mouse=a`、lazygit）；一般 shell 仍是本機選取。按住 Shift 可強制本機選取，⌘／Ctrl＋點擊開啟連結。需要 HERDR client 0.9.2 以上；遠端（SSH／WSL）需搭配同版本的 Yuzora helper。
- 側欄 Agents 檢視重新設計：每個 Agent 的標題下方以標籤依序顯示所屬資料夾與 Git 分支（資料夾套用自訂專案名稱，linked worktree 顯示主 repo；非 Git 資料夾只顯示資料夾），取代 v0.0.17 起只顯示分支的小字；Agent 切換器的副標題也一致。
- 智慧簽出現在也能處理被未追蹤檔案擋下的簽出（目標分支追蹤了同一路徑）：只暫存擋路的檔案，切換後把你的版本寫回，在 Git 面板顯示為修改；目標分支已 commit 的版本仍可取回。其他未追蹤檔案與建置產物不受影響。
- Windows 只發行 MSI 安裝檔：下載頁與 README 改為 `Yuzora-windows-x64.msi`。從 NSIS（`.exe`）版本更新到本版後，Yuzora 首次啟動會移除 NSIS 留下的解除安裝項目與重複捷徑，「新增或移除程式」只剩一個 Yuzora，設定與資料都會保留。
- 設定 → 外觀新增「背景」：可跟隨主題色、改用自訂漸層（類似 Arc：在色板上拖曳最多 3 個色點並調整強度，提供 8 組內建漸層與最多 12 組自訂色盤，也能從圖片擷取主色生成漸層），或直接以圖片作為背景（可調整圖片強度；圖片縮小後保存在本機，不修改原檔）。預設仍跟隨主題色，既有外觀不變。
- 新增「玻璃視窗」：開啟後模糊的桌面會從視窗背景透出，側欄與中間區域改為半透明，並可調整背景不透明度；編輯器文字與終端機內容維持不透明。macOS 使用系統 under-window 材質；Windows 需 Windows 11 22H2 以上（Acrylic），較舊的 Windows 與 Linux 不顯示此選項。
- 檔案、Browser 與 HERDR 終端機分頁可以拖曳調整順序，檔案與終端機分頁也能拖到另一個編輯群組；資料庫查詢結果的欄位可以拖曳調整順序。
- 從 Finder／檔案總管把檔案拖到 HERDR 終端機時，會貼上加好跳脫的路徑，方便把截圖或檔案交給 Claude Code 等 agent。WSL Session 會轉成 `/mnt/…` 路徑；遠端 Session 不支援本機檔案，會顯示提示。拖到終端機以外的位置時，仍在編輯器開啟。
- 檔案樹支援拖曳：拖到終端機貼上路徑、拖到編輯群組開啟檔案、拖進資料夾搬移（會先確認；SFTP 工作區不支援搬移）。
- HERDR 終端機分割後，可以拖曳 pane 的標題列互換位置（需要 HERDR 支援 `pane.swap`）。

### 修正

- Windows：「已安裝」來源只會選用 `herdr.exe`，不再誤選同名的指令碼；自訂路徑貼上時帶的引號或前後空白會自動去除，且須為 `.exe`。
- WSL 開關改由 Yuzora 後端保存並強制，關閉時不會再探索或連線 WSL，已開啟的 WSL 連線也會立即中止。
- Windows 更新安裝時只會停止 Yuzora 隨附的 HERDR；自行安裝的 HERDR 只會在確認視窗中列出，其中的 Session 不會被中止。
- 從 HERDR pane 內啟動 Yuzora（例如在 pane 裡執行 `tauri dev` 或 `open`）時，Yuzora 的 HERDR 連線不再誤連到外層 pane 所屬的 server，會使用設定中選定的 Session。
- 關閉 WSL 時，正在連線中的 WSL 主機不會在關閉後完成連線並被加入。
- Machines 分頁中重新命名、啟用／停用或移除失敗時，除了錯誤說明，也可展開「診斷」查看 HERDR 回報的原因。
- Windows 上以 SSH／SFTP 首次連線並接受主機金鑰時，不再以「無法同步 known_hosts 暫存檔」中止連線，主機金鑰會正確保存。
- Windows 上保存主機金鑰時，若防毒或索引程式短暫鎖住剛寫入的暫存檔，會稍候重試，不再偶爾讓連線在驗證前中止。
- 檔案內容搜尋在不分大小寫時，不再漏掉大小寫等價的非 ASCII 字元（例如搜尋 `Σ` 時的 `ς`），符合位置的欄位也以原文計算，結果預覽中的反白也與實際符合的文字一致。
- PostgreSQL 連線未指定資料庫時，若 `postgres` 資料庫不存在、沒有連線權限或不接受連線，會改用與使用者同名的資料庫列出可選資料庫；兩者都無法連線時，錯誤訊息會列出每次嘗試並提示指定資料庫。
- 外部變更衝突視窗開著時，若檔案變成二進位、過大或無法讀取，會改為對應的提示畫面，不再以先前讀到的舊內容提供「採用磁碟版本」或「解決並儲存」；檔案恢復成可比對的文字時會自動回到比對畫面。
- Stash 對話框套用、取回或刪除 stash 時，若清單載入後 stash 編號已被其他 Git 工具改變，會中止操作並重新載入清單，不再作用到別的 stash。
- 淺色主題下，終端機以白色輸出的文字（例如 PowerShell 的參數、路徑與數字）不再幾乎看不見；PowerShell 選取文字的反白也維持可讀。
- Kitty graphics：放置圖片時若未設定 `C=1`，游標會依規格移到圖片右側，後續文字不再與圖片重疊；HERDR 官方 client 一律帶 `C=1`，畫面不受影響。
- 編輯區分頁與資料庫結果欄位的拖曳在 macOS 與 Windows 上一直無法放下：Tauri 的檔案拖放層攔下了網頁的 HTML5 拖放，現已全面改用 pointer 事件。
- 終端機貼上的內容若夾帶拆開的 bracketed paste 結束標記，原本移除一次後會重組成新的標記，導致貼上提早結束、後面的文字被當成按鍵送出；現在會重複移除直到不再出現。

### 已知限制

- 從側欄開啟 machine 上的 Agent 時，官方 client 無法自動選定該主機，需要在官方側欄手動切換；machine 上的 Agent 不顯示分支。
- 在啟用滑鼠回報的程式（例如 lazygit、`vim` 的 `mouse=a`）中點擊或拖曳時，HERDR 終端機也會同時顯示本機選取的反白：HERDR 不會告知 Yuzora 程式是否開啟滑鼠回報，無法只在一般 shell 保留本機選取。反白不影響程式收到的操作；需要複製時按住 Shift 選取。
- Windows 不支援 machine 的「重新連線」（HERDR 官方限制），請使用 ssh-agent 管理金鑰。
- 智慧簽出遇到目錄與檔案互相衝突（例如未追蹤檔案的路徑在目標分支是資料夾）時仍無法處理，會把檔案放回原處並顯示原本的錯誤。
- 含控制字元的檔名，以及 Windows 上含 `$`、反引號、`"`、`%`、`!` 或智慧引號的檔名，無法安全跳脫，所以不會貼到終端機。

### 安裝說明

- macOS App 僅支援 Apple Silicon，未使用 Apple Developer ID 簽章或公證；首次開啟仍可能出現 Gatekeeper 提示。
- Windows Authenticode 尚未啟用，安裝或首次開啟時仍可能出現 SmartScreen 提示。
- 固定下載連結 `Yuzora-windows-x64-setup.exe` 自本版起停止更新（舊版本的資產不變），請改用 `Yuzora-windows-x64.msi`。

## [0.0.17] - 2026-10-07

### 新增與改善

- Git 衝突解決：衝突對話框可對檔案「接受 Yours／接受 Theirs」或開啟三窗格合併工具，逐段套用左右變更、一鍵套用非衝突段落並自動解決簡單衝突；merge／rebase／cherry-pick／revert 可在橫幅繼續、中止或跳過。仍有衝突標記的檔案不會被標記為已解決。
- Git 常用操作：分支右鍵可合併到目前分支、rebase、重新命名與刪除（未合併時另詢問強制刪除）；commit 可 Revert、復原最後一個 commit 或重設到指定 commit（Soft／Mixed／Hard）；新增 Stash 對話框、Pull（rebase）、Push（含 tags）與強制 Push（with lease）。
- 智慧簽出：簽出分支、遠端分支、tag 或 commit 時若會覆寫本機變更，可選擇「智慧簽出」，先暫存變更、切換後自動還原；還原有衝突時開啟衝突對話框，變更保留在 stash。Pull、合併與 rebase 會自動暫存並還原本機變更。
- 多資料夾 Git：開啟本身不是 Git repo 的資料夾時，會遞迴列出子資料夾中的 repo（略過 node_modules 等常見目錄），可在 Git 面板切換。
- 檔案樹支援剪下／複製／貼上／製作副本（右鍵或 ⌘C／⌘X／⌘V／⌘D，Windows／Linux 為 Ctrl），並與 Finder／檔案總管互通：複製的檔案可貼到 Finder／檔案總管，從 Finder／檔案總管複製的檔案與資料夾也可貼進工作區。名稱重複時自動命名為「… copy」。
- 刪除檔案或資料夾超過片刻時，右下角顯示進度與數量；本機刪除可取消。大型資料夾（例如 node_modules）不再刪到一半停止。
- 終端機拖曳選取超出畫面上下緣時會自動捲動，可選取並複製畫面外的內容。
- 終端機以滑鼠滾輪捲動時，右側捲軸更即時地跟上目前位置。
- 隨附 HERDR 由 0.9.1 升級至 0.9.3（private protocol 22 不變），並保留對 0.9.0、0.9.1 server 的混版相容。0.9.2 起的 Kitty 與 escape-key 行為變更仍需實機驗收。
- Markdown 文件模式切換檔案後保留游標、選取與捲動位置；切換到已連線的 Session 不再重新初始化，降低卡頓。
- 設定 → 編輯器新增「Markdown 預設顯示」，可選擇開啟 Markdown 檔案時預設為文件預覽或原始碼；手動切換過的檔案保留各自的選擇。
- Markdown 程式碼區塊新增複製按鈕：在文件模式、分割預覽與唯讀預覽中，滑鼠移到區塊上即可複製純文字。

### 修正

- macOS 中文輸入法（注音、拼音）在終端機輸入標點時，不再需要按兩次才出現，也不會重複輸入空白。
- Git push 在分支尚無上游時自動設定上游；Pull 遇到分岔時預設合併而非直接失敗（仍尊重已設定的策略）。同時進行的 Git 操作不再因「忙碌」而失敗，讀取不會被寫入操作卡住；錯誤訊息保留 git 的關鍵行。
- Git Log 的「簽出」commit 改為 detached HEAD，不再必定失敗；重新命名或刪除分支後 Log 立即更新分支標籤。
- Windows SSH 主機上的遠端 Git 操作不再在偵測後全部失敗（先前會回報 repository 不符）；Windows SSH 主機的檔名搜尋也不再總是回傳不完整的結果。
- 在 WSL 或 SSH 遠端開啟不是 Git 儲存庫的資料夾時，Git 面板不再顯示 `untrustedWorkspace` 原始錯誤，會照常列出子儲存庫；尚未信任的儲存庫改為顯示「信任 workspace…」按鈕，信任後自動重新偵測。
- 全螢幕 TUI（例如 Claude Code、Codex）在原生終端中可用滑鼠滾輪捲動。
- 以 Alt+1～9 或側欄切換到位於分割窗格中的 Agent 時，會選取該 Agent 的窗格並可直接輸入，不再固定選取該分頁的第一個窗格。
- Markdown 預覽中過長的程式碼行改為自動換行，不再讓整份文件出現水平捲動。
- PostgreSQL 浮點欄位中的 `Infinity`／`-Infinity`／`NaN` 儲存格可以編輯並儲存。
- 遠端終端同時開啟過多時改為排隊並自動重試，重試耗盡後提供手動重新連線，終端不再永久失效。
- 刪除確認按鈕改為「刪除」，不再顯示「繼續」。
- Windows 安裝更新不再因 HERDR 佔用檔案而失敗：確認視窗會列出目前使用的 HERDR 版本、路徑與執行中程序數，並警告所有 Session 進度將遺失；確認後先終止該 HERDR 程序再安裝。確認視窗改為依內容調整的精簡尺寸。

### 已知限制

- 智慧簽出只處理會被覆寫的已追蹤檔案；未追蹤檔案擋住簽出時仍顯示 git 原始錯誤。git 2.24–2.26 的合併與 Pull（merge 模式）不支援自動暫存。
- 遠端工作區無法從 Finder／檔案總管匯入檔案；純 SFTP 工作區不支援複製與搬移。SSH／SFTP 刪除不顯示進度、無法取消，單次仍有項目與時間上限。
- 多資料夾 Git 只監看目前選取的 repo。
- 唯讀 Markdown 預覽中超過約 32,000 字元的單一程式碼區塊會分段顯示，不提供複製按鈕。

### 安裝說明

- macOS App 僅支援 Apple Silicon，未使用 Apple Developer ID 簽章或公證；首次開啟仍可能出現 Gatekeeper 提示。
- Windows Authenticode 尚未啟用，安裝或首次開啟時仍可能出現 SmartScreen 提示。

## [0.0.16] - 2026-09-22

### 新增與改善

- 新增 HERDR 工具：Worktree 建立／開啟／移除、pane 跨分頁與 Space 搬移、Agent 啟動／提示／等待／重新命名／按鍵，以及 Integration 與 Session 生命週期管理；另可查看 Agent 狀態說明與 Plugin 記錄。
- 新增 Plugin 安裝、啟停、action 與 pane 管理；「開啟 Herdr 視窗」以完整官方 Session 畫面承接原生彈窗、歷史搜尋、鍵盤 Copy mode 與 Kitty 圖片，關閉畫面保留執行中的工作。
- Agent 完成或需要輸入時提供 toast，以及選配的系統通知與聲音；抑制歷史狀態、已讀項目與前景 pane 的重複通知。
- 新增 Windows x86_64 SSH host helper、named-pipe 路由、原生路徑與 ConPTY payload；Host artifacts 擴充為五個 target。實際 Windows SSH 與完整 Session 視覺驗收仍需在對應環境完成。
- 重整資料庫工作台：連線後選擇 PostgreSQL／MSSQL 資料庫，分離資料瀏覽與可調整高度的 SQL 工作區；保留 SQLite、PostgreSQL 與 MSSQL 引擎。
- 資料表預覽支援雙擊或鍵盤編輯純量欄位。以完整主鍵和原始欄位值比對後儲存，保留 64-bit 整數／decimal 精度；沒有主鍵的結果、任意 SQL 查詢、binary 與既有 JSON 值維持唯讀。
- 資料表右鍵可開啟結構編輯器，預覽並套用資料表改名、欄位改名與新增允許 NULL 的欄位。
- 資料列採虛擬化顯示，獨立結果 cursor 平行釋放；減少 Agent 清單的重複掃描，連線完成或移除時清除過期狀態。
- 檔案樹單擊以預覽分頁開啟檔案（名稱斜體），下次單擊會取代它；雙擊檔案或分頁、編輯內容或釘選後轉為一般分頁。
- 側邊欄 Space 與分支列的操作按鈕改為滑鼠移入時才出現在列內；點 Space 會開啟上次使用的分支，沒有紀錄時開啟第一個分支。
- 新增快捷鍵：`⌘⇧E`（Windows／Linux 為 `Ctrl+Shift+E`）切換 Spaces／Agents 檢視；`Alt+1`…`9` 跳到對應 Agent；macOS `⌥Tab`／`⌥⇧Tab`（Windows／Linux 為 ``Alt+` ``／``Alt+Shift+` ``）依最近使用順序切換 Agent，放開 Alt 確定。可在「設定 → 鍵盤」修改。
- 重新設計「加入 Herdr Session」對話框：左側選擇來源，右側依主機列出 Session，可用方向鍵選擇、Enter 或雙擊載入，並標示目前使用中與已停止的 Session。
- 移除 Agent Inspector；點選 Agent 直接開啟它的終端機。
- Herdr 操作在短時間內重用 Session 清單與連線驗證，減少每次操作額外啟動的程序；Windows 本機連線等待回應的間隔也縮短。

### 修正

- SSH 密碼驗證支援伺服器的 keyboard-interactive 密碼提示，保留 OTP／換密碼保護與認證逾時。
- 修正新 Git repo 尚無第一筆 commit 時無法取消暫存的問題，保留工作檔與暫存後的修改。
- Git 分支選單的忙碌與操作提示使用中性色，真正錯誤才顯示紅色。
- Git Graph 主旨與 refs 自適應可用空間；作者／日期在窄視窗及多分支水平捲動時保持可見。
- 大型文件搜尋移至可取消的背景 Worker；關閉搜尋、變更文件或卸載編輯器時清除 Worker、計時器與文件快取。
- 搜尋按鈕完整套用目前主題，避免淺色漸層遮住深色模式的按鈕文字。
- 關閉 Space 成功後同步卸載所屬終端頁面，釋放串流及版面重試；取消或關閉失敗時保留頁面。
- Spaces／Agents 保留來源順序，不再因狀態變更而重新排序。
- 修正 macOS 與 Windows 的 Herdr 終端機捲動跟不上、停手後畫面仍繼續捲動的問題；改用與 WSL 相同的捲動方式。
- Windows／Linux 的 `Ctrl+K` 等 App 快捷鍵在終端機聚焦時也能使用。
- 終端機被其他視窗取得控制後，改為顯示提示與「重新連線」按鈕，不再停在「串流已關閉」。

### 安裝說明

- macOS App 僅支援 Apple Silicon，未使用 Apple Developer ID 簽章或公證；首次開啟仍可能出現 Gatekeeper 提示。
- Windows Authenticode 尚未啟用，安裝或首次開啟時仍可能出現 SmartScreen 提示。

## [0.0.15] - 2026-09-18

### 新增

- 可自訂第 1～9 個頁籤與前後頁籤快捷鍵，支援釘選頁籤、分割區、編輯器、終端機與內建 Browser。
- HTML／HTM 檔案可透過檔案樹、頁籤及編輯器右鍵「在此預覽」，支援本機、WSL 與 SSH 工作區；預覽已儲存內容並在存檔後更新。
- Browser 可選取頁面元素，複製來源、selector、HTML、文字、尺寸與關鍵樣式，方便提供給 AI 修改。

### 改善與修正

- 隨附 HERDR 升級至 0.9.1，保留與 0.9.0 的相容性；升級不主動停止既有 Session。
- 改善終端機在字級調整、分割 pane 與尺寸變更時的內容錯位、閃爍及短暫收縮。
- 修正 Windows 調整終端機字級後，字元間距過大或整行擠在左側的問題。
- 切回應用程式及建立終端機完成命名或取消後，恢復目前 Terminal 的輸入焦點，保留其他輸入欄位與對話框的焦點。
- 新工作區的信任對話框關閉後，恢復原 Terminal 的輸入焦點。
- 修正 Browser 頁籤遮住其他未儲存檔案的關閉確認對話框。
- Git 操作成功與後續狀態刷新失敗分開回報，忙碌時僅重試讀取，避免重複執行提取或分支操作。
- 修正 WSL Windows 磁碟上的檔案已儲存卻顯示失敗的情況，並保留衝突與更新後未儲存內容的提示。

### 使用與安裝說明

- HTML 預覽只讀取已儲存檔案；專案開發伺服器仍由使用者管理。元素複製僅輸出文字，支援同源 iframe 與 open shadow DOM；跨來源 iframe 只選取框架本身，不擷取密碼及即時表單值。
- macOS App 僅支援 Apple Silicon，未使用 Apple Developer ID 簽章或公證；首次開啟仍可能出現 Gatekeeper 提示。
- Windows Authenticode 尚未啟用，安裝或首次開啟時仍可能出現 SmartScreen 提示。

## [0.0.14] - 2026-09-15

### 修正

- 升級 Yuzora 後自動同步 WSL／SSH 的主機輔助程式並刷新各 Session 的功能資訊，修正舊輔助程式導致 Spaces 拖曳與上移／下移停用；保留既有 HERDR 工作與來源設定。
- 改善 WSL HERDR 終端機捲動與快速連續滾輪操作，避免影響 Agent 輸入；切換或關閉連線時丟棄尚未處理的捲動操作。
- 捲軸僅在該 HERDR session 支援完整捲動資訊時啟用。
- pane scroll metadata 暫時不可用時回退至相容的 terminal scroll，避免 0.8.2 以上 runtime 的滑輪操作中斷。
- HERDR 終端輸入傳送失敗時自動重新連線同一個 Session，避免連線失效後永久停在輸入暫停狀態。
- HERDR 終端機複製會整理段落前後的多餘空白，保留 Markdown、程式碼、清單、表格及圖形排版；依安裝系統使用 LF 或 CRLF，Windows 上的 WSL 亦使用 CRLF。大型選取改在背景排版，連續複製保留最後一次結果。
- WSL HERDR Space 拖曳排序在 WebView 無法取得 pointer capture 時仍能完成，並以列位置 fallback 判定放置目標。

### 新增

- 在支援排序的 HERDR Session 中，可拖曳 Space 或使用右鍵選單的上移／下移調整順序，並依 runtime 能力移動完整 worktree 群組。

### 改善

- Spaces／Agents 切換改為分頁樣式，並保留上次選擇。
- 合併高頻捲動請求並在背景同步捲軸範圍，避免快速捲動塞滿主機請求佇列。

### 安裝說明

- macOS App 僅支援 Apple Silicon，未使用 Apple Developer ID 簽章或公證；首次開啟仍可能出現 Gatekeeper 提示。
- Windows Authenticode 尚未啟用，安裝或首次開啟時仍可能出現 SmartScreen 提示。

## [0.0.13] - 2026-09-12

### Fixed

- Map WSL `/mnt/<drive>/...` paths to native Windows drive paths when revealing files and folders in Explorer.


這裡只記錄使用者可以直接感受到的改變，不包含 commit、檔案名稱或內部實作細節。

## [0.0.12] - 2026-09-12

### 修正

- 更新檢查會依 Stable／Preview 頻道讀取對應的簽章發布資訊，並相容於尚未提供新原生更新命令的舊版本。
- WSL 資料夾開啟改用 Explorer 路徑 fallback，確保可在 Windows 檔案總管中開啟。

## [0.0.11] - 2026-09-11

### 修正

- macOS App bundle 改為完整 ad-hoc signing，避免下載後因資源封存不完整而被 Gatekeeper 顯示為已損毀。
- Windows 更新確認視窗會明確提示先關閉 HERDR，避免安裝程式因 `herdr.exe` 被鎖定而失敗。

## [0.0.10] - 2026-09-11

### 新增

- 工作工具整合為「檔案｜GIT」卡片，支援建立檔案、建立資料夾、複製完整路徑與使用 Finder／Explorer 開啟。
- 編輯器提供快捷鍵設定與 GitHub／Yuzora／One 語法配色主題，並補齊常見語言與副檔名辨識。

### 改善

- Git Graph 依分支拓撲動態延伸，提交內容可水平捲動；大型 Markdown 與程式碼改為連續閱讀渲染。
- HERDR Session、Git diff、Minimap 與工作區各類捲軸改用可直接操作的細捲軸，並改善頁籤、Spaces、視窗焦點與最後選取狀態恢復。
- GIT 導覽直接展開提交紀錄與分支圖；大型文件、Git 狀態與 Space／頁籤切換減少不必要的重繪。

### 修正

- 修正切回應用程式後失去輸入焦點、頁籤 Host badge 點擊無法切換、Git Fetch 後狀態過期導致分支唯讀，以及 Preview 更新頻道無法延續更新的問題。
- 修正 Git 檔案右鍵開啟、完整路徑複製、Finder／Explorer reveal 與 HERDR／Git context-menu 範圍。

### 功能調整與已知限制

- Syntax Highlight 已驗證 29 種語言與 57 個副檔名；Java、C#、Ruby、Swift、Kotlin、Dart、Shell、PowerShell、SQL、YAML 的部分語義角色仍受上游 grammar 分類限制。
- Svelte 的 TypeScript、原生 CSS 與 template 已支援；`style lang="scss|sass|less"` 預處理器仍屬部分支援。
- macOS 安裝檔維持 Apple Silicon，未使用 Apple Developer ID 簽章／公證；Windows／WSL 重開機恢復與 Explorer 流程需在對應平台另行驗證。

## [0.0.9] - 2026-09-10

### 新增

- 全新 Space／Agent 工作面，集中查看多台主機的終端機、Agent 狀態與 Attention；Files／Git 側欄可獨立收合。
- Windows 原生 HERDR 與可選擇啟用的 WSL；本機、WSL、SSH 工作區的終端機、檔案與 Git 在各自選定的主機執行。
- 各主機可選用 Yuzora 管理、已安裝或自訂 HERDR，並提供相容性檢查、更新與診斷入口。
- 遠端工作區支援檔案編輯、安全儲存、Git／worktree、Browser 與 SQLite；純 SFTP 可直接編輯及手動上傳／下載。
- Markdown 文件編輯與原始碼切換、檔案分頁釘選及重啟恢復、設定搜尋、主題調整、資源用量與可保存的 Log 開關。
- 外觀設定新增 Bot 動畫開關，可即時停止 Space 夥伴的眨眼、表情、擺動與滑鼠互動位移；低規格裝置預設關閉，並保存手動選擇。
- 終端機支援多行整段貼上、選取文字後自動複製，以及 Option／Alt+V 將剪貼簿圖片存到終端機所在主機並貼入路徑；自動複製可在設定關閉。
- 官網加入可直接操作的網頁 Demo，體驗範例終端機、檔案編輯、Git 差異、資料庫與外觀設定；中英文官網與 Demo 一同部署至 GitHub Pages。

### 改善

- 隨附 HERDR 升級至 0.9.0，支援連回相容的既有 server；關閉 Yuzora 保留正在執行的 HERDR、Agent 與 WSL。
- 更新品牌圖示與主題配色，調整 Space 角色動畫、側欄、設定頁、資料夾選擇器與未儲存確認視窗。
- Git 差異視窗提供清楚的新增／刪除標記、並排閱讀及一致的視窗操作；HERDR Session 選擇器顯示主機與狀態。
- 編輯器與 Git 差異的捲軸配合深淺主題；提交紀錄與分支圖入口改為清楚的按鈕。
- 資料庫連線側欄可拖曳或以鍵盤調整寬度，長連線名稱不再擠出編輯與移除按鈕。
- 加快 Git 狀態、分支列表、工作區差異與歷史版本差異的內容載入。
- 改善多個 HERDR 終端機分頁之間的切換流暢度，保留背景終端機畫面與連線。
- 降低多終端機的重複畫面更新、Git 掃描與背景工具執行緒成本，釋放不再使用的工作區、訂閱及連線資源。

### 修正

- 修正 WSL 路徑轉換、切換主機後套用過期結果、取消資料夾選擇後反覆彈窗，以及非 Git 資料夾無法載入 Files 的問題。
- 修正工作區信任確認被背景查詢失效；WSL 檔案可依所屬發行版在 Windows 檔案總管顯示。
- 修正 Windows 終端機啟動目錄顯示 PowerShell provider 前綴，以及空 Session 無法建立第一個終端機的問題。
- 修正快速輸入與多行貼上的邊界、切換終端機後套用過期圖片結果，以及長時間隱藏的終端機再次顯示時畫面不完整的問題。
- 修正 Windows Browser 開啟時的鎖定問題、遠端檔案重連與資源釋放、SQLite 路徑選擇及資料庫頁面間距。

### 功能調整與已知限制

- 從 v0.0.9 起，macOS App 僅支援 Apple Silicon（M 系列）；不再提供 Intel／universal 安裝包。遠端 Intel macOS Host 保留支援。
- 終端機統一由 HERDR 提供；Agent 由使用者在終端機手動啟動。移除獨立本機／SSH 終端機、shell profiles 與新增 Agent 表單。
- 移除 LSP 語言伺服器功能；保留語法編輯、搜尋及 Markdown／SVG／圖片檢視。Browser 保留網址導覽、歷史與遠端連接埠轉送；開發伺服器需自行在終端機啟動。
- 既有 WSL／SSH 主機保留原工具路徑，升級後需在 HERDR 設定檢查並更新所選來源；不會自動停止不相容的既有 server 或搬移執行中的程序。
- HERDR／Browser 分頁的釘選僅保留於本次應用程式工作階段。剪貼簿圖片辨識取決於終端機內 Agent 對圖片路徑的支援。
- 網頁 Demo 使用範例資料，重新整理後重設檔案與查詢結果；不連接本機或遠端主機。
- Windows Authenticode 尚未啟用，安裝或首次開啟時仍可能出現 SmartScreen 提示。
- macOS 安裝檔未經 Apple Developer ID 簽章或公證，首次開啟可能被 Gatekeeper 提示或阻擋；請從官方 GitHub Release 下載，確認來源後依 macOS「隱私權與安全性」的「仍要打開」流程開啟。正式版自動更新仍驗證 Tauri updater 簽章。

## [0.0.9-beta.3] - 2026-09-09

### 新增

- Windows 支援原生 HERDR；可在設定中啟用 WSL，再為資料夾選取 Linux 發行版。每個工作區的終端機、檔案與 Git 在所選主機執行。
- HERDR 設定可管理各主機的隨附、已安裝或自訂版本，檢查相容性、更新工具並複製診斷；錯誤提供直接修復主機的入口。
- 共用新增資料夾入口支援本地、SSH 完整工作區及純 SFTP，並以主機標示區分近期資料夾與文件。
- 新版工作面以 Space／Agent 側欄集中呈現多台主機的 Agent 與 Attention，Files／Git 工具側欄可獨立收合；遠端工作區提供編輯、安全儲存、Git／worktree、Browser 與 SQLite。
- SFTP 支援直接編輯與手動上傳／下載，儲存前確認遠端版本。
- Markdown 提供文件編輯與原始碼切換；不適合文件模式編輯的內容保留安全閱讀與原始碼操作。
- 工作分頁支援釘選；檔案分頁的釘選狀態可在重啟後恢復。
- 設定新增搜尋、主題與漸層調整，資源用量可查看 App、WebView 與受管工具分類。
- 可關閉 Yuzora Log 記錄並保存設定；既有記錄仍可查閱與匯出。

### 改善

- 升級官方 HERDR 至 0.9.0／protocol 22，支援連回已執行的 0.9.0 server；主機工具安裝於使用者版本目錄，保留既有 runtime。
- 斷線保留未儲存內容，重連重新確認檔案狀態；關閉 Yuzora 保留 HERDR、Agent 與 WSL。
- 側欄與 Session 選單只呈現仍在執行的 Sessions；外部建立的 Space／Agent 可直接開啟終端機，不再要求先綁定檔案資料夾。
- Git 檔案可直接開啟大型並排差異檢視，並以狀態色與文字區分修改、未追蹤、已暫存及刪除。
- 調整窄視窗的側欄、頂列與資料夾選擇器；終端機預設使用 JetBrains Mono。

### 功能調整

- 終端機統一由 HERDR 提供，移除獨立本機／SSH 終端機與 shell profiles。Agent 改由使用者在終端機手動啟動，移除新增 Agent 表單；既有 Agent 狀態與 Inspector 保留。
- 移除 LSP 智慧編輯、語言伺服器下載與相關設定；保留語法編輯、搜尋及 Markdown／SVG／圖片檢視。
- Preview 收斂為 Browser，保留網址導覽、歷史、重新整理與遠端連接埠轉送；開發伺服器改由使用者在 HERDR 終端機啟動，不再提供靜態 Preview server 或 Dev Server 管理。

### 修正

- 修正近期遠端資料夾在未連線時無法開啟，以及切換主機後收到舊目錄結果的問題。
- 修正 Linux 讀取檔案誤觸發外部修改，以及遠端終端機快速輸入漏字的問題。
- 修正取消資料夾選擇後，背景 Session 更新反覆開啟選擇器或擅自切換資料夾的問題。
- 修正手動輸入 Windows 路徑的 WSL 轉換，以及切換主機／發行版後套用過期瀏覽結果的問題；其他發行版的 WSL 路徑會明確拒絕。
- 終端分頁的關閉按鈕現在會關閉對應 HERDR tab；操作失敗時保留分頁並顯示錯誤，不會只隱藏畫面。
- 修正 HERDR 不相容或快照讀取失敗時仍顯示「已載入快照／尚無 Space」；現在顯示 client／server 版本、protocol、選用路徑與恢復說明，主機與 Session 使用可讀名稱。
- 更新主機工具時保留原本的 managed HERDR 選擇，並在事件訂閱建立後重新讀取快照，避免遺漏連線期間的變更。

### 已知限制

- 此候選版完整平台與 Agent 驗收尚未完成，尚不可標示為完整替代版；正式發布前必須完成候選安裝包驗證。
- Beta 僅供手動下載，不提供 OTA，也不會取代 Stable Latest。HERDR／Browser 分頁的釘選狀態僅在本次應用程式工作階段保留。
- 舊 Windows 工作區需重新綁定 WSL2。舊 session 資料保留，執行中程序不會跨環境搬移；Agent 原生還原依官方整合支援。
- 不相容的既有 HERDR server 不會自動停止或重啟，請先保存工作再處理版本遷移。
- 已設定的 WSL／SSH 主機保留原 binary 路徑；升級後請從「新增資料夾」選取該主機，確認使用 Yuzora 隨附 HERDR，按「更新主機工具」套用新版 client。此操作不會自動停止既有 server。
- macOS Beta 沒有 Developer ID 發行者身分、notarization 或 Gatekeeper 信任，首次開啟時可能被警告或阻擋；只應從 Yuzora 官方 GitHub Pre-release 下載。
- Windows Authenticode 尚未啟用，首次開啟時仍可能出現 SmartScreen 提示。

## [0.0.9-beta.2] - 2026-08-28

### 改善

- macOS Beta 改為不需 Apple Developer Program 憑證的 unsigned 安裝檔；Stable 版仍保留 Developer ID 簽章與 notarization 要求。

### 已知限制

- macOS Beta 沒有 Developer ID 發行者身分、notarization 或 Gatekeeper 信任，首次開啟時可能被警告或阻擋；只應從 Yuzora 官方 GitHub Pre-release 下載。
- Windows Authenticode 尚未啟用，首次開啟時仍可能出現 SmartScreen 提示。

## [0.0.9-beta.1] - 2026-08-24

### 新增

- ADE 可從 HERDR 公告的 Agent catalog 在所選 Space 直接啟動 Agent，支援明確選擇已驗證的 bypass-permissions 旗標；建立失敗時只清理由本次操作新建的 tab。
- 命令面板可依 blocked、done、working、unknown、idle 的優先順序搜尋並跳至 HERDR Agents，也可快速切換 Spaces。
- Terminal 複製／貼上同時支援快捷鍵與系統 Clipboard event；當 Tauri clipboard service 暫時不可用時會改用 WebView clipboard fallback，尚未取得控制權的 HERDR terminal 不會把貼上內容送入 server。

### 改善

- Windows 版只會連線 Windows-native HERDR；Yuzora 會如實顯示 HERDR snapshot 與事件回報的所有 Agent 身分與狀態，並依 Windows `PATHEXT` 診斷 `.exe`、`.cmd`、`.bat`、`.com` Agent 啟動器，但實際啟動仍由 HERDR 驗證。
- New Agent 遇到新 pane 尚在初始化時，只會在 terminal、tab、Space 身分維持一致且前景程序仍是 shell 時短暫重試；若 pane 已被其他程序接管則會安全停止並回收本次新建 tab。
- HERDR 沒有任何 Space、連線失敗、停止或不可用時，ADE 會提供建立 Space 與開啟本機資料夾的明確入口；本機 Terminal 沒有 workspace 時會開啟資料夾選擇器，不再靜默無反應。
- 建立第一個 Space 僅要求 `workspace.create`，並在後續 snapshot 驗證成功才回報完成；終端連線、split resize 與接管控制都會依 HERDR capabilities 安全停用。
- Native Preview child webview 的開啟、尺寸、可見性與關閉操作會依最新工作區、overlay 與 focus 狀態序列化，避免 preview 蓋住應用程式 dialog 或回到過期位置。

### 修正

- 修正外觀主題色無法即時套用與保存、English 設定頁仍混入繁體中文，以及 Logs 大量結果缺少可存取分頁與無效日期提示的問題。
- 修正 Agent Inspector 缺少可發現入口與鍵盤關閉後未回焦、Git 使用者／日期篩選選單無法以 Escape 正常取消的問題。
- 修正 Preview 拒絕危險 URL scheme 時沒有錯誤提示，以及 external child webview 在切換 Space 或關閉分頁後可能殘留的問題。
- 修正 SSH 驗證方式的可存取名稱互換、首次連線 host key 無法接受或拒絕後長時間卡住，以及 SFTP 刪除缺少遠端路徑安全檢查的問題。

### 已知限制

- 此為 Beta GitHub Pre-release，僅供手動下載測試；不會成為 Latest Release、不提供 OTA、不會更新 stable `latest.json` 或產品頁固定下載連結。
- Windows-native HERDR 透過 `wsl.exe` 啟動的互動式 Linux shell，不保證能讓 HERDR 看見其隱藏的 Linux descendant Agent process；Yuzora 不會以自行推測的 Agent 身分取代 HERDR 回報。
- 正式發布的 macOS 安裝檔會由 fail-closed workflow 完成 Developer ID 簽章與 notarization；Windows Authenticode 尚未啟用，首次開啟時仍可能出現 SmartScreen 提示。

## [0.0.8] - 2026-08-15

### 新增

- 以 HERDR runtime 取代原本的 AgentZone：工作區側欄現在可直接查看 Spaces、具名 Sessions、Attention 與 Agents，並把指定 HERDR terminal 以可和檔案並存的頁面開啟。
- HERDR terminal 頁面支援建立、聚焦、重新命名、移動與關閉分頁，以及 pane 的分割、縮放、交換、關閉和配置調整；預設為觀察模式，需要時可明確接管輸入控制。
- 新增唯讀 Agent Inspector，可查看 agent 的狀態與輸出，而不會在檢視時改變 HERDR runtime。
- 新增工作區信任確認；執行指令、Git 寫入、預覽與遠端檔案操作會在 native backend 再次檢查授權、路徑與資源限制。
- Git 分支選擇器新增 Local、Remote 與 Tags 分類、搜尋與狀態標記，支援 detached checkout、從 tag 建立 branch，以及大量變更的多選與批次操作。
- App 內的一般 Dialog 可依各自用途調整大小並保留偏好；Alert 類確認視窗仍維持精簡尺寸。

### 改善

- Git、SSH／SFTP、資料庫、LSP 與預覽等耗時操作加強取消、逾時、輸入大小與並行數限制，降低大型工作區或異常遠端回應拖慢介面的風險。
- Git revision 與檔案操作改用更嚴格的 OID、literal path 與 repository 邊界檢查，避免 branch、路徑或 symlink 被誤當成命令選項或越過工作區範圍。
- LSP 下載改由內建完整性 catalog 驗證來源、內容與 provenance；找不到可信 artifact 時會拒絕安裝，而不是繼續使用未驗證內容。
- Markdown 預覽改為與來源文件相鄰的連結頁面，並改善分頁拖曳排序、檔案拖放、圖片／SVG 預覽與工作區切換後的狀態恢復。
- Git 變更清單、diff、log 與 branch 操作改善大量資料下的載入、選取、虛擬化與 stale response 防護。
- 更新 Tauri、React、Vite、CodeMirror、資料庫／SSH 函式庫與其他開發相依套件。
- 重構產品網站與中英文導覽素材，套用目前的 Yuzora Logo，並改以更精簡的 ADE × HERDR 故事、light/dark theme、響應式功能展示與新版 Git／Terminal 影片介紹目前工作面。
- Windows 上的 HERDR public API 與事件訂閱改用 HERDR 0.8.0 的 named-pipe transport；當 server、protocol 與 schema 相容時，可使用 snapshot、runtime mutation 與即時事件，不再因作業系統固定停用。
- macOS 與 Windows 安裝檔內附經 SHA-256 固定的 Yuzora-managed HERDR 0.8.0 相容 binary；預設優先使用 PATH 全域安裝版，偵測不到時會自動退回內附版本。Windows 內附官方 protocol-19 preview package 與其 ConPTY runtime。

### 修正

- 修正開發模式重新載入時，Tauri event listener 清理可能拋出錯誤並略過 backend unlisten，造成殘留 listener 的問題。
- 修正 HERDR terminal 串流在第一次 flush 後可能停止更新，以及 snapshot／capability 暫時失敗後無法恢復或隱藏錯誤的問題。
- 修正 Git diff、log、branch checkout／cherry-pick 與工作區切換時，較舊的非同步結果可能覆蓋目前 repository 狀態的競態問題。
- 修正資料庫查詢取消、SSH／SFTP 傳輸、askpass 與預覽資源生命週期中的多個清理、逾時與錯誤回報問題。
- 修正提早釋放分頁結果後，下一次 MSSQL 查詢可能因 helper 控制訊息被中斷而失敗，以及無資料列的 stored procedure 回傳被誤判為串流結尾的問題。
- 修正 macOS 因系統拒絕有限的 process memory rlimit，導致 PostgreSQL／MSSQL query helper 無法啟動的問題；改以短週期 resident-memory watchdog 保留隔離與上限保護。
- 修正 Windows 工作區信任與路徑能力使用不穩定 metadata identity API，導致無法以 stable Rust 建置的問題；改由已開啟的檔案 handle 取得穩定 identity。
- 修正 HERDR／Markdown pseudo pages 被誤存成一般檔案分頁，導致重新啟動後嘗試以檔案方式還原的問題。
- 修正 Windows canonical path 的 `\\?\` 前綴出現在 HERDR 診斷與工作區信任介面；顯示路徑會正規化，但 backend 仍使用原始 canonical identity 執行授權與撤銷。

### 已知限制

- Yuzora 桌面版目前只發佈 macOS 與 Windows 安裝檔；Linux 僅作為 CI／測試 host，不是支援的桌面發佈平台。
- HERDR 功能取決於實際選用 binary 的版本、protocol 與 schema；不相容或缺少必要 method 時會停用對應操作並顯示原因。
- macOS 上以 ⌘Q 結束應用程式時不會提示未儲存的變更；請改以關閉視窗的方式離開。
- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現 Gatekeeper 或 SmartScreen 提示。

## [0.0.7] - 2026-07-26

### 改善

- 其餘所有背景操作（開啟工作區、檔案清單讀取、日誌記錄、語言伺服器設定存取、Agent 執行環境偵測、搜尋啟動等）移出主執行緒，消除最後一批可能造成介面瞬間卡頓的來源。加上 0.0.6 的工作區切換改善，現在除了必須在主執行緒執行的原生預覽視窗操作外，所有背景工作都不會佔用介面執行緒。

### 已知限制

- macOS 上以 ⌘Q 結束應用程式時**不會**提示未儲存的變更。此路徑受上游框架限制，應用程式收不到任何可攔截的事件；請改以關閉視窗的方式離開。
- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現安全提示。

## [0.0.6] - 2026-07-26

### 新增

- 關閉視窗時若有未儲存的變更，會先詢問要儲存、不儲存或取消；選擇儲存但寫入失敗時不會關閉，內容不會遺失。
- AgentZone 找不到可用的 JavaScript 執行環境時，改為在啟動 Agent 之前顯示安裝指引，逐一列出 Bun、Deno 與 Node.js 的偵測結果與安裝連結，不再只給一句錯誤訊息。
- Logs 匯出可選擇去識別化，移除完整路徑、主機與 IP、帳號、SSH 指紋與憑證後再交出，方便附在公開的問題回報。
- 診斷記錄可依「每次啟動」分組檢視與篩選，匯出時另附各次啟動的摘要（版本、平台、起訖時間、效能峰值），便於回報時對齊當下狀況。

### 改善

- 切換工作區時介面不再卡頓：切換過程中視窗維持可操作，不會出現整體凍結。
- 切回開過的工作區時，git 面板不再從空白開始——會先顯示離開時的內容，背景更新完成後再換成最新狀態。
- 檔案樹的展開狀態與捲動位置會跨工作區切換保留，切回去不必重新一層層展開。
- 切回工作區會恢復先前開啟的編輯器分頁。
- 首次開啟工作區時各面板並行載入，不再逐一等待。
- 終端機在高速輸出（例如 `yes`、`find /`）下大幅減少送往介面的事件量，同時輸入的回顯延遲明顯降低；輸出量超過上限時會顯示明確的截斷提示而非靜默丟棄。
- 狀態列的系統佔用改為顯示「應用程式本體與其管理的背景程序」的總量，滑鼠停留可看到本體與子程序的分解。
- 終端機分頁新增總數上限，達到上限時顯示明確訊息並指出要到哪裡關閉，而非靜默失敗。
- Agent 首次啟動需要下載外部 adapter 時，不再被誤判為連線逾時。
- 內建與社群的 ACP adapter 改為釘選版本，避免每次啟動抓到不同版本造成行為不一致。

### 修正

- Windows 上路徑含空白的執行檔（例如安裝在 `Program Files` 的工具）不再因為引號處理而啟動失敗。
- Agent 連線失敗後不會再誤關仍在使用中的工作階段；重試改為逐次拉長間隔，不再無限重試。
- 修正診斷記錄匯出遇到非 ASCII 內容（中文、箭頭、表情符號）時會中斷並清空目標檔案的問題。
- 修正 Agent 啟動失敗時可能把環境變數的值當成執行環境名稱寫進記錄的問題。

### 已知限制

- macOS 上以 ⌘Q 結束應用程式時**不會**提示未儲存的變更。此路徑受上游框架限制，應用程式收不到任何可攔截的事件；請改以關閉視窗的方式離開。
- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現安全提示。
- Windows 強制中止或已脫離應用程式管理的外部子程序，仍可能需要作業系統自行完成回收。

## [0.0.5] - 2026-07-23

### 新增

- Terminal 字體大小可在設定中調整，已開啟的本機與 SSH 終端機會立即套用並保留設定。

### 改善

- 隱藏的 Terminal 會限制暫存輸出並在重新顯示時補上內容，降低多個背景終端機持續輸出造成的介面卡頓。
- Terminal 內容區不再顯示右鍵選單，讓滑鼠操作可交給互動式 TUI；Terminal 分頁的重新命名與關閉選單仍然保留。
- 只有實際進入 Agent 功能時才準備外部 ACP 程序，單純開啟或切換工作區不再自動啟動。

### 修正

- 關閉應用程式時會主動結束 Terminal、Agent、LSP、Git、SSH 與預覽服務的背景程序，降低 Windows 關閉後仍有程序殘留的情況。
- Windows 的背景程序與 WSL profile 探測不再彈出額外的命令列視窗。

### 已知限制

- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現安全提示。
- Windows 強制中止或已脫離應用程式管理的外部子程序，仍可能需要作業系統自行完成回收。

## [0.0.4] - 2026-07-23

### 新增

- Windows 可在 Terminal 設定中選擇命令提示字元、Windows PowerShell、PowerShell 7、WSL 預設環境或已安裝的 WSL 發行版。
- 新增 Terminal profile 下拉選單；建立終端機時可以臨時改用其他 profile，不會改變預設設定。
- 自訂 Terminal profile 可分別設定執行檔、每行一個啟動參數，以及原生 Windows 或 WSL 工作目錄策略。

### 改善

- 改善 Windows 中文輸入法在 Terminal 中遺失、重複送出或組字位置不正確的問題。
- Windows 可切換游標跟隨或固定 TUI 輸入框模式，讓全螢幕終端程式中的中文組字位置保持可見。
- 從 WSL 網路路徑開啟工作區時，會使用相符的發行版與 Linux 工作目錄啟動 Terminal。

### 已知限制

- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現安全提示。
- Windows 中文輸入法候選視窗仍可能受輸入法與 WebView2 版本影響；遇到定位不穩定時，可在 Terminal 設定改用 TUI 輸入框。

## [0.0.3] - 2026-07-22

### 新增

- AI agent 對話介面全面改版：工具活動聚合為可展開的步驟鏈，訊息支援表格、巢狀清單等完整 Markdown 格式，程式碼區塊可一鍵複製。
- Pi 內建執行環境隨應用程式出貨，不需另外安裝社群轉接器；設定中可一鍵切換回社群版本，既有對話在兩種環境都能續聊。
- Agent 的提問（選項、確認、文字輸入）以互動表單呈現，可以直接作答，不再只能取消或卡住。
- 子代理（sub-agent）呼叫有專屬卡片，顯示代理類型與任務內容；Claude 子代理的工具過程以縮排嵌套呈現。
- 對話中即時顯示 context 用量與累計費用；輸入框上方彙總本回合的檔案變更行數。
- 模型與思考深度選單改為可搜尋，執行期間也能切換；agent 執行中可直接送出下一句補充指示。
- Agent 對話支援 Pi 內建指令（/compact、/session、/name 等）。
- 「關於與更新」現在會列出目前版本及可用更新帶來的主要改變。

### 改善

- 應用程式內、GitHub 下載頁面與更新通知會顯示一致的版本說明。
- Terminal 的輸入法組字視窗會跟隨實際輸入位置。
- Changelog 改用白話整理功能、改善與已知限制，不再列出內部開發細節。

### 已知限制

- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現安全提示。
- Windows 上 AI agent 功能尚有已知問題，將於後續版本處理。

## [0.0.2] - 2026-07-16

### 新增

- 可直接在設定中檢查、下載並安裝新版本。
- 「關於與更新」會顯示應用程式實際執行的版本。

### 改善

- 下載更新時會顯示進度；失敗後可直接重試，不必重新檢查版本。
- 安裝前會提醒儲存尚未完成的文件，並在使用者確認後才重新啟動。
- Windows 自動更新統一使用 MSI 安裝格式，降低不同安裝方式混用造成的問題。
- 更新入口只顯示在設定中的「關於與更新」，不會打斷日常工作。

### 已知限制

- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現安全提示。

## [0.0.1] - 2026-07-13

### 新增

- 在同一個工作區中使用 AI agent、程式碼編輯器、Terminal、Git、SSH 與資料庫工具。
- 支援程式碼診斷、補全、格式化，以及 Markdown 即時預覽。
- 可保存最近使用的工作區與 agent 對話，重新開啟後繼續工作。
- 可查看 Git 變更、提交紀錄與分支，並在執行具風險的操作前取得提醒。
- 提供本機網站預覽、開發伺服器偵測與應用程式 Logs。

### 修正

- 改善從 Finder 或 Dock 開啟時，AI agent 無法取得登入資訊的問題。
- 改善 Windows 工作區與語言工具的路徑相容性。
- SSH 連線失敗時會留下可供排查的紀錄。

### 已知限制

- macOS 與 Windows 安裝檔目前尚未完成作業系統簽章，首次開啟時可能出現安全提示。
