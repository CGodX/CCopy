# CCopy

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="../../README.en.md">English</a> |
  <b>繁體中文</b> |
  <a href="./README.ja.md">日本語</a> |
  <a href="./README.ko.md">한국어</a> |
  <a href="./README.es.md">Español</a> |
  <a href="./README.fr.md">Français</a> |
  <a href="./README.de.md">Deutsch</a> |
  <a href="./README.ru.md">Русский</a>
</p>

使用 Rust + Slint 打造的輕量級剪貼簿歷史紀錄工具。

- 官網：https://cgodx.github.io/CCopy/
- GitHub：https://github.com/CGodX/CCopy
- Gitee：https://gitee.com/ccgod/CCopy

## 功能特性

- 📝 **文字歷史** — 自動記錄所有複製的文字內容
- 🖼️ **圖片預覽** — 支援截圖與圖片檔案非同步內嵌縮圖預覽
- 📁 **檔案紀錄** — 記錄複製的檔案路徑並顯示檔名與類型標籤
- 🔍 **搜尋篩選** — 支援關鍵字搜尋，備註命中優先置頂
- 🏷️ **分類切換** — 依「全部 / 標記 / 文字 / 圖片 / 檔案」快速篩選
- ⌨️ **純鍵盤導覽** — 無需滑鼠即可完成瀏覽、備註與貼上
- 📦 **SQLite 持久化** — 本機資料庫儲存，重啟不遺失
- ⚙️ **設定面板** — 可設定開機自啟、全域快捷鍵、介面語言、自動清理與同步
- 📌 **備註豁免** — 按 `F2` 新增備註，帶備註紀錄不會被自動清理
- ☁️ **WebDAV 多端同步** — 支援多裝置 LWW 增量同步與 ETag 快取
- 🌐 **多語言國際化** — 內建 9 種語言，預設跟隨系統語言，切換即時熱更新

## 同步規則

| 內容類型 | 僅標記=開 + 圖片=開 | 僅標記=開 + 圖片=關 | 僅標記=關 + 圖片=開 | 僅標記=關 + 圖片=關 |
|---|---|---|---|---|
| 文字 / 檔案 | 需有備註 | 需有備註 | 全部同步 | 全部同步 |
| 圖片 | 需有備註 | 不同步 | 全部同步 | 不同步 |

## 截圖展示

<img src="../../assets/main.png" alt="CCopy 主介面" width="500" />

<img src="../../assets/settings.png" alt="CCopy 設定與統計" width="575" />

## 快捷鍵

| 快捷鍵 | 操作 |
|---|---|
| `Alt + V` | 喚起面板（可在設定中修改） |
| `↑` / `↓` | 上下移動選取項目 |
| `Alt + ←` / `Alt + →` | 切換分類 |
| `Enter` | 貼上選中項目至原視窗 |
| `F2` | 編輯備註 |
| `Del` | 刪除紀錄 |
| `Esc` | 關閉面板 |

## 編譯與執行

```bash
cargo run
cargo build --release
```
