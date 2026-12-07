# 安全與信任規則的不變式目錄（S4a）

基準：`origin/main` 6acd1a9e，之後 rebase 到 4245c599（含 #304 的 `formal` 與 proofs workspace）。分支 `swarm/invariants-a`。

範圍：
- git 資料夾信任與離線防護
- files 的離線執行與 SVG 不載入
- DB 已存密碼的去向
- SSH known_hosts 與密碼
- release manifest 與更新通道
- 對外開關

## 方法與狀態

每個不變式都先寫成一個可以執行的判斷，再用下列其中一種方法檢查。

| 狀態 | 意思 |
| --- | --- |
| `proved-bounded(界)` | 窮舉：界內的每個輸入都跑過。界與數量寫在測試的註解，也寫在下表 |
| `property-tested(次數)` | 固定種子的 xorshift 隨機輸入，次數寫在下表。沒有新增依賴，`Cargo.lock` 不變 |
| `proved-kani(harness, unwind)` | Kani 0.68.0（CBMC 6.11.0）對界內所有輸入做符號證明。這一輪沒有不變式拿到這個狀態，原因見〈Kani〉 |
| `model-checked-tla(spec, states, 界)` | TLC 窮舉模型的所有交錯 |
| `counterexample(test)` | 找到反例：測試先紅（見〈反例與修正〉），修正後轉綠 |
| `unverifiable(原因)` | 這一輪做不到，原因寫在旁邊 |

標著「對照 git」或「對照 OpenSSH」的測試，答案來自外部的真實行為，不是 Yuzora 自己的程式：
- 對照 git：直接執行本機的 git；或寫一份照 git 原始碼（`transport.c`、`config.c`、`parse.c`）寫成的參考實作。
- 對照 OpenSSH：照 `match.c`、`hostfile.c` 寫的參考實作。

## 目錄

### git 資料夾信任與離線防護（`yuzora-core` `git_trust`、`yuzora-git` `trust`／`exec`）

