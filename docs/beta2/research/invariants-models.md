# 資料模型與跨層契約的不變式（S4b）

每一條不變式：在哪裡說了（或隱含在哪裡）、哪個函式守著、驗證狀態。狀態只用這幾種：

- **proved-bounded(界)**：在界內窮舉所有輸入，全部成立。
- **property-tested(次數)**：proptest 隨機輸入，次數如列。
- **counterexample(測試)**：找到反例；測試以 `#[ignore = "counterexample: …"]` 留著（修好的會註明）。
- **model-checked-tla(spec, 狀態數, 界)**：TLC 走完整個狀態空間。
- **unverifiable(原因)**：這一層證不了，原因如列。

本輪沒有任何 **proved-kani**：嘗試過的都失敗，原因列在〈Kani〉。

## perf（`app/crates/yuzora-perf/src/tree.rs`）

| # | 不變式 | 出處 | 守著的函式 | 狀態 |
| --- | --- | --- | --- | --- |
| P1 | 三類加總＝總量：memory（saturating）、count、cpu（位元相同）；app 恰好 1 個行程；total.count ≤ 不同 pid 數 | tree.rs 模組文件、`docs/beta2/perf.md`、AGENTS.md L8 | `aggregate`、`walk` | proved-bounded(4 個 pid：6^4 表 × 4 app × 16 core 組合 = 82,944)；property-tested(4,096 × 2) |
| P2 | 每個 pid 只算一次，類別等於集合模型：core＝core 根的閉包且不進 app；tools＝app 子孫扣掉 app 與 core；同 pid 第一列為準；列的順序不影響結果 | 同上 | 同上 | 同 P1（`tree::tests::exhaustive_over_four_pids`、`random_tables_match_the_reference`、`row_order_does_not_matter`） |

## shell（`app/crates/yuzora-shell`）

| # | 不變式 | 出處 | 守著的函式 | 狀態 |
| --- | --- | --- | --- | --- |
| S1 | `workspace()` 的每個 row、agent、scope、counts、total 恰好有 `DECLARATIONS` 宣告的欄位；enum 值在宣告的集合內 | `lib.rs` DECLARATIONS | `workspace::build` | property-tested(4,096 個 seeded world × 2) |
| S2 | `flat_order`＝範圍內 agent 依急迫度穩定排序；`order` 是同一組 agent、各一次 | `docs/beta2/shell.md` | `build`、`rank` | 同 S1 |
| S3 | `attention`＝blocked 與 done，blocked 在前、新的在前 | 同上 | `build` | 同 S1 |
| S4 | 各機器 scope 加總＝totals；counts 只算範圍內；本機在第一個 | 同上 | `build` | 同 S1 |
| S5 | folding 只隱藏 row，不改 order、counts、scopes、attention | 同上 | `build` | 同 S1 |
| S6 | row id 唯一（folding 用 id） | 隱含：`folded` 以 id 比對 | `build` 的 worktree id | **counterexample → 已修**（`fix(shell): folding one worktree row no longer folds another`）：一個 agent 的 pane 不在清單（cwd None），另一個 pane 的 cwd 是 `""`，兩個 worktree row 原本都是 `w:s1\u{1f}\u{1f}`，fold 一個會 fold 兩個。現在 pane 不在清單的 row 不帶資料夾那一段（`w:s1\u{1f}`），有資料夾的 row id 不變，存下來的 fold 狀態照舊有效；`invariant_tests::worktree_ids_stay_unique_when_a_cwd_is_empty` 現在通過，有空 cwd 的 proptest 也檢查 id 唯一 |
| S7 | `spaceBadges`：已保存的顏色不變（含不在畫面上的 Space）；每個 Space 一個 badge；changed ⇔ 有 Space 拿到新顏色；寫回後再算是不動點 | `badges.rs` 文件 | `badges::badges`、`assign` | proved-bounded(16 種清單 × 625 種 kept × 3 種 palette = 30,000) |
| S8 | 從零開始，n 個 Space 分 k 色，每色用量差 ≤ 1 | `assign`（取最少用的） | `assign` | proved-bounded(n ≤ 12、k ≤ 6：72) |
| S9 | initial＝第一個字母或數字轉大寫（`ß` 會得到 `SS`，兩個字元） | `badges.rs` | `initial` | property-tested(4,096) |
| S10 | 三個 mod 併行讀改寫 kept map，顏色一旦保存或畫出就不再變 | 隱含：`yuzora-shell-pane/main.js:22`、`yuzora-shell-tabs/main.js:45`、`yuzora-statusbar/main.js:26` 都 `setShared(COLORS, r.kept)` | `badges` ＋ `app/src/mods.rs` `shared`／`set_shared`（同一執行緒、同步） | model-checked-tla(`MCKeptColors.tla`＋`.cfg`，177 個 distinct states，depth 9；3 Space、2 色、3 個 caller、Space 會建立與關閉)。`MCKeptColors_split.cfg` 把讀和寫拆成兩步，7 個狀態內違反 `ShownIsKept`：成立的前提是讀改寫之間不讓出執行緒。另：`badges.rs` 文件說「只有狀態列寫回」，實際三個 mod 都寫回（文件過時） |

