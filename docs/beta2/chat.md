# 在同一個 tab 並排 Chat 和 Terminal

1. 在 **Settings › Mods & Templates › Layouts** 選內建的 `yuzora-chat`。舊版自行複製的 layout 仍保留當時的切換方式。
2. 在左邊啟動 `claude`、`agy`、`codex` 或 `pi`，用標頭的向右分割按鈕新增一個 pane。
3. 點左邊的 **Chat**，右邊保留 **Terminal**。右邊也可以啟動另一個 agent 再切到 Chat。一般 shell 會保留終端機。
4. 切回 **Terminal** 就能操作同一個 CLI。焦點在 Chat 時也可以按 `⌘⇧J` 或 `Ctrl+Shift+J`。切換不會重新啟動 agent。

收合右側邊欄後，最下方仍顯示 Yuzora 在本機的 CPU 和記憶體用量與走勢。點擊可開啟[效能監視](perf.md)，移動滑鼠對照同一時間的讀值，點一下固定取樣點。下方可在 **CPU** 和 **Memory** 間切換排序。也可用 `yuzora do yuzora-perf.toggle` 開關明細。

## 輸入與附件

- **Enter** 送出，**Shift+Enter** 換行。輸入 `@` 找檔案、`/` 找指令。輸入框空白時用上下鍵取回這個 pane 送過的訊息。
- 完整打出指令名稱後按一次 **Enter** 就會執行，清單裡沒有的指令也會照樣送出。只打了開頭時，Enter 會先補完。指令只把結果印在 CLI 裡時，Chat 會提示到 Terminal 查看。Claude 的 `/context` 會在對話裡列出各類用量。Claude 和 agy 的 `/keybindings` 會在終端機裡開編輯器，請到 Terminal 執行。CLI 不認得的指令會回到輸入框，並說明原因。
- 從 Chat 送出 `/new` 或 `/clear` 時，agent 沒有在執行就會立刻清空對話。在 Terminal 輸入時，等新對話的第一則訊息出現才會換過去。
- 送出前 Chat 會先讀 CLI 的輸入框，貼上後要看到文字出現才按 Enter。輸入框裡有你自己在 Terminal 打的文字、Chat 讀不到那個輸入框，或 CLI 正開著選單時，訊息不會送出，文字留在 Chat，並說明原因。CLI 在空白輸入框裡顯示的灰色建議不算你打的文字。
- 送出後 2 秒仍不確定 agent 有沒有收到時，會顯示 **Checking whether … got this…**，並繼續比對輸入框與對話紀錄。確定沒收到時，文字才會回到 Chat，所以同一則訊息不會送出兩次。agent 一直沒有反應，或 Chat 的連線中斷時，無法判斷結果，請到 Terminal 查看。
- 按下停止時，還沒被 agent 讀到的訊息會回到 Chat 的輸入框，接在現有草稿後面，不會留在 CLI。取消提問時，已經寫好的答案也一樣。
- 在 Codex 的輸入框開頭或空白後輸入 `$`，接著打技能名稱或說明來縮小清單。用上下鍵選擇，按 **Tab** 或點選後繼續輸入，**Esc** 關閉清單。優先列出[目前工作階段提供的技能](https://developers.openai.com/codex/skills/)，包括外掛。尚未收到清單時會先讀取該機器上專案與使用者的技能目錄。
- 按 **＋** 或把檔案拖進 Chat，一次最多八個。一般檔案預設傳路徑。按附件上的 **Path** 改成 **Text** 可直接附上最多 16 KiB 的 UTF-8 內容，再按一次切回路徑。送出前可按 **×** 移除。
- 在本機，Claude Code、Codex 和 agy 會逐張接收 PNG、JPEG、GIF 或 WebP。Chat 確認 CLI 顯示附件後才送出。若 CLI 沒有確認，請切到 Terminal 查看原始輸入。pi 接收圖片路徑，能否讀取取決於該模型與已啟用的工具。
- 遠端 Space 請用 `@` 選遠端檔案，或將本機小檔案切成 **Text**。Chat 不會把本機路徑當成遠端路徑。

### 檢視圖片

對話中的圖片和 Mermaid 圖放在固定 **320 × 200** 的框內，原比例置中。圖片太大會縮小，小圖保留原尺寸。只有當欄位放不下時，外框才會跟著縮小。

點一下附件縮圖、訊息或工具結果裡的圖片，就會在獨立的 **880 × 620** 預覽窗開啟該張圖。**Fit** 顯示全圖，**1:1** 顯示點陣圖原尺寸。按 **＋**、**−** 逐級縮放，放大後可拖曳圖片或用觸控板和滾輪平移。按 **Esc** 或右上角的 **×** 回到原本的對話。

## 模型、思考與上下文

點輸入框下方的模型名稱，窄 pane 可點圖示，會開啟同時列出模型與 **Effort** 的面板。超過 8 個模型時可以直接打字搜尋。↑／↓ 移動反白，點模型或按 Enter 才切換。←／→、點擊或拖曳調整強度，連續調整只送出最後的值。Esc 關閉。Chat 草稿會保留。

清單以該終端機裡的 CLI 列出的為準。第一次開啟時，Chat 在背景讀一次 CLI 自己的清單，之後沿用。同一台機器上的另一個 session 已經讀過時，會先顯示那一份，讀完再換成自己的。下列情況會重新讀取：終端機裡換了一個 agent 行程、pi 開過 `/scoped-models`、`/login` 或 `/logout`、目前的模型不在清單裡，或選到的模型已經不存在。讀不到時可以從面板開啟 CLI 自己的清單。

按鈕只顯示 CLI 確認過的模型與強度，無法確認時只顯示 agent 的名稱。切換途中，清單裡選到的那一項會標示進行中。CLI 沒有接受時會顯示錯誤，並回到實際使用的模型。

切換後馬上送出的訊息會等切換完成才送進 CLI。切換失敗或遲遲沒有完成時，訊息不會送出，文字回到輸入框。等待時按停止也會取回訊息，並中止切換。

切換時 Chat 會代為操作 CLI，畫面上看不到它的選單。這些情況不會切換，並說明原因：

- agent 正在執行，或 CLI 開著提問、授權或選單。
- 需要輸入斜線指令，而終端機裡有尚未送出的文字。切換 Codex、pi 與 agy 的模型、調整 agy 的強度，以及第一次讀取這三者的清單都屬於這一類。
- 終端機太矮，看不到完整的清單或「只套用到目前 session」的按鍵提示。請把 pane 拉高再試。

各 CLI 的差別：

- Claude Code、Codex 與 pi 只改目前的 session。CLI 若回報已存成預設值，Chat 會顯示 **… saved this as your default model.**。Claude 若問 **Switch model?**，會以一般提問顯示。後面還沒套用的選擇要在回答後重選。
- **agy 會把選擇存成使用者的預設值**，它沒有只限目前 session 的選項。
- Codex 只回報目前模型的強度清單。其他模型先顯示同一份清單，切換後以 Codex 回報的值為準。

自己輸入 `/model` 時，CLI 的清單會照樣顯示在 Chat。滾輪、觸控板或 ↑／↓ 移動反白列，Page Up／Page Down 逐頁移動。模型旁邊能調整強度的清單可以用 ←／→。pi 的選單若提供 **Scope**，可以點它或按 Tab 在全部模型與限定清單間切換。在這裡或在 Terminal 選的模型會同步到按鈕。

下表是 Chat 代為切換的方式。括號內是按鍵沒有作用時改用的指令。

| CLI | 模型 | 思考強度 | 剩餘上下文 |
| --- | --- | --- | --- |
| Claude Code | `Alt+P` 開啟的清單（`/model`） | 同一份清單裡的 ←／→ | 依設定的視窗上限與最後一次請求的 token 數換算，或讀取[狀態列](https://code.claude.com/docs/en/statusline)的剩餘比例 |
| Antigravity CLI（agy） | `/model` | `/effort` | 從[輸入框分隔線的 `ctx` 指標](https://antigravity.google/docs/settings/?tab=cli)換算剩餘比例 |
| Codex | `/model` | `Alt+.`／`Alt+,`（`/model`），max 與 ultra 一律從 `/model` 選 | 讀取底部狀態列的 context 欄位 |
| pi | `/model` | `Shift+Tab`（`/thinking`） | 從底部狀態列的使用率換算 |

圓環顯示剩餘上下文比例，帳戶的每週用量不參與計算。不知道比例但知道 token 數時，改為顯示已使用的 token 數。Codex 與 pi 連視窗大小都不知道時不顯示圓環。寬度不到 180 px 的 pane 也不顯示。提問或選單蓋住狀態列時，保留上一次的數字。登入、帳號權限或無法識別的選單可在 Terminal 完成。

從內建聊天版面的選單啟動本機預設 `claude` 或 `agy` 時，Yuzora 只對這次啟動加上狀態資訊，保留現有 Claude 狀態列和 agy 其他指標。Claude 的新對話在第一次 API 回覆後才可能有數字。已設定 [`CLAUDE_CODE_AUTO_COMPACT_WINDOW`](https://code.claude.com/docs/en/env-vars) 時會優先使用這個上限，避免自訂狀態列重複換算。手動從 shell 啟動的 agy 可在 `/config` 的 **Usage Indicators** 勾選 **Context window**。遠端、WSL 和帶參數的自訂啟動保留原指令。

點圓環會開啟 **Context** 面板，列出已使用與剩餘的份量。Chat 不會在背景輸入 `/context`。在 Claude 或 agy 的面板按 **Check now** 或 **Show the breakdown** 才會查詢，之後改用 CLI 回報的可用空間。Claude 的報告會額外扣掉自動壓縮的預留空間，所以百分比可能比狀態列低。Claude、Codex 與 pi 的面板另有 **Compact now**，會送出 `/compact`。

## 閱讀與操作

- 連續的思考會合成一組，夾在中間或接在後面的搜尋、讀檔與網頁查詢也算在內。進行中會展開思考文字，夾在中間的查詢要點開才列出。結束 0.9 秒後收成 **Thought for …**，時間從這一組開始算到結束。思考內容限於 CLI 寫進對話的可見摘要。有摘要的 **Context compacted** 也能展開。
- 其他工具調用合成一組，一律收成一列，不會自動展開。執行中顯示正在跑的那一次，例如 **Running** 加上指令，展開後改為 **Working**。兩次調用之間顯示 **Used N tools**，時間停住。
- 沒有工具在執行時，那一列顯示圖示、次數、失敗數、拒絕數和時間，例如 **Used 3 tools, 1 failed, 1 declined**。圖示最多 6 個，更多時顯示 5 個和 **+N**。時間是工具實際執行的時間，同時執行的只算一次，不含提問與被拒絕的調用。有一次的時間不明時就不顯示。等你授權或回答時顯示 **Waiting for you**。
- 點標頭展開整組，再點各項查看參數、輸出和圖片。內容在點開時才讀取，參數與輸出各保留最多 60,000 個字元。點開某一項之後，那一組會保持展開，直到你收起它。右鍵可複製該工具的結果。
- 最後一則回覆下方可以複製文字、在這個 pane 暫時標示有幫助或沒幫助，或把上一次的提示放回輸入框。標記不會傳給服務商。取回提示時會保留現有草稿，請自行確認附件再送出。較早的訊息可按右鍵複製。
- agent 的提問與授權請求見下方〈提問、授權與選單〉。**Esc** 先關閉 Chat 自己的清單，再關閉 CLI 的選單或取消提問，最後才停止執行中的 agent。訊息寫到一半時也可以用，文字會保留。執行中也可以用停止按鈕。
- agent 結束後對話會保留。未完成的工具標示 **Interrupted**，輸入框上方顯示 **Agent session ended** 與 **Back to Terminal**。這時送出的訊息會留在輸入框，請先在 Terminal 重新啟動 agent。
- 對話支援 CLI 紀錄中的點陣圖片、agy 目前對話的上傳檔，以及本機工作資料夾內獨立成行的 Markdown 圖片，例如 `![預覽](images/result.png)`。不自動連線到圖片網址。每張圖片最多 8 MiB、約 1,678 萬像素，超過限制或格式不支援時保留文字或顯示無法預覽。
- 每個 pane 只顯示自己那個 CLI 的對話。同一資料夾開了多個 Codex 或 pi 時，Chat 依行程開啟的檔案、啟動時指定的對話 ID，以及終端機上的訊息來判斷。還不能確定是哪一份時，對話保持空白，送出第一則訊息後通常就能確定。pi 可以用 `pi --session-id <id>` 為每個 pane 指定不同的 ID。

## 提問、授權與選單

CLI 等你回答時，輸入框上方會出現卡片。問題全文、選項與說明分開顯示，內容太長時各自捲動。問題從開頭顯示。放不下時，實際在問的那一句會固定顯示在選項上方。pane 太矮時，整張卡片一起捲動，輸入框只留一行。

新的卡片出現後半秒內，選項的顏色較淡，點選和按鍵都不會作答，避免按到上一題的動作落在下一題。卡片移動位置或被其他清單蓋住後，也要再等半秒才能點選。取消隨時有效。

- **選擇**：點選項，或在輸入框空白時按 1–9。數字與 CLI 的編號相同。也可以用 ↑／↓ 移動再按 Enter。Enter 只選目前反白而且看得到的選項，捲出畫面時會先捲回來。CLI 還有選項沒畫出來時，清單頭尾會顯示 **3 more above** 這類按鈕，點一下或繼續按方向鍵就會帶出來。
- **複選**：點選項或按空白鍵打勾，再按 **Submit** 或 **Done**。Chat 無法確認有沒有打勾的項目會標示為不明。
- **自己寫答案**：點鉛筆那一列，或直接打在下方的輸入框後送出。鉛筆那一列的欄位可以用 Shift+Enter 換行。pi 的單行欄位會把換行合成空白，卡片會先說明。複選題寫到一半按 **Submit** 時，會先送出寫好的文字。複選題裡已經給過的自填答案，把欄位清空就會收回。問題出現前就在輸入框裡的草稿，接著改寫也一樣，要再按一次 Enter 才會當成答案。在 Terminal 的答案欄位裡打的字，會出現在卡片的欄位裡。
- **多個問題**：上方有分頁，用 ←／→ 或點分頁前後切換，最後一頁確認送出。換頁不會送出寫到一半的文字，它會留在那一頁。窄或矮的 pane 不顯示分頁。
- **授權**：先顯示請求內容，再依 CLI 的順序、字句與編號列出全部選項。pane 較窄或選項較長時各佔一列。輸入框空白時按 Enter 不會允許任何請求：請點選項、按數字，或先用方向鍵移到選項再按 Enter。
- **取消**：按 Esc 或 **×**。

終端機放不下整個授權請求時，Chat 會用對話紀錄裡的內容補上，但只在剛好有一個請求和畫面上的每一行都相符時才這麼做。有多個相似的請求，或指令由變數、字串相加組成時，卡片維持終端機上的內容。補不齊時，卡片會說明缺少的部分，停用會允許執行的選項，並提供 **Open the terminal**。拒絕與取消仍可使用。

送出前會重新讀取終端機。問題或選項已經不同時不會送出，寫好的文字會回到輸入框，並說明原因。答案和訊息一樣，確定沒送到才會交還。無法從 Chat 完成的操作也會說明原因。

| CLI | 提問方式 | 要注意的地方 |
| --- | --- | --- |
| Claude Code | AskUserQuestion、權限請求、plan 確認 | 終端機的純文字看不出目前在哪個分頁。對話紀錄也沒有這次提問時（例如 Code Mode），Chat 依問題第一次出現的順序判斷。若在答到一半時才打開 Chat，分頁標示可能不準，答案仍會送到畫面上的那一題 |
| Codex | `request_user_input`（Plan mode）、`request_user_input_async`、命令與修改授權 | 非同步提問不會擋住 agent。同一次提出的多題各有一頁，答完以一則一般訊息送出。授權或選單蓋住這張卡片時，已經選好的答案會保留。Esc 或 **×** 只在 Chat 收起卡片，之後仍可用訊息回答。以 `/` 開頭的訊息是指令，不會當成答案。選項上的備註顯示在該選項下方，選它時一起送出 |
| pi | extension 的提問：pstack 的 `ask_user_question`、`@vanillagreen/pi-questions`、`@juicesharp/rpiv-ask-user-question` 與 pi 範例的 `questionnaire` | pstack 的題組只能依序回答，不能回到前一題。它的複選一次選一項，已選的項目在 Chat 裡保持打勾，但不能取消 |
| agy | 提問、授權 | 在多題的頁面取消，會略過剩下的題目。攔截提問的 hook 可能讓 CLI 不畫出問題。Chat 會顯示那個問題並說明無法回答，取消會停止這一輪，之後可以請 agy 再問一次 |

其他清單（例如 Claude 的 `/theme`）以同樣的卡片列出。無法拆成選項的畫面（例如 Codex 的 `/config`）會顯示原文、方向鍵與 Enter 等按鈕，以及畫面提示裡提到的按鍵。畫面能輸入文字時另有一個欄位。會結束 CLI 或開啟編輯器的按鍵不提供。登入畫面請到 Terminal 完成。反白的那一列不在畫面上時，會提示把 pane 拉高，並停用 Enter。Claude 的 `/memory` 會顯示 Auto-memory 的狀態，要改這個開關請到 Terminal。

Chat 不認得的畫面（例如全螢幕檢視或編輯器）會原樣列出，並提供方向鍵、Enter、Esc、文字欄位、**Open the terminal** 與 **Close**。在欄位裡打完字按 Enter，會連同 Enter 一起送進那個畫面。輸入框空白時的 Enter 不會送進去。畫面看起來是請求、但讀不出內容時，卡片會請你到終端機回答，也不提供 Enter。

## 已知限制

- 在 Chat 選答案的同一瞬間又在 Terminal 按鍵時，Chat 的選擇仍可能落到下一個提問。Chat 在送出每組按鍵前才核對畫面，核對與按鍵之間的空隙無法完全消除。
- Windows 上 Chat 不會發現 CLI 已經結束，要等終端機本身的程式結束才會顯示 **Agent session ended**。
- Codex 使用自訂的 `CODEX_HOME` 時，macOS 與 Linux 上的 Chat 會從 Codex 行程開啟的檔案得知位置。Windows 上無法列出這些檔案，只認得 `~/.codex`，其他位置的對話不會顯示。自訂 prompt 在所有平台都只從 `~/.codex/prompts` 讀取。
- Codex 由共用的背景服務執行時，Chat 只在最近 31 個有紀錄的日子裡尋找 `codex resume <id>` 的對話，在最近兩個日子裡尋找用 `/resume` 接續的對話。更早的不會顯示。
- 另一台 machine 上，同一資料夾裡第二個還沒收過訊息的 Codex，在第一個的 Chat 沒打開時，可能顯示第一個的對話。
- 很矮的 pane 裡，CLI 會省略部分內容或選項。Chat 補不齊時會停用允許執行的選項，或說明無法從這裡回答。Claude 與 Codex 的模型也不能切換，因為看不到「只套用到目前 session」的提示。請把 pane 拉高，或到 Terminal 操作。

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
| Yuzora 自己的元件 | [ai-question.js](../../app/defaults/mods/yuzora-chat/ai-question.js) | 提問、選單與其鍵盤操作 |
| Yuzora 自己的元件 | [panel.js](../../app/defaults/mods/yuzora-chat/panel.js) | CLI 其他畫面的原文、按鍵與輸入欄位 |

思考、寫作中與「Thinking」流光等動態由 [live.rs](../../app/src/yuzora/chat/live.rs) 的 `Spark`、`Orbit`、`Pulse`、`Shimmer`、`Chevron` 繪製，移動時不重跑 JS。規則與成本見 [motion.md](motion.md)。GPUI 的 JS 介面沒有模糊、縮放、進出場與 hover 漸變，這些地方直接切換。

## 檔案對照

### mod（`app/defaults/mods/yuzora-chat/`）

| 檔案 | 負責 |
| --- | --- |
| `main.js` | 連線、草稿、送出、焦點，以及把上面的元件接在一起 |
| `header.js` | pane 標頭與 Chat／Terminal 切換，與 `yuzora-chat-pane` 的同名檔案保持一致 |
| `thread.js`、`groups.js` | 對話列的快取與測量。哪些項目合成一組、何時展開（純函式） |
| `ai-*.js`、`panel.js` | 見上方〈GPUI 元件對照〉 |
| `controls.js` | 選項與模型的判斷（純函式） |
| `ui.js`、`scroll.js`、`popover.js` | 色盤與圖示、有高度上限的捲動區、浮出面板 |
| `chatd.js`、`draft.js`、`reveal.js`、`mermaid.js` | 與 Rust 服務的連線、終端機草稿、逐詞顯示、圖表 |

### crate（`app/crates/yuzora-chat/`）

| 檔案 | 負責 |
| --- | --- |
| `src/lib.rs` | 本機服務與各項要求：送出訊息、回答、按鍵、取回文字 |
| `src/hub.rs`、`src/hub/*.rs` | 每個終端機一個 session。讀畫面與對話紀錄，只送出有變的部分。資料夾內是測試與量測（`bench.rs`） |
| `src/hand.rs` | 把文字與按鍵送進終端機，並依送出的順序排隊 |
| `src/hc.rs`、`src/host.rs`、`src/host/*.rs` | 與 herdr-core 的連線。讀取本機、遠端、WSL 與 Windows 的檔案和行程 |
| `src/agent.rs`、`src/{claude,codex,pi,agy}.rs` | 辨認 agent，找出並解析各 CLI 的對話紀錄 |
| `src/chat.rs`、`src/parse.rs` | 各 CLI 共用的對話內容。沒有相依套件的解析函式，Kani 也會引入 |
| `src/ask.rs` | 對話紀錄裡尚未回答的提問，提供畫面放不下的全文 |
| `src/screen.rs`、`src/screen/*.rs` | 各 CLI 的畫面文法。`dialog.rs` 是共用的 `Dialog` |
| `src/input.rs` | 回答一個 `Dialog` 要按哪些鍵（純函式） |
| `src/switch.rs` | `choices` 與 `switch`：讀取和切換模型、強度 |
| `src/files.rs`、`src/context.rs` | `@`、`/` 與 `$` 的清單。啟動 agent 時加上的上下文指標 |
| `src/media.rs`、`src/mermaid.rs` | 對話中的圖片與 Mermaid 圖 |
| `tests/screens/`、`tests/tui.pl`、`tests/ask.pl` | 各 CLI 的畫面樣本與預期結果，以及測試用的假 agent |
| `spec/*.tla` | 讀畫面的時機（`Tick`）與檔案監看（`Watches`）的 TLA+ model |

App 端是 `app/src/yuzora/chat.rs`（`yuzora:chat` 模組與圖片）、`app/src/yuzora/chat/live.rs`（執行中的標記）和 `app/src/window/yuzora_chat.rs`（每個 pane 的 Chat 與焦點）。

`max_h` 不能和 `overflow_y_scrollbar` 一起用，內容會被截斷而且捲不動。有高度上限的清單一律用 `scroll.js` 的 `scrollArea`。例外是卡片裡固定在選項上方的那一句，它用 `overflow_y_scroll`，沒有捲軸。

### 提問與切換的流程

1. `screen/<cli>.rs` 把畫面讀成 `Dialog`，再用 `ask.rs` 的提問補上全文。`id` 由看得到的內容算出，游標移動不會改變它。
2. mod 送出 `answer {terminal, prompt: {id}, act}`。`act` 是 `pick`、`toggle`、`text`（寫在某個選項下時另帶 `on`）、`submit`、`page` 或 `cancel`。`ai-question.js` 的 `Gate` 決定卡片何時接受輸入：畫出來、沒被蓋住滿 500 ms 才收按鍵，點選還要求位置沒動過，而且按下與放開都在同一張卡片上。CLI 的其他畫面（`panel.js`）與模型清單用同一個 `Gate`。mod 依序送出，前一個失敗就丟掉後面排隊的。
3. `answer` 重新讀畫面，不是同一個提問就拒絕：`id` 不同，而且種類、選項、編號或分頁也對不上（`Dialog::same`）。`input.rs` 算出按鍵，每組按鍵與貼上之前都再核對一次，每一步都等畫面變了才繼續。
4. 其他畫面的按鍵走 `keys`，並以 `prompt: {id}` 或 `panel: <id>`（畫面沒有 id 時為 `true`）指明是給哪個畫面的。畫面已經換掉時回覆 `{stale: true}`，按鍵不會送出。
5. 文字與按鍵都由 `hand.rs` 直接寫入終端機，不用 herdr-core 的 `terminal.send` 與 `terminal.keys`。那兩個會在使用者打字時先擱著，之後才送到當時的畫面。同一個終端機的要求依序執行，停止與取消會插到最前面，並放棄還在等的要求。
6. `switch {terminal, model, effort}` 與 `choices {terminal}` 執行期間持有該終端機的 `Hands.menu`，hub 不會把 CLI 的選單送到 Chat，因此不會閃過。
7. `send` 先讀 CLI 的輸入框（`screen::typed`）。Codex 的輸入框依形狀辨認，與底部狀態列的內容無關。`Hands.sent` 記得最近 20 則從 Chat 送出的文字，輸入框裡全是這些文字時才會清空，並以 `back` 交還給 mod。CLI 的灰色建議無法從文字分辨，所以先打一個字看它會不會消失，再把那個字清掉。`back {terminal}` 在停止或取消後做同一件事，最多等 2.5 秒。
8. `send` 與 `answer` 在 2 秒內回覆 `{ok}`、`{error, back}`，或 `{unknown: n}`。最後一種表示還不知道結果：服務繼續比對輸入框與對話紀錄，之後以事件 `{ev: "settled", unknown: n, sent, back, error}` 說明。`back` 只在文字確定不在 CLI 裡時出現一次。
9. agent 的行程結束或終端機關閉時，hub 送出 `ended: true`，收起提問與面板，不再讀那個畫面。`terminal.get` 失敗不算結束，1 秒後再問一次。

CLI 改版時，先把新畫面加進 `app/crates/yuzora-chat/tests/screens/` 和 `expected.json`，再改文法。

[視窗](../../app/src/window/yuzora_chat.rs) 讓每個 pane 的 header mod 在切到 Chat 時佔滿該 pane。每個副本各有一個輸入框、虛擬清單和連線。共用的 [Rust 服務](../../app/crates/yuzora-chat/src/lib.rs) 會檢查目標終端和前景程序。圖片只傳遞短效代號，由 [原生元件](../../app/src/yuzora/chat.rs) 在背景載入。

## 效能

- 沒有 view 顯示這個 Chat，或 agent 已經結束時，hub 不讀畫面。顯示中而且閒置時每秒讀一次，所以在 Terminal 開啟的選單也會出現。agent 執行中約每 125 ms 讀一次，等你回答時約每 600 ms 讀一次。
- 送出按鍵後約 8、15、30 ms 各讀一次畫面，之後每 15 ms 讀一次，直到畫面改變後 100 ms 或滿 600 ms，再逐步放慢。遠端機器的間隔較長。
- 對話更新不含工具的參數與輸出，展開時才用 `tool` 讀取。
- JS 端只重建有變的列，每個事件只重畫它影響的部分。

| 項目 | 結果 | 量法 |
| --- | --- | --- |
| 逐字回覆時 App 執行的指令數 | −35%（每秒 3.30 億 → 2.16 億），CPU 11.3% → 9.2% | `scripts/bench.py --set chat` |
| 執行工具時 | −40%（1.41 億 → 0.85 億），CPU 5.5% → 4.5% | 同上 |
| 思考中 | −44%（1.45 億 → 0.81 億），CPU 5.5% → 4.3% | 同上 |
| 打字 | −20%（1.53 億 → 1.23 億），CPU 6.0% → 5.7% | 同上 |
| 閒置 | 沒有變快（0.47 億 → 0.53 億，兩版的範圍重疊） | 同上 |
| 每秒喚醒次數 | 執行中約 115–137 → 239–248，增加約一倍 | 同上 |

以上是 0.1.11 與 0.1.12 的 release build 在同一台 Mac 上交替跑 5 輪的中位數。當時機器有其他負載（load 16–27），所以以指令數為主，CPU 只供參考。

Rust 端的量測使用合成對話，並把傳送的位元組數和 commit `0f4b513a` 比較。要比較時間，請在同一台機器上另外跑那個 commit：

```sh
cargo test --locked --release -p yuzora-chat --lib -- --ignored --nocapture --test-threads 1 bench_
```

### 回歸測試

在 `app/` 下執行。先依根目錄的建置與隔離規則設定環境。

```sh
cargo test --locked -p yuzora-chat
cargo test --locked -p herdr-app --bin herdr-app -- window::tests::yuzora_chat
bun test scripts/yuzora-chat-*.test.ts scripts/yuzora-render-effects.test.ts
cargo build --locked -p herdr-app
scripts/yuzora/check-mods yuzora-chat yuzora-chat-pane
```