| # | 不變式 | 狀態 | 測試／模型 |
| --- | --- | --- | --- |
| G1 | 對照 git `transport_get`，兩者對「這個 URL 會不會叫 remote helper」的判斷一致：git 會叫，`names_helper(url)` 就成立；`names_helper(url)` 成立時，git 會叫，或 URL 是 `rsync:` | proved-bounded（16 個 URL 片段、長度 ≤5 的每個組合：1,118,481 個 URL） | `git_trust::invariants::names_helper_is_gits_own_choice_of_a_remote_helper` |
| G2 | `may_name_helper(prefix)` 為假的前綴，經 `insteadOf` 補上任何尾巴都不會變成 helper | proved-bounded（69,905 個前綴 × 259 個尾巴） | `…::an_insteadof_a_url_can_complete_into_a_helper_counts` |
| G3 | gate 讀成 false 的值，git 也一定讀成 false（對照 git `git_config_bool`：文字 bool，或 base 0 整數加 k/m/g 單位） | proved-bounded（14 個字元、長度 ≤5 的每個字串：579,195 個，含所有大小寫變體） | `…::a_value_the_gate_reads_as_false_is_never_true_to_git` |
| G4 | gate 豁免的值不會執行程式：`core.fsmonitor` 必為 git 的 bool；`submodule.*.update` 不以 `!` 開頭 | proved-bounded（同 G3 的字串集） | `…::values_exempt_from_the_gate_run_nothing` |
| G5 | `folder_id` 對不同資料夾給不同 id，前提是 machine 名稱不含 `:` | proved-bounded（40 個 machine × 53 個路徑）。前提以外的碰撞寫在測試裡：`folder_id(Some("a:/x"), "/y") == folder_id(Some("a"), "/x:/y")` | `…::folder_ids_tell_folders_apart` |
| G6 | `plain_layout` 只在紀錄都是頂層自己的那幾筆時成立 | proved-bounded（12 種紀錄、長度 ≤5 的每個序列：271,453 個） | `…::only_the_tops_own_records_make_a_layout_plain` |
| G7 | 掃描的答案被截斷時，gate 一律保持關閉 | proved-bounded（3 個真 repo 的完整答案，每一個嚴格前綴） | `…::every_answer_cut_short_keeps_the_gate_shut` |
| G8 | index 讀取器對任何位元組都會結束，不會 panic | property-tested（20,000 次隨機輸入；另外 5 個 git 寫出的 index 各突變 4,000 次；兩種 id 長度） | `…::the_index_reader_ends_on_any_bytes` |
| G9 | 對照 `git ls-files -s`：自成一體的 index 裡，讀取器找到 gitlink 若且唯若 git 列出 160000。split index 永遠不算自成一體 | property-tested（60 個 git 寫出的隨機 index，含 v2/v3/v4、sha1/sha256、split） | `…::the_index_reader_finds_a_gitlink_where_git_lists_one` |
| G10 | 循序呼叫時，快取的答案等於重新掃描的答案 | property-tested（16 輪 × 10 個隨機操作，共 17 種操作） | `…::a_kept_answer_is_always_what_a_scan_would_say` |
| G11 | 並行呼叫時：快取的答案只對應它存下的檔案戳記（EntryConsistent）；每個回答都是同一段時間內，一次掃描可能給出的答案（LikeAScan） | model-checked-tla（KeptAnswer；CI 界 5,036,345 個狀態、深度 47；加深界 92,635,257 個狀態、深度 48） | `docs/beta2/research/tla/KeptAnswer.tla` |
| G12 | 有檔案鎖時：`trust_at` 回傳後，該 id 一定留在清單裡（NoLostTrust）；同一行程的暫存檔不會同時被兩個寫入者寫入（TmpAlone） | model-checked-tla（TrustList；565 個狀態、深度 25）。沒有檔案鎖時 NoLostTrust 會被違反（搜尋深度 12–13 內就有反例），這是已知限制，不是新問題 | `TrustList.tla`，搭配 `TrustList.cfg`／`TrustListNoLocks.cfg` |
| G13 | `guard` 之後：每個變數在環境裡只出現一次，值是指令自己最後的選擇，沒選就是離線值；hc 參數裡的 `GIT_ALLOW_PROTOCOL=` 恰好一個；只要指令沒有自己選擇離線，就會聽 helper 被擋的訊息 | proved-bounded（3 個名稱 × 4 個值、≤3 個的每個清單：1,885 個，本機與遠端各跑一次） | `trust::invariants::guard_and_the_environment_agree_on_what_runs_offline` |
| G14 | 信任前，`reach` 給的 `GIT_ALLOW_PROTOCOL` 與 git 自己依設定做的決定一致，而且只含 git 自己的傳輸方式 | counterexample → 已修正，現為 proved-bounded（3 個 key × 4 種值、≤2 行的每個設定：157 個 × file/ssh/https × 是否來自使用者，對照 942 次 `git ls-remote`） | `trust::invariants::transports_before_trust_are_the_ones_git_allows` |
| G15 | `PROGRAMS` 列出了 git 所有會執行程式的設定 | unverifiable（開放世界：要對照 git 每一版的文件，有限輸入證明不了） | — |

### Files（`yuzora-files`）

| # | 不變式 | 狀態 | 測試 |
| --- | --- | --- | --- |
| F1 | `fsops::offline` 之後，最後生效的一定是 `GIT_ALLOW_PROTOCOL=` 與 `GIT_NO_LAZY_FETCH=1`，不論請求自己先設了什麼。本機用 `Command::envs`（後者勝），hc 用依序的 `--env` | proved-bounded（1,885 個清單，本機與遠端） | `fsops::invariants::every_request_leaves_offline_whatever_it_set_itself` |
| F2 | SVG 指名圖片的任何寫法都不會載入圖片；同樣的寫法指向 SVG 內部的元素時照常畫出（對照組） | proved-bounded（6 種寫法 × 5 種目標，另有 2 個對照組，見下方說明） | `image::tests::no_way_of_naming_an_image_loads_one` |
| F3 | 子行程的回答不論分成幾段讀，結果都一樣。讀取成功時：寬高都在 `1..=max_edge`；像素長度恰為 w×h×4；沒有多餘位元組 | property-tested（5,000 次隨機輸入，各以隨機切段重讀，見下方說明） | `svg::wire::invariants::an_answer_reads_the_same_in_any_pieces_and_within_its_request` |

F2 的界：
- 6 種寫法：`<image href>`、`<image xlink:href>`、`<feImage href>`、`<feImage xlink:href>`、`<pattern>` 裡的 `<image>`、`<use>`。
- 5 種目標：絕對路徑、`file://`、PNG data URI、SVG data URI、外部 SVG 的元素。