## settings（`app/crates/yuzora-settings/src/templates.rs`）

| # | 不變式 | 出處 | 守著的函式 | 狀態 |
| --- | --- | --- | --- | --- |
| T1 | 編輯器欄位寫出再讀回：欄位（trim 後）、其他 header 行、body（補上結尾換行）都一樣 | `docs/beta2/settings.md` | `render`、`parse` | property-tested(4,096) |
| T2 | 任何文字讀取不 panic；讀、顯示、原樣存回是不動點 | 同上 | 同上 | property-tested(4,096) |
| T3 | `check` 沒有 error 的模板，列表讀回也沒有 error | 同上 | `check`、`Entry::new` | property-tested(4,096) |
| T4 | `cksum` 等於 POSIX cksum | `cksum` 文件 | `cksum` | property-tested(256，對 `/usr/bin/cksum`，長度 0–700) |
| T5 | `valid_name` 接受的名字是資料夾裡的一個一般檔名：不跨目錄、不隱藏、暫存檔名 ≤ 255 bytes | `valid_name` | `valid_name` | proved-bounded(4 字元內、8 個符號：4,681 個名字) |
| T6 | 另一台機器的列表（`REMOTE_LIST` 經 sh）讀起來和本機 `list()` 一樣 | `parse_remote_list` | `REMOTE_LIST`、`parse_remote_list`、`list` | property-tested(64 個隨機資料夾：內文是任意 byte，名稱含 0x1d–0x1f)；**counterexample → 已修**（`fix(settings): templates on another machine list whole, whatever bytes they hold`）：`a_record_separator_in_a_text_lists_the_same_remotely`（內文有 0x1e 原本會被切斷；現在每筆先寫名稱與內容的 byte 數，`parse_remote_list` 照 byte 數讀原始輸出，名稱與內容可含任何 byte）；**counterexample → 已修**（`fix(settings): a hidden template lists on another machine as it does here, as hc lists it`）：`a_hidden_template_lists_the_same_remotely`（`.rev.md` 本機列出、sh 的 `*.md` 不列）。hc 0.1.18、0.1.19、0.1.22 在隔離的 `XDG_CONFIG_HOME` 跑 `hc templates --json`：隱藏檔照樣列出（`.rev`），但 `error` 是 `unreadable`；所以兩邊都列（遠端加上 `.*.md`），`Entry::error` 對隱藏檔回 `unreadable`，與 hc 相同；proptest 的名稱也會有開頭的 `.`；**counterexample → 已修**（`fix(settings): a template that can't be read no longer empties another machine's list`，本輪另外找到）：`an_unreadable_template_lists_the_same_remotely`（讀不到的檔案本機略過；遠端 bash 列成空內容，dash 在空的 `$(( ))` 中止整份列表，頁面只看到「cut short」）；現在遠端也略過，測試在 `/bin/sh` 與 `/bin/dash` 都跑 |
| T7 | 被截斷的列表一律不算完整 | `parse_remote_list` | 同上 | proved-bounded(3 個檔案的列表，每一個 byte 前綴) |

## core（`app/crates/yuzora-core`）

| # | 不變式 | 出處 | 守著的函式 | 狀態 |
| --- | --- | --- | --- | --- |
| C1 | 填進去的值不會再被當成 placeholder | 隱含：分支可以叫 `{name}`，`yuzora-git-branches` 的 `b.rebase` | `i18n::Catalog::t` | **counterexample → 已修**（`fix(core): fill a string's placeholders in one pass`）；`invariant_tests::a_value_is_never_read_as_a_placeholder` 現在通過 |
| C2 | 值沒有大括號時，新的單次填入和原本逐一取代結果相同 | 修正不改變既有行為 | `Catalog::t` | proved-bounded(6 字元內、5 個符號 19,531 段文字 × 7 組變數 = 136,717) |
| C3 | beta.1 匯入：importer 成功一次（版本 ≥ 自己）後就是 Done；失敗不記錄、不改任何東西；settings.json 只改匯入的 section，沒變就不寫；沒有 beta.1 什麼都不寫；其他 section 與紀錄保留 | `migrate.rs` 文件、`docs/beta2/release.md` | `migrate::run` | proved-bounded(最多 3 次執行、每次 37 種設定的所有序列：52,059 次執行) |
| C4 | beta.1 的 DB 密碼帳號不會撞 | `db_account` 文件 | `db_account` | proved-bounded(3 字元內、4 個符號：85² = 7,225 組) |

