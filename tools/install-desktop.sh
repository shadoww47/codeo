#!/usr/bin/env bash
# Installs codeo for the current user (Linux/macOS): the program, and on Linux the icon and an app-menu entry.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p ~/.local/bin
install -m755 "$here/codeo" ~/.local/bin/codeo
ln -sf codeo ~/.local/bin/kx   # short name: type kx in any project folder
if [ "$(uname)" = "Linux" ] && [ -f "$here/codeo.png" ]; then
  mkdir -p ~/.local/share/icons/hicolor/256x256/apps ~/.local/share/applications
  install -m644 "$here/codeo.png" ~/.local/share/icons/hicolor/256x256/apps/codeo.png
  sed "s|^Exec=.*|Exec=$HOME/.local/bin/codeo|" "$here/codeo.desktop" > ~/.local/share/applications/codeo.desktop
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database ~/.local/share/applications >/dev/null 2>&1 || true
fi
echo "Installed to ~/.local/bin/codeo. Open a terminal in any project folder and type: codeo   (or the short name: kx)"
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "Note: add ~/.local/bin to your PATH." ;; esac