F3 的 5,000 次隨機輸入包含：正確的回答、錯的 magic、各種狀態、邊長 0–5 對上限 1–4、像素短少／剛好／過多、任意位置截斷。

### 資料庫（`yuzora-db` `config`）

| # | 不變式 | 狀態 | 測試 |
| --- | --- | --- | --- |
| D1 | `password_may_follow` 成立時：伺服器相同（engine、主機、port、登入、instance、tunnel）；TLS 沒有變弱；verify 模式下 CA 沒有換 | counterexample → 已修正，現為 proved-bounded（2,880 個設定的每一對：8,294,400 對） | `config::invariants::a_saved_password_follows_only_to_the_server_it_was_saved_for` |
| D2 | 每一步都允許帶過去的編輯，累加起來也允許（自反、遞移） | proved-bounded（180 個 PostgreSQL 設定的每個三元組：5,832,000 個） | `…::edits_that_each_keep_the_password_never_add_up_to_one_that_wouldnt` |
| D3 | 經過任何一串儲存，密碼都放在該放的地方（六條規則見下方） | proved-bounded（22,621 個儲存序列 × 3 種起點，用 `MemoryStore`） | `…::passwords_go_where_save_password_says_through_any_sequence_of_saves` |
| D4 | TLS 模式越嚴格，送給 PostgreSQL 的要求不會越少 | unverifiable（見下方說明） | — |

D3 的六條規則：
1. 密碼不會同時存在鑰匙圈和 session 裡。
2. 沒勾「記住」：鑰匙圈裡沒有。
3. 勾了「記住」：session 裡沒有。
4. 有輸入密碼：用輸入的那個。
5. 換了伺服器又沒輸入：沒有密碼。
6. 沒換伺服器又沒輸入：維持原樣。

D4 驗不了的原因：
- `pg_mode` 把三種嚴格模式都對到 `Require`，驗證強度其實在各模式各自建的 TLS connector 裡。
- MSSQL 的對應寫在 async 的連線函式裡，沒有可以單獨呼叫的函式。

### SSH（`yuzora-ssh`）

| # | 不變式 | 狀態 | 測試／harness |
| --- | --- | --- | --- |
| S1 | 對照 OpenSSH `check_host_in_hostfile`，`check` 的結果一致（Revoked > Trusted > Changed > Unknown），而且與行的順序、分成幾個檔案無關 | proved-bounded（54 種行、≤2 行的每個清單：2,971 個 × 3 種切檔 × 兩種順序 × port 22／2222 × 3 把 key） | `known_hosts::invariants::a_revoked_key_is_never_trusted_and_order_never_matters` |
| S2 | 信任一台主機，只會信任那一台（同一個 lookup name） | counterexample → 已修正，現為 proved-bounded（11 個主機名，含 pattern 字元 × 2 個 port，各對 13 個名稱 × 2 個 port 檢查） | `known_hosts::invariants::trusting_a_host_trusts_that_host_alone` |
| S3 | `trust` 保留其他每一行，逐位元組不變（含 CRLF、註解、空行、標記行、沒有結尾換行的檔案） | property-tested（500 個隨機檔案，每個 ≤8 行、12 種行） | `known_hosts::invariants::trusting_keeps_every_other_line_byte_for_byte` |
| S4 | 對照 OpenSSH `match_pattern`，known_hosts 的 `*`／`?` 比對結果一致。`wildcard_match` 由 ssh_config 與 known_hosts 共用 | proved-bounded（{a, b, \*, ?} 長度 ≤4 的每個 pattern × {a, b, A, \*, ?} 長度 ≤4 的每個名稱：266,321 對）。Kani 跑不完，見〈Kani〉 | `known_hosts::invariants::the_pattern_matcher_is_openssh_match_pattern` |
| S5 | `safe_name` 接受的名稱：不含 shell 特殊字元、空白或控制字元，也不以 `-` 開頭 | proved-bounded（128 個 ASCII 字元加 6 個非 ASCII 字元，長度 ≤2 的每個字串：18,091 個）。Kani 跑不完，見〈Kani〉 | `known_hosts::invariants::a_safe_name_keeps_shell_and_option_characters_out` |
| S6 | 密碼只在使用者勾選時才存進系統鑰匙圈（namespace `ssh`） | unverifiable（系統鑰匙圈只能用 `MemoryStore` 代替；帳號格式 `v2:<len>:<ns>:<len>:<id>` 寫在 `secrets.rs`，它依賴 `keyring`，Kani 帶不進來） | — |

