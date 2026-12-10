#!/usr/bin/env bash
# Kopiert die gebauten Web-Fassungen der vier Feder-Programme (`trunk build --release`, jeweils
# <app>/dist/web) in die Android-App und schaltet sie in den Host-Modus für Android.
#   web/prepare.sh [Wurzel des Repos]
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="${1:-$here/../../..}"
dst="$here/../app/src/main/assets"
rm -rf "$dst"
mkdir -p "$dst"
cp -r "$here/start" "$dst/start"
cp "$here/feder-android.js" "$dst/feder-android.js"
cp "$here/feder-schreiben.js" "$dst/feder-schreiben.js"
cp "$here/feder-tabelle.js" "$dst/feder-tabelle.js"
for pair in wordcraft:text gridcraft:tabelle deckcraft:folie pdfcraft:leser; do
  app="${pair%%:*}"; folder="${pair##*:}"
  src="$root/$app/dist/web"
  if [ ! -f "$src/index.html" ]; then
    echo "Fehlt: $src (erst trunk build --release in $app/apps/$app-web)" >&2
    exit 1
  fi
  mkdir -p "$dst/$folder"
  cp -r "$src"/. "$dst/$folder"/
  rm -f "$dst/$folder/.trunk-lock"
  python3 - "$dst/$folder/index.html" "$folder" <<'PY'
import re, sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
s, n = re.subn(r'<canvas id="([^"]+)"([^>]*)></canvas>',
               r'<canvas id="\1"\2 data-host="page"></canvas>\n  <script src="../feder-android.js"></script>', s, count=1)
if n != 1:
    sys.exit(f"{p}: <canvas> nicht gefunden")
if sys.argv[2] == "tabelle":
    # Feder Tabelle: das Eingabefeld unten (ein echtes Android-Feld).
    s = s.replace('<script src="../feder-android.js"></script>', '<script src="../feder-android.js"></script>\n  <script src="../feder-tabelle.js"></script>', 1)
if sys.argv[2] == "text":
    # Feder Text: der Schreibmodus (eigene Eingabefelder über dem Dokument).
    s = s.replace('<script src="../feder-android.js"></script>', '<script src="../feder-android.js"></script>\n  <script src="../feder-schreiben.js"></script>', 1)
s = s.replace('<html lang="en">', '<html lang="de">')
s = re.sub(r'Loading \w+&hellip;', 'Wird geladen&hellip;', s)
open(p, "w", encoding="utf-8").write(s)
PY
  echo "$app -> assets/$folder"
done
