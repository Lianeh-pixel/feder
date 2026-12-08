# Installer für Linux und Windows: Stand und Lücken

## Was schon da ist

Jede App bringt unter `<app>/packaging/` fertige Paket-Skripte mit.

**Windows** (`packaging/windows/package.ps1`, dazu `packaging/windows-setup/feder-setup.nsi`)
- Klassischer Installer `…-windows-x64-setup.exe` (NSIS): installiert ohne Admin-Rechte nach
  `%LOCALAPPDATA%\Programs\Feder`, mit Startmenü- und Desktop-Verknüpfung und Deinstallation über
  „Apps & Features“.
- MSI-Installer (WiX v5) für x64, x86 und arm64. Installiert standardmäßig nur für den
  aktuellen Benutzer, ohne Admin-Rechte; wahlweise für alle Benutzer.
- Portable ZIP (exe ohne Installation).
- Die C-Laufzeit ist statisch gelinkt, es wird kein Visual-C++-Redistributable gebraucht.
- Benötigt: Rust mit MSVC-Toolchain, Windows SDK, WiX v5 mit UI- und Util-Erweiterung.

**Linux** (`packaging/linux/package.sh`)
- AppImage (läuft auf jeder Distribution), .deb (Debian, Ubuntu, Mint), .rpm (Fedora,
  openSUSE), .tar.gz, dazu Flatpak (`packaging/linux/flatpak/`).
- Desktop-Eintrag, Icons, MIME-Typen (Doppelklick auf .docx/.xlsx/.pptx) und AppStream-Daten.
- Benötigt: cargo, nfpm (deb/rpm), appimagetool (wird bei Bedarf geladen).

**Automatisierung**: `<app>/.github/workflows/release.yml` baut alle Pakete auf GitHub Actions.

## Was noch fehlt

1. ~~**Die Build-Pipelines laufen hier nicht.**~~ Erledigt: `.github/workflows/build.yml` baut
   alle drei Apps für Windows x64 (MSI, portable ZIP) und Linux x86_64 (AppImage, deb, rpm,
   tar.gz). Start manuell unter Actions → „Office bauen“; ein Tag wie `v0.1.0` legt zusätzlich ein
   GitHub-Release mit allen Dateien an. Die Workflows in den App-Unterordnern bleiben als Vorlage
   liegen, GitHub führt sie nicht aus. Noch offen: arm64-Builds, Flatpak, Signatur.

2. **Ein gemeinsamer Office-Installer.** Heute gibt es drei getrennte Installer. Für „eine
   Office-App“ fehlt ein Bündel: unter Windows ein WiX-Bundle (eine Setup.exe, die alle drei MSIs
   installiert) oder ein gemeinsames MSI; unter Linux ein Meta-Paket `office`, das die drei
   Pakete als Abhängigkeit zieht. Optional ein kleiner Starter mit drei Kacheln.

3. **Eigener Name: teilweise erledigt.** Die Apps heißen jetzt Feder Text, Feder Tabelle und
   Feder Folie: Fenstertitel, Info-Dialog, Menüs, Startmenü, Installer- und Paketnamen,
   Programmeigenschaften, Desktop-Eintrag, Hersteller „Feder“ und neue WiX-UpgradeCodes. Bei
   WordCraft und GridCraft ersetzt die Übersetzungsschicht den alten Namen in allen Texten.
   Noch offen: die Logos (noch die ArtCraft-Icons), die interne App-Kennung `ai.storyteller.*`,
   die Programmdateien (`wordcraft.exe` usw.) und einzelne Meldungen in DeckCraft und WordCraft,
   die nicht über die Übersetzung laufen.

4. **Update-Prüfung.** Die Apps fragen über `craft-update` die Releases des Original-Projekts ab.
   Für eigene Builds muss das auf dieses Repo umgestellt oder abgeschaltet werden, sonst würde
   eine Original-Version die eigene überschreiben.

5. **Deutsche Oberfläche.** Die Übersetzungen kommen aus `storytold/craft-i18n` und werden nur
   eingebaut, wenn `CRAFT_I18N_DIR` gesetzt ist. Das muss in die Build-Pipeline.

6. **Code-Signatur (Windows).** Ohne Zertifikat zeigt Windows SmartScreen beim ersten Start eine
   Warnung („Unbekannter Herausgeber“). Für den Eigengebrauch reicht „Trotzdem ausführen“; für
   Weitergabe braucht es ein Code-Signing-Zertifikat (z. B. Azure Trusted Signing, das
   `sign.ps1` schon unterstützt).

## Empfehlung

Auf dem vorhandenen Rust-Grundgerüst aufbauen, statt Tauri oder Electron neu anzufangen: Die
Apps sind bereits native Desktop-Programme mit fertigen Installern, eine zusätzliche Hülle wäre
überflüssig. Als nächster Schritt reicht Punkt 1: ein Workflow, der die vorhandenen Skripte
aufruft. Danach liefert jedes Release fertige MSI- und Linux-Pakete.