### 發布與更新（`app/src/yuzora/release`）

| # | 不變式 | 狀態 | 測試 |
| --- | --- | --- | --- |
| R1 | 簽過章的 manifest，改動任何位元組都讀不進來 | property-tested（5,000 次：改寫、插入、刪除 1–3 個位元組，或截斷） | `release::manifest::invariants::no_changed_manifest_verifies` |
| R2 | manifest 列出的每個檔案，curl 依 RFC 3986 去掉 dot segment 之後，仍在 `<downloads>/v<version>/` 底下 | counterexample → 已修正，現為 proved-bounded（`{., a, -, _, /, %}` 長度 ≤3 的每個名稱：259 個 × target／notes／localized notes） | `release::manifest::invariants::every_file_a_manifest_names_is_in_its_own_release` |
| R3 | beta build 不論設定都跟 Stable；Stable 通道只收非 pre-release | proved-bounded（10 種設定 × 6 個執行版本 × 65 個版本 × 是否 pre-release） | `release::channel::invariants::a_beta_build_follows_stable_whatever_the_settings` |
| R4 | 在合理的版本上，`newer` 是嚴格弱序：不自反、不對稱、遞移，等價關係也遞移 | proved-bounded（65 個版本的每個三元組：274,625 個） | `release::channel::invariants::newer_is_a_strict_order_on_plausible_versions` |
| R5 | `pick_in` 選到的是合格版本中最新的一個，與清單順序無關 | property-tested（3,000 個隨機清單 × 正反兩種順序 × 2 個通道 × 3 個執行版本） | `release::channel::invariants::the_pick_is_the_newest_eligible_release_in_any_order` |
| R6 | 測試金鑰只在 debug build 生效 | unverifiable（條件是 `cfg(debug_assertions)`，而測試只建 debug；這一輪沒有建 release build） | — |

### 對外開關（`app/src/yuzora/mod.rs`）

| # | 不變式 | 狀態 | 測試 |
| --- | --- | --- | --- |
| M1 | 回報問題的網址一定是 `ISSUES_URL?body=…`：query 只有 unreserved 字元與 `%XX`，解碼後就是訊息本身加上版本資訊 | property-tested（3,000 則隨機訊息，≤40 字、24 種字元，含 URL 分隔字元、換行、非 ASCII） | `yuzora::outbound_invariants::feedback_goes_to_yuzoras_issues_whatever_it_says` |

遙測、自我更新、update notes 媒體、core bundle script 這四個開關是 `const true`，由既有的 `nothing_goes_to_herdr_dev` 測試守著，這一輪沒有重新驗。

## 反例與修正

以下四個反例都先留了紅燈紀錄，再做最小修正，測試隨之轉綠。四個都要在特定前提下才會發生，嚴重度低。

1. **G14：只有 key、沒有值的 protocol 設定**（`yuzora-git` `trust::transports`）
   - 重現：全域設定寫成 `[protocol]\n\tallow\n`。
   - git 的行為：讀 `protocol.allow` 時以 `missing value` 結束，什麼都不連。
   - 修正前的行為：`transports` 用 `split_once(' ')` 讀設定，這一行被跳過、當成沒設定，於是在 URL 來自使用者時給出 `file:git:http:https:ssh`。git 拿到 `GIT_ALLOW_PROTOCOL` 後就不再讀 `protocol.*.allow`，照這份清單連線。
   - 紅燈：157 個設定中，129 個判斷和 git 不同。
   - 修正：只有 key 的行當成空值，空值不允許任何傳輸方式，與 git 的結果相同。
   - 影響範圍：多放行的只有 git 自己的傳輸方式，remote helper 本來就擋著。
2. **D1：PostgreSQL socket 資料夾的大小寫**（`yuzora-db` `password_may_follow`）
   - 重現：密碼存給 host `/s`，再把 host 改成 `/S`。
   - 修正前的行為：允許密碼帶過去。但在大小寫有別的檔案系統上，這是兩個不同的資料夾，也就是兩台不同的伺服器。
   - 修正：任一邊以 `/` 開頭時，逐字比對路徑。
