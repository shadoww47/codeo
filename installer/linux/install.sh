#!/usr/bin/env bash
# Installs Kryptx for the current user (no root): ~/.local/bin + app menu entry.
set -e
D="$(cd "$(dirname "$0")" && pwd)"
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
install -m755 "$D/kryptx-gui" "$D/kryptx" ~/.local/bin/
[ -f "$D/kryptx.png" ] && install -m644 "$D/kryptx.png" ~/.local/share/icons/hicolor/256x256/apps/kryptx.png
install -m644 "$D/kryptx.desktop" ~/.local/share/applications/kryptx.desktop
echo "Installed. Start it from your app menu or run: kryptx-gui   (make sure ~/.local/bin is in PATH)"
echo "Remove: rm ~/.local/bin/kryptx ~/.local/bin/kryptx-gui ~/.local/share/applications/kryptx.desktop"
