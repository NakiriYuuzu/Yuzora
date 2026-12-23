# 動畫（motion）

Yuzora 的 UI 動畫是克制的功能性動畫：幫使用者看出「什麼變了」，不是裝飾。這份文件記規則、現有的動畫、怎麼驗證，以及刻意不做的東西。架構規則見 [architecture.md](architecture.md)，lane 流程見 [lanes.md](lanes.md)。

## 規則

- 一個動畫最長 180 ms，進場與位移用 ease-out。沒有彈簧、沒有彈跳。唯一的例外是 chat 執行中的標記，見〈例外：chat 的執行中標記〉。
- 速度只有兩個名字，寫在 `app/defaults/yuzora/tokens.json` 的 `motion`：`fast`（120 ms，小元素，例如開關的旋鈕）與 `base`（160 ms，位移較大的，例如選取指示條、占比條）。mod 不寫死毫秒數。
- mod 用 `yuzora:core` 的 `motion(name)` 取得 `{ duration, easing }`，直接交給 `el.transition(property, policy)`：

  ```js
  import { motion } from "yuzora:core";
  div().id("knob").absolute().left(on ? 18 : 2).transition("left", motion("fast"));
  ```

  名字不存在會在寫的地方丟錯，不會用某個預設長度默默動起來。`app/crates/yuzora-core/src/tokens.rs` 的測試守住「每個速度 ≤ 180 ms、easing 是 `transition` 認得的四種」。
- 只用 `transition`。它在原生端執行（補間時 script 不重新 render，靜止後不再要求任何 frame），並且**跟隨系統的「減少動態效果」**：為真時狀態直接到終態。
- 對話框、popup、toast 的進場不在 mod 裡做（`transition` 在元素第一次掛上時不播，而 overlay 是「加入就畫、移除就消失」），在 `app/src/yuzora/motion.rs`，由 `src/window.rs` 的 `render_overlays` 呼叫。速度取自同一份 `motion` token（`yuzora_core::tokens::motion()`），不另寫毫秒數。
- 不用 `loop`。`loop`（脈動）不看減少動態效果，mod 端也讀不到這個設定，而且它讓所在的 view 以約 30 fps 持續重畫。`render_tests/motion_tests.rs` 有一個測試擋住任何 `yuzora-*` mod 呼叫 `.loop(`；之後 mod 端若能讀到減少動態效果，再重新評估。`spin`（圈圈 spinner）只在載入中掛上；它由 GPUI 在已畫好的場景裡轉，不重畫任何 view（減少動態效果時照上游的做法，每秒走 10 步）。

## 例外：chat 的執行中標記

