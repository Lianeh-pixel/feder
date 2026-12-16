# Feder Office einrichten (eigener Windows-Installer)

Ersetzt seit Dezember 2026 den NSIS-Assistenten (`packaging/windows-setup/feder-office-setup.nsi`,
wird nicht mehr gebaut). Dunkles Feder-Design (Anthrazit mit Farbschimmer), randloses Fenster,
ein Klick zum Installieren; derselbe Ordner, dieselben Registry-Einträge wie vorher, damit eine
ältere Installation einfach überschrieben wird.

- `feder-setup` – Oberfläche, Installieren und Entfernen (Rust, egui). Ohne angehängtes Paket
  arbeitet die Datei als „Feder deinstallieren.exe“.
- `feder-pack` – hängt die portablen App-Ordner, Dateisymbole und „Neu“-Vorlagen als
  zstd-komprimiertes tar an die setup.exe (Aufruf siehe `.github/workflows/build.yml`, Job windows-suite).
- `setup.exe /S` installiert ohne Fenster, `Feder deinstallieren.exe /S` entfernt ohne Fenster.
- Vorschau unter Linux: `FEDER_VORSCHAU=laeuft|fertig|fehler|optionen` zeigt eine Seite direkt;
  installiert wird dort nur in einen Probeordner im Temp-Verzeichnis.

Schrift: Inter (SIL Open Font License, `assets/schriften/OFL.txt`).
