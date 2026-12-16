# CCopy

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="../../README.en.md">English</a> |
  <a href="./README.zh-TW.md">繁體中文</a> |
  <b>日本語</b> |
  <a href="./README.ko.md">한국어</a> |
  <a href="./README.es.md">Español</a> |
  <a href="./README.fr.md">Français</a> |
  <a href="./README.de.md">Deutsch</a> |
  <a href="./README.ru.md">Русский</a>
</p>

Rust + Slint で構築された高速・軽量なデスクトップ・クリップボード履歴ツールです。

- 公式サイト: https://cgodx.github.io/CCopy/
- GitHub: https://github.com/CGodX/CCopy
- Gitee: https://gitee.com/ccgod/CCopy

## 主な機能

- 📝 **テキスト履歴** — コピーしたテキストを自動で記録
- 🖼️ **画像プレビュー** — スクリーンショットや画像ファイルを非同期サムネイル表示
- 📁 **ファイル記録** — コピーしたファイルパスを種別タグ付きで記録
- 🔍 **高速検索** — キーワード検索でメモ一致を最優先表示
- 🏷️ **カテゴリ分類** — すべて / メモ付き / テキスト / 画像 / ファイルで即座に絞り込み
- ⌨️ **キーボード完結** — マウス不要で選択・メモ・削除・貼り付けが可能
- 📦 **SQLite 永続化** — ローカル保存で再起動後も履歴を維持
- ⚙️ **設定画面** — 自動起動・グローバルホットキー・表示言語・自動クリーンアップ・同期を設定
- 📌 **メモ保護** — `F2` でメモを付けた項目は自動削除から保護
- ☁️ **WebDAV 同期** — LWW マージと ETag キャッシュによるマルチデバイス同期
- 🌐 **多言語対応** — 9 言語を内蔵し、OS 言語を自動検出・再起動不要で即時切替

## WebDAV 同期ルール

| 種類 | メモのみ=ON + 画像=ON | メモのみ=ON + 画像=OFF | メモのみ=OFF + 画像=ON | メモのみ=OFF + 画像=OFF |
|---|---|---|---|---|
| テキスト / ファイル | メモ必須 | メモ必須 | すべて同期 | すべて同期 |
| 画像 | メモ必須 | 同期しない | すべて同期 | 同期しない |

## スクリーンショット

<img src="../../assets/main.png" alt="CCopy メイン画面" width="500" />

<img src="../../assets/settings.png" alt="CCopy 設定と統計" width="575" />

## ショートカット

| キー | 操作 |
|---|---|
| `Alt + V` | 履歴パネルを開く（設定で変更可能） |
| `↑` / `↓` | 項目を上下に移動 |
| `Alt + ←` / `Alt + →` | カテゴリを切替 |
| `Enter` | 選択項目を元のウィンドウへ貼り付け |
| `F2` | メモを編集 |
| `Del` | 選択項目を削除 |
| `Esc` | パネルを閉じる |

## ビルドと実行

```bash
cargo run
cargo build --release
```
