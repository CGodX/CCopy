# CCopy

<p align="center">
  <a href="./README.md">简体中文</a> |
  <b>English</b> |
  <a href="./docs/i18n/README.zh-TW.md">繁體中文</a> |
  <a href="./docs/i18n/README.ja.md">日本語</a> |
  <a href="./docs/i18n/README.ko.md">한국어</a> |
  <a href="./docs/i18n/README.es.md">Español</a> |
  <a href="./docs/i18n/README.fr.md">Français</a> |
  <a href="./docs/i18n/README.de.md">Deutsch</a> |
  <a href="./docs/i18n/README.ru.md">Русский</a>
</p>

A fast, lightweight desktop clipboard history manager built with Rust + Slint.

- Website: https://cgodx.github.io/CCopy/
- GitHub: https://github.com/CGodX/CCopy
- Gitee: https://gitee.com/ccgod/CCopy

## Features

- 📝 **Text History** — Automatically records copied text entries
- 🖼️ **Image Preview** — Inline async thumbnail previews for screenshots and copied image files
- 📁 **File Tracking** — Records copied file paths with filename previews and type badges
- 🔍 **Instant Search** — Keyword filtering with note matches ranked first
- 🏷️ **Category Filters** — Quickly filter by All / Marked / Text / Image / Files
- ⌨️ **Keyboard-First** — Full keyboard navigation without touching the mouse
- 📦 **SQLite Persistence** — Local SQLite storage survives restarts
- 🎯 **Caret Positioning** — Pops up right near your cursor on Windows
- ⚙️ **Settings Panel** — Configure launch at login, global hotkey, language, auto-cleanup, and sync
- 📊 **Statistics** — View total, noted, text, image, and file counts
- 📌 **Note Protection** — Press `F2` to annotate items; noted entries are exempt from auto-cleanup
- 📌 **Pin Mode** — Keep the window visible without auto-hiding
- ☁️ **WebDAV Sync** — Multi-device clipboard sync with LWW conflict resolution and ETag caching
- 🌐 **Internationalization** — Built-in 9 languages, auto-detects OS locale by default, live hot-reload switching

## WebDAV Sync Rules

Two orthogonal switches control which items are synced:

| Content Type | Noted Only = On + Images = On | Noted Only = On + Images = Off | Noted Only = Off + Images = On | Noted Only = Off + Images = Off |
|---|---|---|---|---|
| Text / Files | Note required | Note required | Sync all | Sync all |
| Images | Note required | Not synced | Sync all | Not synced |

## Screenshots

Clipboard items and stats shown below are demo data.

<img src="assets/main.png" alt="CCopy main window showing text notes, image preview, and file entries" width="500" />

<img src="assets/settings.png" alt="CCopy general settings and statistics" width="575" />

## Shortcuts

| Shortcut | Action |
|---|---|
| `Alt + V` | Toggle history panel (customizable in Settings) |
| `↑` / `↓` | Move selection up / down |
| `Alt + ←` / `Alt + →` | Cycle category filter |
| `Enter` | Paste selected item into previous window |
| `F2` | Edit note for selected item |
| `Del` | Delete selected item |
| `Esc` | Close panel |

## Build & Run

Requirements: Rust 1.88+, Slint 1.16.1

```bash
# Development (with Slint hot reload)
cargo run

# Release build
cargo build --release

# Packaging
cargo packager --release --formats nsis   # Windows installer
bash packager/macos.sh                    # macOS DMG
```