3. **S2：pattern 形式的主機名**（`yuzora-ssh` `known_hosts::trust`）
   - 重現：`trust(path, "*", 22, "ssh-ed25519", A)` 會寫出 `* ssh-ed25519 A`。
   - 後果：之後任何主機在 port 22 出示 A 都判成 Trusted，出示其他 ed25519 key 都判成 Changed。
   - `*.com`、`ex?mple.com`、`a,example.com`、`!x`、`|1|x|y` 也有類似的效果。
   - 修正：lookup name 含 `*`、`?`、`,`，或以 `!`、`|` 開頭時，拒絕寫入。正常的 DNS 名稱或 IP 不會有這些字元。
4. **R2：只有點的檔名**（`app/src/yuzora/release/manifest.rs` `checks`）
   - 重現：manifest 的 target URL 寫成 `…/v0.1.0-beta.3/..`。
   - 修正前的行為：`checks` 通過，curl 實際請求的是 `/NakiriYuuzu/Yuzora/releases/download/`。寫成 `.` 時，請求的是 release 資料夾本身。
   - 影響範圍：manifest 要有 release 金鑰的簽章才會被讀，所以這只是縱深防禦。
   - 修正：拒絕只由 `.` 組成的檔名。

## TLA+ 模型

`app/scripts/yuzora/formal tla`（也就是 CI 的 Formal tla job）只會跑同名的 `<Name>.cfg`，也就是表中的 `TrustList.cfg` 與 `KeptAnswer.cfg`。另外兩個 cfg 要手動執行：`TrustListNoLocks.cfg` 預期會失敗，`KeptAnswerDeep.cfg` 要跑 15 分鐘。

| 模型 | 對應程式 | 界 | 結果 |
| --- | --- | --- | --- |
| `TrustList.tla`＋`TrustList.cfg` | `git_trust::trust_at`：行程內 mutex、檔案鎖、讀清單、寫 `<file>.<pid>.tmp`、rename | 2 個行程 × 2 條執行緒 | NoLostTrust、TmpAlone 成立：產生 785 個狀態，565 個不同狀態，深度 25 |
| `TrustList.tla`＋`TrustListNoLocks.cfg` | 同上，但檔案系統沒有鎖（`File::lock` 回 Unsupported） | 同上 | NoLostTrust 被違反，搜尋到深度 12–13 時找到反例（深度隨 worker 數變化）：兩個寫入者讀到同一份清單，後 rename 的那個蓋掉另一個寫入的 id。這是預期結果，記錄的是已知限制 |
| `KeptAnswer.tla`＋`KeptAnswer.cfg` | `programs_here_at`、`kept_answer`、`still_stands`、`index_is_plain`。每讀一個檔案算一步，順序照程式（index 先於 config）；RACY 是否成立由模型自由選擇 | 2 個呼叫者（對稱）× 各 2 次呼叫，寫入 ≤2 次 | TypeOK、EntryConsistent、LikeAScan 成立：產生 11,710,144 個狀態，5,036,345 個不同狀態，深度 47，約 25–50 秒 |
| `KeptAnswer.tla`＋`KeptAnswerDeep.cfg` | 同上 | 寫入 ≤3 次 | 成立：產生 226,916,429 個狀態，92,635,257 個不同狀態，深度 48，14 分 24 秒 |

為了確認 KeptAnswer 真的抓得到錯，在 CI 界上跑了 4 個故意改壞的模型：
- 拿掉 `index_is_plain` 的第二次戳記比對：違反 EntryConsistent。
- 拿掉掃描後 index 戳記的比對：違反 EntryConsistent。
- 拿掉 gitlink 檢查：違反 EntryConsistent。
- 把「只改看過的那一筆」改成「改任何一筆」：模型抓不到。這一行防的狀況超出模型的抽象範圍，因為模型只把 index 簡化成「有沒有 gitlink」，戳記以外的檔案也全部併入 config。

模型省略了 HEAD、objects/、refs/、remotes/、branches/、modules/ 與 `.git` 的查找。程式裡，這些檔案和 config 用同一種方式比對戳記。

## Kani

