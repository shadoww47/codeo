---
name: apk-reverse
description: Reverse-engineer and triage an Android APK: manifest, permissions, DEX/smali, native libs, embedded Lua/scripts, secrets and malware indicators.
---
# APK reverse engineering

## Workflow
1. `kryptx manifest <apk>` - package, SDK, permissions (risky marked `!`), exported components, debuggable/allowBackup/cleartext flags, URL schemes.
2. `kryptx apk <apk>` - DEX findings, native libs, embedded scripts, signing info.
3. `kryptx dex <apk> --filter <text>` - list classes; narrow with a package or class name; `kryptx dex <apk> --class <Lcom/x/Y;>` for members.
4. `kryptx secrets <apk>` - URLs, keys and tokens from every file inside the archive (tagged with the entry name).
5. `kryptx elf <lib.so>` for each native library (extract with `unzip` first).
6. Embedded Lua/JS/assets: `kryptx inspect` them, then the Lua workflow (`lua-obfuscators` skill).
7. `kryptx full <apk>` writes a complete Markdown report.

## What matters in the manifest
- Dangerous permissions: SMS (`READ_SMS`, `SEND_SMS`, `RECEIVE_SMS`), `READ_CONTACTS`, `RECORD_AUDIO`, `CAMERA`, location (especially background), `SYSTEM_ALERT_WINDOW` (overlay), `BIND_ACCESSIBILITY_SERVICE`, `BIND_DEVICE_ADMIN`, `REQUEST_INSTALL_PACKAGES`, `QUERY_ALL_PACKAGES`, `MANAGE_EXTERNAL_STORAGE`, `RECEIVE_BOOT_COMPLETED`.
- `[exported]` components without a permission are attack surface; exported providers can leak data.
- `debuggable=true` in a release build, `usesCleartextTraffic=true`, `allowBackup` left on.
- Many unrelated permissions for a simple app is a red flag.

## Reading DEX/smali
- Obfuscated names (`a.b.c`, `a/a/a`) mean ProGuard/R8 - concentrate on strings, framework calls and constants.
- Interesting API calls: `DexClassLoader`/`InMemoryDexClassLoader` (dynamic loading), `Runtime.exec`, `ProcessBuilder`, `Cipher.getInstance`, `SecretKeySpec`, `HttpURLConnection`, `WebView.addJavascriptInterface`, `SmsManager`, `getDeviceId`, reflection (`Class.forName`).
- Encrypted strings: a static method taking `String`/`byte[]` and returning `String`, called many times with constants - decode with the same algorithm.
- Native bridge: `System.loadLibrary("x")` + `native` methods; analyse `libx.so` (see `elf-native-crypto`).

## Malware triage checklist
Premium SMS/overlay/accessibility abuse, hidden launcher icon, device-admin, remote config URLs, C2 domains/IPs from `secrets`, dropper behaviour (downloads then installs), anti-analysis (emulator checks, `ptrace`).

## Report
State package/version/SDK, the risky permissions with why, exported components, network endpoints, native libs, suspicious behaviour with the evidence (file or class names), and a clear verdict: benign / suspicious / likely malicious, with confidence and the limits of static analysis.
