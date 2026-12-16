# CCopy

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="../../README.en.md">English</a> |
  <a href="./README.zh-TW.md">繁體中文</a> |
  <a href="./README.ja.md">日本語</a> |
  <a href="./README.ko.md">한국어</a> |
  <a href="./README.es.md">Español</a> |
  <a href="./README.fr.md">Français</a> |
  <b>Deutsch</b> |
  <a href="./README.ru.md">Русский</a>
</p>

Ein schneller, schlanker Zwischenablage-Verlauf für den Desktop in Rust + Slint.

- Website: https://cgodx.github.io/CCopy/
- GitHub: https://github.com/CGodX/CCopy
- Gitee: https://gitee.com/ccgod/CCopy

## Funktionen

- 📝 **Textverlauf** — Zeichnet kopierten Text automatisch auf
- 🖼️ **Bildvorschau** — Asynchrone Vorschaubilder für Screenshots und kopierte Bilddateien
- 📁 **Dateiverlauf** — Speichert kopierte Dateipfade mit Typ-Kennzeichnung
- 🔍 **Sofortsuche** — Stichwortsuche mit Priorität für Einträge mit Notiz
- 🏷️ **Kategorien** — Schnelles Filtern nach Alle / Notiert / Text / Bild / Dateien
- ⌨️ **Tastatursteuerung** — Vollständig ohne Maus bedienbar
- 📦 **SQLite-Speicher** — Lokale Persistenz über Neustarts hinweg
- ⚙️ **Einstellungen** — Autostart, globaler Hotkey, Sprache, automatische Bereinigung und Sync
- 📌 **Notizschutz** — Mit `F2` kommentierte Einträge sind dauerhaft vor automatischer Bereinigung geschützt
- ☁️ **WebDAV-Sync** — Geräteübergreifende Synchronisation mit LWW-Merge und ETag-Cache
- 🌐 **Internationalisierung** — 9 Sprachen integriert, folgt standardmäßig der Systemsprache, sofortiges Umschalten ohne Neustart

## WebDAV-Sync-Regeln

| Inhaltstyp | Nur Notiert=An + Bilder=An | Nur Notiert=An + Bilder=Aus | Nur Notiert=Aus + Bilder=An | Nur Notiert=Aus + Bilder=Aus |
|---|---|---|---|---|
| Text / Dateien | Notiz erforderlich | Notiz erforderlich | Alle syncen | Alle syncen |
| Bilder | Notiz erforderlich | Kein Sync | Alle syncen | Kein Sync |

## Screenshots

<img src="../../assets/main.png" alt="CCopy Hauptfenster" width="500" />

<img src="../../assets/settings.png" alt="CCopy Einstellungen und Statistik" width="575" />

## Tastenkürzel

| Kürzel | Aktion |
|---|---|
| `Alt + V` | Verlauf öffnen (in den Einstellungen anpassbar) |
| `↑` / `↓` | Auswahl hoch / runter bewegen |
| `Alt + ←` / `Alt + →` | Kategorie wechseln |
| `Enter` | Ausgewählten Eintrag einfügen |
| `F2` | Notiz bearbeiten |
| `Del` | Eintrag löschen |
| `Esc` | Panel schließen |

## Bauen & Starten

```bash
cargo run
cargo build --release
```
