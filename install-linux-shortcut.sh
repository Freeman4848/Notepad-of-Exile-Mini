#!/usr/bin/env bash
set -euo pipefail

app="${1:-./Notepad-of-Exile-Mini-Linux-x86_64.AppImage}"
app="$(readlink -f "$app")"
test -f "$app" || {
  echo "AppImage not found: $app" >&2
  exit 1
}

tmp="$(mktemp -d)"
trap 'find "$tmp" -depth -delete' EXIT

(
  cd "$tmp"
  "$app" --appimage-extract >/dev/null
)

mkdir -p "$HOME/.local/share/applications"
mkdir -p "$HOME/.local/share/icons/hicolor/scalable/apps"

sed "s|^Exec=.*|Exec=$app|" \
  "$tmp/squashfs-root/usr/share/applications/noe-mini.desktop" \
  >"$HOME/.local/share/applications/noe-mini.desktop"

install -m 644 \
  "$tmp/squashfs-root/usr/share/icons/hicolor/scalable/apps/noe-mini.svg" \
  "$HOME/.local/share/icons/hicolor/scalable/apps/noe-mini.svg"

update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

desktop="$(xdg-user-dir DESKTOP 2>/dev/null || true)"
if test -d "$desktop"; then
  install -m 755 \
    "$HOME/.local/share/applications/noe-mini.desktop" \
    "$desktop/Notepad of Exile Mini.desktop"
  gio set "$desktop/Notepad of Exile Mini.desktop" \
    metadata::trusted true 2>/dev/null || true
fi

echo "Installed: application menu and desktop shortcut"