Kani 無法建置 `app/` 的 crate。`yuzora-core` 經 `gpui-shell` 依賴 gpui，而 gpui 依賴的 backtrace 0.3.76 在 Kani 的工具鏈下編譯失敗：

```
error[E0659]: `unreachable` is ambiguous --> backtrace-0.3.76/src/types.rs:74:9
```

證明因此要放在 `app/scripts/yuzora/proofs`（只依賴 serde、serde_json），用 `#[path]` 帶入單一個純檔案。這一輪範圍內，只有 `yuzora-ssh/src/config.rs` 符合條件（只用 std 與 serde），可以試 S4、S5。

結果是沒有一個證明在合理時間內跑完，所以這一輪沒有加入 Kani 證明。CI 的 `formal kani` 會跑 proofs 裡每一個 harness，跑不完的 harness 會拖垮 CI，因此不放進去。試過的界如下（CBMC 6.11.0，本機 M 系列）：

| harness | 界 | 結果 |
| --- | --- | --- |
| S4：`wildcard_match` 對照 OpenSSH，參考實作用遞迴 | pattern ≤4（{a, b, \*, ?}）、名稱 ≤4（{a, b, A, \*, ?}），unwind 26 | 13 分鐘沒結束，手動中止 |
| S4：同上，參考實作改用表格 | pattern ≤3、名稱 ≤3，unwind 18 | 20 分鐘逾時；100,118 個 VCC，簡化後剩 46,202 個 |
| S4：名稱的字元改成任意 Unicode scalar | pattern ≤2（{a, \*, ?}）、名稱 ≤2，unwind 8 | 10 分鐘逾時；31,158 個 VCC，簡化後剩 12,809 個 |
| S5：`safe_name` | 3 個任意 Unicode scalar；3 個 ASCII；2 個 ASCII | 分別在 6、8、約 10 分鐘時仍未結束，手動中止 |

這兩個函式都會把 `&str` 收集成 `Vec<char>`，或對字串做 `contains` 搜尋；CBMC 要展開 UTF-8 解碼與字串搜尋的迴圈，成本主要卡在這裡。

S4、S5 改用 `yuzora-ssh` 裡的窮舉測試。它們的界都比 Kani 能跑完的界大，但字元只涵蓋列出的字母表，沒有涵蓋所有 Unicode。

其他檔案都帶不進 proofs：

| 檔案 | 帶不進來的原因 |
| --- | --- |
| `git_trust.rs` | 用到 `crate::remote`／`crate::paths` |
| `trust.rs`、`fsops.rs` | 是 crate 內部的模組 |
| `svg/wire.rs` | 用 gpui |
| `known_hosts.rs` | 用 base64／hmac |
| `secrets.rs` | 用 keyring |
| db 的 `config.rs` | 用 `yuzora_core` |
| `manifest.rs` | 用 minisign |

這些檔案維持窮舉或隨機測試。

範圍內的 unsafe 只有 FFI（statfs、openat、xattr、Windows job API），所以 miri 不適用。

## 重跑指令

在 worktree 根目錄執行，環境照 `AGENTS.md` 設定（`DEVELOPER_DIR`、Zig 0.16.0、`CARGO_TARGET_DIR`）：

```bash
cd app
scripts/yuzora/test-isolated -p yuzora-core invariants
scripts/yuzora/test-isolated -p yuzora-git trust::invariants
scripts/yuzora/test-isolated -p yuzora-db config::invariants
scripts/yuzora/test-isolated -p yuzora-ssh known_hosts::invariants
scripts/yuzora/test-isolated -p yuzora-files invariants
scripts/yuzora/test-isolated -p yuzora-files no_way_of_naming
scripts/yuzora/test-isolated -p herdr-app invariants      # release、channel、outbound
scripts/yuzora/formal tla                                # TLC：每個 <Name>.tla＋<Name>.cfg（本目錄的 TrustList、KeptAnswer）
cd ../docs/beta2/research/tla
tlc -workers auto -config KeptAnswerDeep.cfg KeptAnswer.tla        # 加深界，約 15 分鐘
tlc -workers auto -config TrustListNoLocks.cfg TrustList.tla       # 預期違反 NoLostTrust
```

Rust 測試隨各 crate 的 `cargo test` 在 CI 執行；Kani 與 TLC 由 `.github/workflows/formal.yml` 呼叫 `formal` 執行。