## 跨層契約（`app/src/yuzora/contract_tests.rs`）與 i18n

| # | 不變式 | 出處 | 守著的函式 | 狀態 |
| --- | --- | --- | --- | --- |
| H1 | `DECLARATIONS` 的名字＝註冊的函式與元件 | AGENTS.md 整合點 | `HostModule::validate` | 既有測試 `every_yuzora_module_validates_with_a_unique_name` |
| H2 | async 函式宣告回傳 `Promise<…>`，同步函式不是 | 隱含：mod 依宣告決定要不要 await | 各 crate 的 `host_module()` | proved-bounded(完整：8 個模組全部 220 個函式) |
| H3 | mod 從 `yuzora:x` import 的名字都存在且有 export | 同上 | 同上 | proved-bounded(完整：shipped mods 與 frame 的 375 個 import 名字) |
| I1 | JS `t("key")` 的 key 在 `en.json` | CLAUDE.md i18n | `app/scripts/yuzora-i18n.test.ts` | 既有 bun 測試（只看字面 key）；動態 key：unverifiable(執行時才知道) |
| I2 | 字面物件的 `t(key, {…})` 帶了字串用到的每個 `{var}` | 隱含 | — | 一次性掃描 1,155 個呼叫，無反例；未寫成測試（regex 掃描，非字面變數 unverifiable） |
| I3 | Rust 用到的 catalog key 存在（files 9、ssh 4、db 63）；44 份 en.json 攤平後沒有撞 key、葉子都是字串 | `i18n.rs` 文件 | — | 一次性掃描，無反例；未寫成測試 |

## files（`app/crates/yuzora-files`）

