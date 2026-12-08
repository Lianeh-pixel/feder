# Feder

Eigene Office-Suite mit Textverarbeitung, Tabellenkalkulation und Präsentationen, lokal
installierbar unter Linux und Windows.

Die Suite besteht aus drei eigenständigen Desktop-Apps. Alle drei sind in Rust geschrieben,
nutzen [egui](https://github.com/emilk/egui) als Oberfläche und laufen nativ unter Windows,
Linux, macOS, FreeBSD und im Browser (WebAssembly).

| Ordner | App | Ersetzt | Dateiformate | Version |
|---|---|---|---|---|
| [`wordcraft/`](wordcraft/) | **Feder Text** (WordCraft) | Word | .docx, öffnet .odt, .rtf, .html, .md, .txt, Export PDF | 0.18.1 |
| [`gridcraft/`](gridcraft/) | **Feder Tabelle** (GridCraft) | Excel | .xlsx, Export PDF | 0.19.1 |
| [`deckcraft/`](deckcraft/) | **Feder Folie** (DeckCraft) | PowerPoint | .pptx, Export PDF | 0.19.0 |

## Herkunft

Der Code stammt aus den Open-Source-Projekten
[storytold/wordcraft](https://github.com/storytold/wordcraft),
[storytold/gridcraft](https://github.com/storytold/gridcraft) und
[storytold/deckcraft](https://github.com/storytold/deckcraft) des ArtCraft-Teams
(Lizenz MIT oder Apache-2.0, frei wählbar). Die Lizenzdateien (`LICENSE-MIT`,
`LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md`) liegen in jedem App-Ordner und müssen erhalten
bleiben. Name, Wortmarke und Logos von ArtCraft (`*/docs/brand/`) sind **nicht** frei lizenziert.

## Bauen und starten

Voraussetzung: Rust 1.95 oder neuer (<https://rustup.rs>). Jede App ist ein eigener
Cargo-Workspace:

```sh
cd wordcraft   # oder gridcraft, deckcraft
cargo run --release -p wordcraft
```

Linux braucht zusätzlich die Entwicklungspakete für Fenster und Grafik (unter Debian/Ubuntu
etwa `libxkbcommon-dev libwayland-dev libvulkan1`).

Die Oberfläche ist ohne weitere Schritte **nur Englisch**. Für Deutsch muss beim Bauen das
Übersetzungs-Repo [storytold/craft-i18n](https://github.com/storytold/craft-i18n) ausgecheckt
und über `CRAFT_I18N_DIR` angegeben werden (der passende Stand steht jeweils in
`craft-i18n.rev`, falls vorhanden).

## Installer

Was es für Linux und Windows schon gibt und was noch fehlt, steht in
[docs/installer.md](docs/installer.md).
