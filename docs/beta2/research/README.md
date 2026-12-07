# beta.2 研究資料

| 檔案 | 內容 |
| --- | --- |
| `intellij-git-research.md` | IntelliJ IDEA Community 的 Git 功能清單與效能架構調查，附原始碼路徑。L2 必讀 |
| `invariants-models.md` | 資料模型與跨層契約的不變式目錄：每條的出處、守著的函式、驗證狀態（窮舉、proptest、TLA+、反例）與重跑指令；TLA+ 模型在 `tla/` |
| `design/p1-outline.txt`～`p6-outline.txt` | 設計稿 6 張畫板的結構大綱：p1 工作區、p2 檔案、p3 Git、p4 資料庫、p5 SSH／SFTP、p6 共用側欄 5 模式 |

不在 repo 內的原始資料（11 MB 以上，只在本機）：

- 設計稿原檔：`/Users/yuuzu/HanaokaYuuzu/App/Tauri/.yuzora-lanes/beta2-research/design/Yuzora ADE Redesign × GPUI Kit.html`
- 同目錄 `p<N>/markup.html`（原始標記）、`p<N>/logic.js`（畫板資料與狀態邏輯），以及解包腳本 `unpack.py`、`unpack_nested.py`、`outline.py`
- IntelliJ 原始碼 sparse clone：`.yuzora-lanes/beta2-research/intellij/`；registry 預設值：`raw/registry.properties`
- 總指揮的決策摘要：`.yuzora-lanes/beta2-research/decisions.md`（已整理進 `docs/beta2/architecture.md`，以 repo 內版本為準）