| # | 不變式 | 出處 | 守著的函式 | 狀態 |
| --- | --- | --- | --- | --- |
| F1 | `SPECS` 依 `Lang` 順序 | `languages.rs` | const `ALL` 裡的 `assert!` | 編譯期證明 |
| F2 | 每個列出的名字都回到自己的語言 | `Lang::detect`／`from_id` | 同上 | 既有測試 `every_name_a_language_lists_leads_back_to_it` |
| F3 | detect 不看大小寫、不看資料夾（`/` 與 `\`） | `detect` 文件 | `Lang::detect` | proved-bounded(整張表 170 個名字 × 4 種寫法 × 3 個資料夾 = 2,040) |
| F4 | highlight 的 span 有序、不重疊、在文字內、在字元邊界；底下的 runs 無縫蓋滿文字 | `highlight` 文件 | `highlight`、`runs_for`、`sweep` | property-tested(4,096，43 種語言、含多位元組與未完成語法) |
| F5 | 一個 DocView 同一個 frame 只有一個 pane 畫它的編輯器；關掉的 pane 不留 claim | CLAUDE.md L5 | `docs.rs` `editor_component`、`elsewhere`、`release`；`doc-pane.js` `close()` | model-checked-tla(`DocOwner.tla`＋`.cfg`，3 個 pane，442 個 distinct states，depth 9–11，依 TLC worker 數而異)。`DocOwner_close_in_frame.cfg` 讓 pane 在 frame 中途放手，5 個狀態內違反 `OneDrawer`：成立的前提是 close 在 frame 之間執行。Rust 層：unverifiable(gpui-shell 的 `ComponentArgs` 欄位是 `pub(crate)`，要真的 GPUI 視窗) |
| F6 | `yuzora-editor/doc-pane.js` 與 `yuzora-markdown/doc-pane.js` 相同 | AGENTS.md L5 | — | 既有測試 `the_editor_and_markdown_panes_share_one_implementation`；本輪 `cmp` 相同 |

## git（`app/crates/yuzora-git`）

| # | 不變式 | 出處 | 守著的函式 | 狀態 |
| --- | --- | --- | --- | --- |
| G1 | myers 在預算內給出最短的 edit script（n + m − 2·LCS）；patience 給出合法的 script | `diff.rs` 文件 | `diff::myers`、`patience` | proved-bounded(4 行內、3 種行：121² = 14,641 組) |
| G2 | merge3 的 chunk 依序蓋滿三份、不為空；每種 kind 與內容相符；交換兩邊只交換 ours／theirs；沒改的一邊或兩邊改得一樣，合出另一邊 | `merge.rs` 文件 | `merge::merge3` | proved-bounded(3 行內、3 種行：40³ = 64,000 組) |
| G3 | 只有一邊改（或兩邊改得一樣），word 層合併取那個改動 | 同上 | `auto_resolve` | property-tested(4,096) |
| G4 | `--name-status -z` 的每一筆都照順序讀到 | `parse_name_status` 文件 | `log::parse_name_status` | property-tested(4,096)；**counterexample → 已修**（`fix(git): a changed file whose name starts with a newline keeps it`）：原本每個 token 都 trim 開頭換行，檔名 `"\nx"` 讀成 `"x"`。現在照 git 寫的樣子讀：只跳過 `git log -z` 記錄後的 `\0` 與 log 和 diff 之間的 `\n`（各一次），其餘不 trim；`a_name_starting_with_a_newline_reads_back` 與真的 git 的 `log::tests::name_status_from_git_log_keeps_a_leading_newline` 通過 |
| G5 | topo_sort：子在父前，可放的裡面最新的先、同時間先列出的先 | `topo_sort` 文件 | `graph::topo_sort` | property-tested(4,096，最多 8 個 commit) |
| G6 | Lru 等於最近使用清單模型；滿了丟最舊的 1/8（至少 1 個），不超過容量 | `lru.rs` | `Lru::get`、`put` | property-tested(4,096) |
| G7 | `hex(to_hex(b)) == b`（大小寫都可） | `log.rs` | `hex`、`to_hex` | proved-bounded(65,536 組兩個 byte) |

觀察（沒有寫測試）：`parse_name_status` 用 `&status[..1]`，token 若以多位元組字元開頭會 panic；只有在串流錯位時才會把路徑當成狀態，而 git 的狀態字母都是 ASCII，實際上碰不到。

## Kani

`app/scripts/yuzora/proofs` 只能收進只用 std／serde／serde_json 的單一檔案。試過的都證不了：

- `yuzora-perf/src/tree.rs`：unverifiable——`aggregate` 用 `HashMap`，`RandomState` 在 macOS 呼叫 `CCRandomGenerateBytes`，Kani 0.68 不支援（116 秒後 VERIFICATION FAILED）。
- `yuzora-git/src/diff.rs` 的 `myers`：unverifiable——CBMC 跑不完（長度 ≤ 2 的符號長度 > 15 分鐘、固定 2 × 2 > 7 分鐘）；CI 的 kani job 上限 30 分鐘。
- `diff.rs` 的 `lines`／`strip_eol`（4 bytes）：CBMC 在 397 秒 post-process 後記憶體不足（當時機器 load average 20–60）。
- `templates.rs`、`i18n.rs`、`migrate.rs`、`workspace.rs`、`lru.rs`：會用到 `crate::` 的其他模組（trash、paths、secrets、settings）或 `HashMap`，收不進去。

這些都保留上面的窮舉或 proptest。

## 重跑

在 `app/` 下，環境照 AGENTS.md（`CARGO_TARGET_DIR` 用共用 slot）：

```bash
scripts/yuzora/test-isolated -p yuzora-perf --lib tree::tests
scripts/yuzora/test-isolated -p yuzora-shell --lib invariant_tests
scripts/yuzora/test-isolated -p yuzora-settings --lib templates::invariant_tests
scripts/yuzora/test-isolated -p yuzora-core --lib invariant_tests
scripts/yuzora/test-isolated -p yuzora-git --lib invariant_tests
scripts/yuzora/test-isolated -p yuzora-files --lib highlight::invariant_tests
scripts/yuzora/test-isolated -p herdr-app --bin herdr-app yuzora::contract_tests
```

TLA+（CI 的 `formal.yml` 跑同一個腳本，只跑與 `.tla` 同名的 `.cfg`）：

```bash
app/scripts/yuzora/formal tla
# 預期違反，說明前提：
cd docs/beta2/research/tla
tlc -workers auto -config DocOwner_close_in_frame.cfg DocOwner.tla   # OneDrawer，5 個狀態
tlc -workers auto -config MCKeptColors_split.cfg MCKeptColors.tla     # ShownIsKept，7 個狀態
```
