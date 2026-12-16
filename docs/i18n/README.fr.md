# CCopy

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="../../README.en.md">English</a> |
  <a href="./README.zh-TW.md">繁體中文</a> |
  <a href="./README.ja.md">日本語</a> |
  <a href="./README.ko.md">한국어</a> |
  <a href="./README.es.md">Español</a> |
  <b>Français</b> |
  <a href="./README.de.md">Deutsch</a> |
  <a href="./README.ru.md">Русский</a>
</p>

Gestionnaire léger et rapide d'historique du presse-papiers écrit en Rust + Slint.

- Site web : https://cgodx.github.io/CCopy/
- GitHub : https://github.com/CGodX/CCopy
- Gitee : https://gitee.com/ccgod/CCopy

## Fonctionnalités

- 📝 **Historique de texte** — Enregistre automatiquement tout texte copié
- 🖼️ **Aperçu d'images** — Miniatures asynchrones pour captures d'écran et fichiers image
- 📁 **Suivi de fichiers** — Enregistre les chemins copiés avec badges de type
- 🔍 **Recherche instantanée** — Filtrage par mot-clé avec priorité aux notes
- 🏷️ **Catégories** — Filtre rapide par Tout / Notés / Texte / Image / Fichiers
- ⌨️ **100 % clavier** — Navigation et collage sans souris
- 📦 **Stockage SQLite** — Persistance locale fiable
- ⚙️ **Paramètres** — Démarrage auto, raccourci global, langue, nettoyage auto et synchro
- 📌 **Protection par note** — `F2` pour annoter un élément et le protéger du nettoyage automatique
- ☁️ **Synchro WebDAV** — Synchronisation multi-appareils avec fusion LWW et cache ETag
- 🌐 **Internationalisation** — 9 langues intégrées, détection système par défaut et changement à chaud

## Règles de synchronisation WebDAV

| Type | Notés=Oui + Images=Oui | Notés=Oui + Images=Non | Notés=Non + Images=Oui | Notés=Non + Images=Non |
|---|---|---|---|---|
| Texte / Fichiers | Note requise | Note requise | Tout synchroniser | Tout synchroniser |
| Images | Note requise | Non synchronisé | Tout synchroniser | Non synchronisé |

## Captures d'écran

<img src="../../assets/main.png" alt="Fenêtre principale CCopy" width="500" />

<img src="../../assets/settings.png" alt="Paramètres et statistiques CCopy" width="575" />

## Raccourcis

| Raccourci | Action |
|---|---|
| `Alt + V` | Ouvrir le panneau (personnalisable) |
| `↑` / `↓` | Déplacer la sélection |
| `Alt + ←` / `Alt + →` | Changer de catégorie |
| `Enter` | Coller l'élément sélectionné |
| `F2` | Modifier la note |
| `Del` | Supprimer l'élément |
| `Esc` | Fermer le panneau |

## Compilation

```bash
cargo run
cargo build --release
```
