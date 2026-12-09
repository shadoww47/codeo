#!/data/data/com.termux/files/usr/bin/bash
# Codeo setup for Termux. Run it once (Codeo > Settings > Termux copies the exact command for you).
# It installs python and curl, allows other apps to run commands, checks storage access and downloads
# the small `codeo` helper tool the AI uses for Lua / APK / DEX / ELF analysis.
set -e
REPO="${CODEO_REPO:-shadoww47/codeo}"
SHARED=/sdcard/Download/codeo_out/.run

echo "== Codeo: preparing Termux =="
pkg update -y
pkg install -y python curl

if ! ls /sdcard/Download >/dev/null 2>&1; then
  echo "Termux needs access to shared storage: tap Allow in the dialog that opens."
  termux-setup-storage || true
  for i in 1 2 3 4 5 6 7 8 9 10; do
    sleep 2
    ls /sdcard/Download >/dev/null 2>&1 && break
  done
fi
if ! ls /sdcard/Download >/dev/null 2>&1; then
  echo "! Storage access was not granted. Run termux-setup-storage, allow it, then run this setup command again."
  exit 1
fi

mkdir -p "$HOME/.termux"
touch "$HOME/.termux/termux.properties"
grep -q '^allow-external-apps *= *true' "$HOME/.termux/termux.properties" || echo 'allow-external-apps=true' >> "$HOME/.termux/termux.properties"
termux-reload-settings 2>/dev/null || true

mkdir -p "$HOME/.codeo/bin"
case "$(uname -m)" in
  aarch64|arm64)
    URL="https://github.com/$REPO/releases/latest/download/codeo-termux-aarch64"
    if curl -fL --retry 3 -o "$HOME/.codeo/codeo.new" "$URL"; then
      chmod +x "$HOME/.codeo/codeo.new"
      mv "$HOME/.codeo/codeo.new" "$HOME/.codeo/codeo"
      echo "codeo helper tool installed."
    else
      rm -f "$HOME/.codeo/codeo.new"
      echo "(could not download the helper tool: the AI still works, only its built-in analysis commands are missing. Run this setup again later.)"
    fi
    ;;
  *) echo "(no helper tool for $(uname -m); the AI still works without it)";;
esac

mkdir -p "$SHARED"
date > "$SHARED/ready"
echo
echo "Done. Back in Codeo: Settings > Termux > Test."
