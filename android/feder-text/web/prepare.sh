#!/usr/bin/env bash
# Kopiert die gebaute Web-Fassung von Feder Text (wordcraft/dist/web, `trunk build --release`)
# in die Android-App und schaltet sie in den Host-Modus für Android.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
src="${1:-$here/../../../wordcraft/dist/web}"
dst="$here/../app/src/main/assets/web"
rm -rf "$dst"
mkdir -p "$dst"
cp -r "$src"/. "$dst"/
cp "$here/feder-android.js" "$dst/feder-android.js"
python3 - "$dst/index.html" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
def swap(old, new):
    global s
    if old not in s:
        sys.exit(f"index.html: '{old}' nicht gefunden")
    s = s.replace(old, new, 1)
swap('<html lang="en">', '<html lang="de">')
swap('<canvas id="wordcraft_canvas"></canvas>',
     '<canvas id="wordcraft_canvas" data-host="page"></canvas>\n  <script src="feder-android.js"></script>')
s = s.replace("Loading WordCraft&hellip;", "Feder Text wird geladen&hellip;")
s = s.replace("<title>WordCraft</title>", "<title>Feder Text</title>")
open(p, "w", encoding="utf-8").write(s)
PY
echo "Web-Fassung nach $dst kopiert."
