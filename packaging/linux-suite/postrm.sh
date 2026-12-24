#!/bin/sh
# Nach dem Entfernen: den PDF-Eintrag von Feder Leser zurücknehmen (nur beim echten Entfernen,
# nicht beim Aktualisieren) und die Zwischenspeicher auffrischen.
case "$1" in
  0 | remove | purge)
    if [ -f /etc/xdg/mimeapps.list ]; then
      sed -i '/^application\/pdf=ai\.storyteller\.pdfcraft\.desktop;$/d' /etc/xdg/mimeapps.list || true
    fi
    ;;
esac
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
