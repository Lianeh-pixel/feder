#!/usr/bin/env bash
# Das Linux-Paket "feder-office" (.rpm für Fedora, dazu .deb): die App "Feder" (feder/), die Feder
# Text, Feder Tabelle, Feder Folie und Feder Leser in einem Fenster zeigt, und die vier Programme
# dazu aus den .tar.gz, die <app>/packaging/linux/package.sh baut. Im Startmenü steht nur Office (Paket und App-ID bleiben feder).
#
#   packaging/linux-suite/build.sh --feder <feder/target/release/feder> <feder-text…tar.gz> <feder-tabelle…tar.gz> <feder-folie…tar.gz> <feder-leser…tar.gz> [--out DIR]
#
# Das deutsche Wörterbuch liegt nur einmal im Paket (/usr/share/feder/woerterbuch); jedes
# Programm findet es über einen Verweis an seinem gewohnten Ort (/usr/share/<programm>/woerterbuch).
# Braucht nfpm (https://nfpm.goreleaser.com).
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

OUT="$PWD/dist"
TARS=()
FEDER=
while [[ $# -gt 0 ]]; do
  case "$1" in
    --out) OUT="$2"; shift 2 ;;
    --feder) FEDER="$2"; shift 2 ;;
    -h | --help) sed -n '2,11p' "$0"; exit 0 ;;
    *) TARS+=("$1"); shift ;;
  esac
done
if [[ ${#TARS[@]} -ne 4 ]]; then
  echo "vier .tar.gz erwartet (Text, Tabelle, Folie, Leser)" >&2
  exit 2
fi
[[ -x "$FEDER" ]] || { echo "--feder: das gebaute Programm feder/target/release/feder fehlt" >&2; exit 2; }
command -v "${NFPM:-nfpm}" >/dev/null || { echo "nfpm fehlt (https://nfpm.goreleaser.com/install/)" >&2; exit 1; }
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

# Version und Architektur aus dem Namen: feder-text-1.0.0-linux-x86_64.tar.gz
first="$(basename "${TARS[0]}")"
# FEDER_VERSION (im Build 1.0.<Laufnummer>, wie unter Windows) geht vor: Mit einer immer gleichen
# Version hielte dnf jedes neuere Paket für schon installiert.
VERSION="${FEDER_VERSION:-$(sed -E 's/^feder-[a-z]+-(.+)-linux-.+\.tar\.gz$/\1/' <<<"$first")}"
ARCH="$(sed -E 's/^.*-linux-(.+)\.tar\.gz$/\1/' <<<"$first")"
case "$ARCH" in
  x86_64) NFPM_ARCH=amd64 ;;
  aarch64) NFPM_ARCH=arm64 ;;
  *) echo "unbekannte Architektur $ARCH" >&2; exit 2 ;;
esac

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/root"
mkdir -p "$STAGE/usr"
for t in "${TARS[@]}"; do
  mkdir -p "$WORK/x"
  tar -C "$WORK/x" -xzf "$t"
  # Jedes Archiv enthält einen Ordner <name>/ mit bin/ und share/.
  cp -R "$WORK"/x/*/. "$STAGE/usr/"
  rm -rf "$WORK/x"
done

# Die Kommandozeilen-Werkzeuge (*-cli) braucht das Büropaket nicht; sie machen es nur doppelt so groß.
rm -f "$STAGE"/usr/bin/*-cli

# Die App Feder. Die vier Programme laufen in ihr, also keine eigenen Einträge und Symbole für sie.
rm -f "$STAGE"/usr/share/applications/ai.storyteller.* "$STAGE"/usr/share/metainfo/ai.storyteller.*
find "$STAGE/usr/share/icons" -path '*/apps/ai.storyteller.*' -delete
install -Dm755 "$FEDER" "$STAGE/usr/bin/feder"
install -Dm644 "$HERE/app.feder.Feder.desktop" "$STAGE/usr/share/applications/app.feder.Feder.desktop"
install -Dm644 "$HERE/app.feder.Feder.svg" "$STAGE/usr/share/icons/hicolor/scalable/apps/app.feder.Feder.svg"
install -Dm644 "$HERE/../../feder/assets/feder-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/app.feder.Feder.png"

# Das Wörterbuch einmal, die Programme verweisen darauf.
DICT=/usr/share/feder/woerterbuch
mkdir -p "$STAGE$DICT"
for app in wordcraft gridcraft deckcraft; do
  if [[ -d "$STAGE/usr/share/$app/woerterbuch" ]]; then
    cp -n "$STAGE/usr/share/$app/woerterbuch/"* "$STAGE$DICT/"
    rm -rf "$STAGE/usr/share/$app/woerterbuch"
  fi
done

# Eigene Dateisymbole für Dokumente (packaging/dateisymbole, packaging/feder-dateisymbole.py).
mkdir -p "$STAGE/usr/share/icons/hicolor"
cp -R "$HERE/../dateisymbole/hicolor/." "$STAGE/usr/share/icons/hicolor/"
# Dazu ins GNOME-Thema Adwaita: GTK sucht erst alle Namen im aktiven Thema und nimmt dort das
# allgemeine Symbol (x-office-document), bevor es überhaupt in hicolor nachsieht.
for d in 16x16 scalable; do
  mkdir -p "$STAGE/usr/share/icons/Adwaita/$d/mimetypes"
  cp "$HERE/../dateisymbole/hicolor/$d/mimetypes/"* "$STAGE/usr/share/icons/Adwaita/$d/mimetypes/"
done
mkdir -p "$STAGE/usr/share/mime/packages"
cp "$HERE/feder-dateisymbole.xml" "$STAGE/usr/share/mime/packages/feder-dateisymbole.xml"

# Inhaltsliste für nfpm: Datei für Datei, damit das Paket keine gemeinsamen Ordner wie
# /usr/share/mime besitzt (RPM verweigert sonst die Installation neben dem filesystem-Paket).
CONTENTS="$WORK/contents.yaml"
: >"$CONTENTS"
while IFS= read -r -d '' f; do
  rel="${f#"$STAGE"}"
  mode=0644
  [[ -x "$f" ]] && mode=0755
  printf '  - src: %s\n    dst: %s\n    file_info: { mode: %s }\n' "$f" "$rel" "$mode" >>"$CONTENTS"
done < <(find "$STAGE" -type f -print0 | sort -z)
for app in wordcraft gridcraft deckcraft; do
  printf '  - src: %s\n    dst: /usr/share/%s/woerterbuch\n    type: symlink\n' "$DICT" "$app" >>"$CONTENTS"
done

export VERSION NFPM_ARCH
sed -e "/^contents:/r $CONTENTS" "$HERE/nfpm.yaml" >"$WORK/nfpm.yaml"
BASENAME="feder-office-$VERSION-linux-$ARCH"
for fmt in rpm deb; do
  (cd "$HERE" && "${NFPM:-nfpm}" package -f "$WORK/nfpm.yaml" -p "$fmt" -t "$OUT/$BASENAME.$fmt")
done
echo "fertig: $OUT/$BASENAME.rpm, $OUT/$BASENAME.deb"
