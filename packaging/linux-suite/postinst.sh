#!/bin/sh
# Nach der Installation: Desktop-, MIME- und Symbol-Zwischenspeicher auffrischen und Feder Leser
# systemweit als Standardprogramm für PDFs eintragen (/etc/xdg/mimeapps.list). Eine eigene Wahl
# in ~/.config/mimeapps.list hat weiterhin Vorrang.
if [ -f /usr/share/applications/ai.storyteller.pdfcraft.desktop ]; then
  list=/etc/xdg/mimeapps.list
  mkdir -p /etc/xdg
  if [ -f "$list" ] && grep -q '^application/pdf=' "$list"; then
    sed -i 's|^application/pdf=.*|application/pdf=ai.storyteller.pdfcraft.desktop;|' "$list" || true
  elif [ -f "$list" ] && grep -q '^\[Default Applications\]' "$list"; then
    sed -i '/^\[Default Applications\]/a application/pdf=ai.storyteller.pdfcraft.desktop;' "$list" || true
  else
    printf '[Default Applications]\napplication/pdf=ai.storyteller.pdfcraft.desktop;\n' >>"$list"
  fi
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database /usr/share/mime || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
exit 0
