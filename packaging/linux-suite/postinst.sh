#!/bin/sh
# Nach der Installation: Feder systemweit als Standardprogramm für PDFs und die Word-, Excel- und
# PowerPoint-Formate eintragen (/etc/xdg/mimeapps.list), wie es auch der Windows-Installer tut, und
# die Zwischenspeicher für Desktop, MIME und Symbole auffrischen. Eine eigene Wahl in
# ~/.config/mimeapps.list hat weiterhin Vorrang.
office=application/vnd.openxmlformats-officedocument
list=/etc/xdg/mimeapps.list
mkdir -p /etc/xdg
[ -f "$list" ] || : >"$list"
grep -q '^\[Default Applications\]' "$list" || printf '[Default Applications]\n' >>"$list"
for type in application/pdf \
  $office.wordprocessingml.document $office.wordprocessingml.template application/msword \
  $office.spreadsheetml.sheet application/vnd.ms-excel application/vnd.ms-excel.sheet.macroEnabled.12 \
  $office.presentationml.presentation $office.presentationml.slideshow; do
  # Den eigenen Eintrag (auch den früherer Pakete) ersetzen, einen fremden stehen lassen.
  sed -i "\\|^$type=ai\\.storyteller\\.[a-z]*\\.desktop;*\$|d; \\|^$type=app\\.feder\\.Feder\\.desktop;*\$|d" "$list" || true
  grep -q "^$type=" "$list" || sed -i "/^\\[Default Applications\\]/a $type=app.feder.Feder.desktop;" "$list" || true
done
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database /usr/share/mime || true
fi
for theme in hicolor Adwaita; do
  [ -f "/usr/share/icons/$theme/index.theme" ] || continue
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "/usr/share/icons/$theme" || true
  elif command -v gtk4-update-icon-cache >/dev/null 2>&1; then
    gtk4-update-icon-cache -q -t -f "/usr/share/icons/$theme" || true
  fi
done
exit 0
