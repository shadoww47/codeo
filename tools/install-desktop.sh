#!/usr/bin/env bash
# Installs kryptx for the current user (Linux/macOS): the program, and on Linux the icon and an app-menu entry.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p ~/.local/bin
install -m755 "$here/kryptx" ~/.local/bin/kryptx
ln -sf kryptx ~/.local/bin/kx   # short name: type kx in any project folder
if [ "$(uname)" = "Linux" ] && [ -f "$here/kryptx.png" ]; then
  mkdir -p ~/.local/share/icons/hicolor/256x256/apps ~/.local/share/applications
  install -m644 "$here/kryptx.png" ~/.local/share/icons/hicolor/256x256/apps/kryptx.png
  sed "s|^Exec=.*|Exec=$HOME/.local/bin/kryptx|" "$here/kryptx.desktop" > ~/.local/share/applications/kryptx.desktop
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database ~/.local/share/applications >/dev/null 2>&1 || true
fi
echo "Installed to ~/.local/bin/kryptx. Open a terminal in any project folder and type: kryptx   (or the short name: kx)"
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "Note: add ~/.local/bin to your PATH." ;; esac
