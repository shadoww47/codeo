#!/usr/bin/env bash
# Creates ONE permanent signing key for Kryptx and prints the two values to paste into GitHub Secrets.
# Needs Java's keytool (Termux: `pkg install openjdk-17`; Windows: Git Bash + any JDK; Linux/macOS: any JDK).
# Run it once. Keep kryptx-release.keystore and the password somewhere safe: if you lose them you can never update installed copies again.
set -euo pipefail
command -v keytool >/dev/null || { echo "keytool not found - install a JDK first"; exit 1; }
PASS="$(head -c 24 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 24)"
OUT="kryptx-release.keystore"
[ -e "$OUT" ] && { echo "$OUT already exists - refusing to overwrite it"; exit 1; }
keytool -genkeypair -keystore "$OUT" -alias kryptx -keyalg RSA -keysize 2048 -validity 36500 \
  -storepass "$PASS" -keypass "$PASS" -dname "CN=Kryptx, OU=Kryptx, O=Kryptx, C=IN" >/dev/null
echo
echo "1) GitHub repo > Settings > Secrets and variables > Actions > New repository secret"
echo
echo "Name : KRYPTX_KEYSTORE_PASSWORD"
echo "Value: $PASS"
echo
echo "Name : KRYPTX_KEYSTORE_B64"
echo "Value (one long line):"
base64 < "$OUT" | tr -d '\n'
echo
echo
echo "2) Keep $OUT and the password in a safe place (password manager). Never commit them."