使用者在 2026-12-23 要求 chat 的介面 1:1 對齊 [KokonutUI 的 AI 元件](https://kokonutui.com/docs/ai)，並指名 ai-reasoning 與 ai-tool-calls。那些元件的節奏是 200 到 1600 ms，而且執行中會一直動，超出上面的規則，所以 `yuzora-chat` 有這個例外。條件有三個，缺一不可：

- **只在真的有東西在執行時動。** 「New reply」上的小圓點也一樣（同 KokonutUI）：回覆還在寫時才動，agent 停下後是靜止的圓點，等你捲回去。結束後（`live: false`）是同一個圖形的靜態版。展開箭頭只在 `open` 改變時轉一次。
- **只能是原生元件。** 由 `app/src/yuzora/chat/live.rs` 提供，JS 從 `yuzora:chat` 使用。mod 自己仍然只用 `transition`，不用 `loop`；擋 `.loop(` 的測試照舊，也包含 `yuzora-chat`。
- **系統要求減少動態效果時是靜態圖形**，不要求任何 frame。

chat 裡還有兩類會動的東西不在這個例外裡：等待中的 `spin`（KokonutUI 的 loader，600 ms 一圈），以及照一般規則、用 `transition` 與 `motion()` 速度的三處：送出鈕的寬度（`fast`）、context meter 的占比條與模型選單的選取方塊（`base`）。

| 元件 | 看到什麼 | 時間 |
| --- | --- | --- |
| `Spark` | 四角星每次轉 90°，中途縮到 0.8 倍再停一下；旁邊的小星（`accent`）閃一下 | 1150 ms 一輪 |
| `Orbit` | 尾端漸淡的圓環順時針轉；給三個 `colors` 時是三色漸層的整圈（KokonutUI「Thinking」前的小球） | 900 ms 一圈，可用 `period` 改（小球是 1600 ms） |
| `Pulse` | 圓點的透明度來回變化：寫作中的圓點與「New reply」；有 `to` 時由左上的 `color` 漸層到右下的 `to` | 500 ms 去、500 ms 回 |
| `Shimmer` | `highlight` 色的光由左至右掃過文字，只支援單行、最多 40 個字元，更長就是靜態文字 | 1600 ms 一輪 |
| `Chevron` | 朝右轉到朝下，或轉回來 | 200 ms 一次 |

### 為什麼不經過 JS

thread 是 `v_virtual_list`。列裡的東西只要用 `request_animation_frame` 或 `cx.notify` 要求下一個 frame，GPUI 就會把它的 view 和所有上層 view 標成要重畫，清單在排版時再向 JS 要兩次整個可見範圍的列（量一次、放一次）。所以這五個元件用 `Svg::with_timed_transformation`：只畫一次，之後每次 present 前由 GPUI 直接改場景裡那些 sprite 的旋轉、縮放與透明度，任何 view 都不重畫。持續動的四個每秒最多 present 10 次（`live.rs` 的 `FPS`，和 `spin` 相同），同一個視窗裡全部共用一個節拍，不會相加。

這個 API 只有「從一個姿勢等速或以固定 easing 走到另一個、無限重複」，而且全部共用同一個時鐘，沒有延遲也沒有停頓。寫法因此是：

- **透明度會被夾在 0 與 1 之間**，所以給它一條超出範圍的直線，就能讓一個 sprite 只在一輪裡的某一段出現（`fade`）。`Spark` 用兩個 sprite 各負責前後半段。
- **`Shimmer` 需要字形的外框**，因為只有 SVG 能這樣動。外框取自排版後實際用到的字型（`TextSystem::font_table`），位置與 GPUI 畫的文字相同。亮色的字墊在底下，上面每一條（共 16 條）有兩份底色的字：光來時第一份淡出，光離開時第二份淡入；一輪的頭尾看起來一樣，接得起來。沒有外框的字型（與 emoji）退回靜態文字。macOS 畫淺色文字時會把筆畫加粗，深色文字不會，所以外框在 macOS 依文字亮度加上最多字級 2% 的描邊。
- **`Shimmer` 只給固定的字用**（「Thinking」）。GPUI 替每一段亮過的文字留一張圖在 GPU 記憶體（約 90 KB），直到 App 結束，所以整個 App 最多亮 64 段不同的文字，之後的新文字是靜態的。路徑、查詢這類會一直換的文字用一般文字畫。
- **`Chevron` 只轉一次**，但這種動畫停不下來：它疊兩個 sprite，轉動的那個走完 90°（200 ms）就變透明，靜止的那個同時出現；250 ms 後重畫一次，換成單一的靜態圖形。這次重畫晚到也看不出來。轉到一半再按，從當時的角度往回轉。

### 成本

2026-12-23 在 Apple Silicon 用 release build 量，視窗 1202×770（2x），標記放在 60 列的清單裡，各量 20 秒整個 app 的 CPU 時間：

| 清單裡動的東西 | CPU（一顆核心） |
| --- | --- |
| 沒有 | 0.4% |
| `Spark`／`Orbit`／`Shimmer`，各自單獨 | 2.8%／3.4%／2.6% |
| `Spark` 加 `Shimmer` | 2.5% |
| 對照：svg 的 `spin`（改由 GPUI 轉之前，每秒 10 步、每一步都重畫視窗） | 2.0% |
| 對照：mod 的 `loop`（每秒 30 次，會向 JS 要列） | 4.9% |

上表是每秒 30 次時量的。「Thinking」時和 v0.1.11 比（各啟動 4 次、交替，中位數）：App 的 GPU 時間在 30、20、15、12、10 次時約是每秒 29、18、14、12、10 ms，v0.1.11 是 10 ms，所以取 10。掃光每步移動約 6 px，仍小於一個字母。

花費幾乎都是把整個視窗的場景再 present 一次，所以同時動幾個都一樣，而且不隨 thread 的長度增加。

和 KokonutUI 不同的地方：星星是單色，沒有漸層；掃光的寬度略窄（兩側各文字寬的 25%，原本 30%），換來每輪接縫看不出來；沒有模糊。

## 引擎的限制，決定了怎麼寫

- 只能補間 `opacity`、`width`、`height`、`left`、`top`。尺寸只認絕對 px：百分比、`w_full`、auto 不會動。要動的元素就得算出 px（資源占比條用面板寬度推出軌道寬度）。
- 第一個值直接採用：元素掛上時不播動畫。要「出現」時淡入，得自己做兩段式渲染，第一幀會閃，所以沒做。
- 補間狀態以元素 id 為鍵：要動的 `div` 一定要 `.id(...)`，而且 id 要跟「這個元素是誰」綁在一起（占比條用 `share-<category>`，因為列會依記憶體排序換位置）。元素被卸載後狀態就丟掉，重新掛上是直接採用新值。
- 縮放（zoom）改變時，所有 px 長度一起換算，這不是使用者要看的「變化」。把 `settings().zoom` 放進要動的元素的 id（`share-<category>-<zoom>`），新縮放就是新元素，直接到位、不補間。
- 版面引擎把腳本寫的每一個長度各自取整到裝置像素。要和別的元素對齊的絕對位置，兩邊要用同一個長度算式（模式列的按鈕與選取方塊都是 `index * STEP`），不能一邊用間距排版、一邊用一次乘出來的值，否則在非整數縮放下差 1 px。
- 沒有顏色補間、沒有 transform、hover 樣式也補不到。所以背景色的切換（選取、hover）仍是瞬間的。
- GPUI 的 cached view 只在位置或內容變了時才重畫，並且重放當初畫下的 primitive，連同當初的不透明度。排版以整數 px 為單位，位移每幀不一定變，不透明度卻每幀都變：只在外層套 `opacity`，mod 畫的東西會停在第一次畫下的淡入程度（測試抓到過：按鈕停在 98%）。所以進場期間 overlay 的 mod view 每一幀都被通知重畫（原生 `transition` 也是這樣做的）。

## 現有的動畫

| 位置 | 觸發 | 看到什麼 | 速度 |
| --- | --- | --- | --- |
| 右側 dock 的模式列（`yuzora-modebar`） | 切到另一個模式 | 選取指示條滑到新位置（開關面板時不滑，直接出現或消失） | `base` |
| 資源用量 popover（`yuzora-perf`） | 每 2 秒一次取樣、或切換排序 | 各類別的占比條平滑變到新的占比 | `base` |
| 設定頁的開關（`yuzora-settings-*/ui.js`，目前只有 General 用） | 按開關 | 旋鈕滑到另一端 | `fast` |
| 對話框與 popup（指令面板、選單與 picker 類 popup、prompt／confirm、Git 的 push／diff 等 mod 對話框、新開的 Herdr 設定區段；`src/window.rs`） | overlay 加入時，一次 | 由透明淡入，並從上方 6 px 落到定位；對話框後面的暗層一起淡入 | `fast` |
| toast（`src/window.rs`） | toast 加入時，一次 | 由透明淡入，並從下方 6 px 升到定位 | `base` |

進場只在 overlay「加入」時播一次：重新 render、內容更新、視窗大小改變、焦點切換都不會重播；同一個 id 關掉後隔一幀再開會再播；系統要求減少動態效果時直接是終態。系統設定在 macOS 與 Windows 只在 App 啟動時讀一次，改了「減少動態效果」要重啟 App 才生效（Linux 走 portal，第一個回覆到之前開的 overlay 照播，沒有 portal 的 session 永遠照播）。動畫期間 overlay 立即可互動，位移是 layout 的位移（不是只在 paint 時偏移），所以點擊落在看到的位置上。結束後回到與沒有動畫時完全相同的元素樹，也不再要求任何 frame。關閉仍是瞬間。

同一次更新裡，一個對話框或 popup 取代剛關掉的同類（同為對話框，或同為 popup）時，使用者看到的是同一個東西換內容，不是新開：新的承接舊的進場進度（舊的已到位就直接到位），後面的暗層不中斷，也不再播一次。例子是設定從 Yuzora 頁切到 Herdr 區段、設定開著時按更新膠囊的 What changed、指令面板執行的指令接著開對話框。判斷靠 `yuzora::motion::Handover`：`remove_overlay` 記下剛關的對話框與 popup，`open_overlay` 沿用同類最近一個的進場時間（只用一次），畫完一幀就清空，所以隔一幀以上再開、或不同類（對話框關掉換成 popup）、或 toast，都照常進場。

**會進場**：指令面板、選單與 picker 類 popup、prompt／confirm、Git 的 push／diff 等 mod 對話框、toast，以及新開（設定本來沒開著）的 Herdr 設定區段。

**不進場**：
- 設定的 Yuzora 頁（General、Launch、Mods、Templates）。它們是以 `layout` 組成的對話框，⌘, 開的預設設定也是先畫空白框、再轉成 General 頁以 layout 對話框重開。
- 歡迎畫面與 What's new：兩者是 `kind: "window"`。
- `window`（dock 的抽屜、feedback：放好就留著，開啟時也不該每次重播）。
- 以 `layout` 組成的 overlay（終端機 peek，以及上面的設定頁：裡面是終端機或多個 mod view，各有自己的 cache 要重畫）。

chat 的執行中標記（`Spark`、`Orbit`、`Pulse`、`Shimmer`、`Chevron`）不在上表，見〈例外：chat 的執行中標記〉。

## 驗證

`app/src/mods/render_tests/motion_tests.rs`：把真的 mod 掛進一個視窗，用 `advance_clock` 移動時鐘，從 `painted_quads()` 讀每一幀畫出的背景位置（不是讀描述字串，描述只寫目標）。每個動畫斷言 t=0（還在原位）、中點（ease-out 的 160 ms 走到一半是 87.5%）、終點，以及：

- 補間期間 script render 次數不增加（動畫不進 JS）；
- 到達後 `simulate_next_frame` 回報 0 個待處理的 frame（閒置成本為零）；
- 系統要求減少動態效果時直接到終態。

chat 的標記在 `app/src/yuzora/chat/live_tests.rs`：標記（與 `spin`）放在巢狀 cached view 裡的 `v_virtual_list` 的一列，測試視窗的 renderer 把場景交出來。斷言那一列畫出的是 GPUI 會移動的 sprite、兩秒內 script render／向 JS 要列／view 重建都是 0、沒有待處理的 frame、上層 view 重畫後仍在動；對照組是一個自己要求 frame 的元件，每個 frame 都會向 JS 要列。結束或減少動態效果時沒有任何會動的 sprite。GPUI 逐幀改姿勢的部分由 `vendor/gpui-pre` 自己的 `elements/svg.rs` 測試守。

overlay 的進場在 `app/src/window/overlay_motion_tests.rs`（`window::tests`，每個測試各跑在自己的行程）：在 `advance_clock` 移動的時鐘上，從 `painted_quads()` 讀每一幀。第一幀什麼都沒有、中點是 ease-out 的 87.5%（包含 mod 畫在 cached view 裡的東西與對話框的暗層）、結束後整幀的每個 quad 與沒有動畫時的位置與顏色完全相同、之後不再要求 frame；只播一次與重新加入再播；減少動態效果；第一幀的點擊落在看到的位置、第一幀的鍵盤輸入不遺失；下面的終端機 pane 不重畫、尺寸不變。相位計算是純函式（`yuzora/motion.rs` 的單元測試，含 t=0、t=duration、duration=0、時鐘倒退）。

## 上游檔的改動

`app/src/window.rs`，每處都以 `// yuzora(motion):` 註記（約 21 行）：`OverlayKind` 改成 `pub(crate)`（`yuzora::motion` 要讀它）；`Overlay` 多一個欄位 `entered`（加入的時間，在 `open_overlay` 的 struct 裡設定；以 `cx.background_executor().now()` 取，測試才能移動時鐘）；`render_overlays` 多收 `window`（要求下一個 frame），並在 `body` 完成後、`match o.kind` 之前算相位並套用，對話框暗層的 alpha 乘上相位；呼叫端多傳 `window`。`AppWindow` 多一個欄位 `handover`（剛關掉的對話框與 popup），`remove_overlay` 記下、`open_overlay` 沿用、`render` 畫完清空。其餘邏輯都在 `yuzora/motion.rs`。同步上游時若 `render_overlays` 或 `Overlay` 被改動，看這幾處。

`app/crates/herdr-shell/src/materialize.rs`，一段以 `// yuzora(chat):` 註記的新增（沒有改到上游的行）：`svg` 有 `spin` 時，除了減少動態效果與 `check`，直接給它 GPUI 的定時旋轉，不走上游的 `spin_slot`／`spin_layer`。上游那條路留給減少動態效果，所以 `app/src/mods/render_tests.rs` 裡兩個數 spinner 重畫次數的上游測試各加一行，開著減少動態效果跑。

## 之後

- 退場動畫這一版不做：overlay 現在是移除即消失，退場要延後移除並處理焦點還原。
- 以 `layout` 組成的 overlay 與 `window` 若要進場，要先列出裡面所有的 cached view（terminal、mod）並逐一通知重畫。
