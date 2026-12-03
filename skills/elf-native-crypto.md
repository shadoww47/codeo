---
name: elf-native-crypto
description: Analyse native ELF (.so) libraries and identify/recover simple crypto (XOR, RC4, base64, AES/ChaCha markers) in strings and code.
---
# ELF, JNI and crypto triage

## ELF triage
1. `kryptx elf <f.so>` - arch, hardening (NX, PIE, RELRO, stack canary), exported/imported symbols, JNI functions (`Java_com_pkg_Class_method`), `JNI_OnLoad`.
2. `kryptx strings <f> --min 6` and `kryptx secrets <f>` - URLs, keys, format strings, error messages.
3. `kryptx hex <f> --offset N --len 256` - inspect a region. Offsets in the report are file offsets.
4. `kryptx patch <f> --offset N --bytes "..."` only on a copy, and say what you changed.

Reading the report:
- `JNI_OnLoad` + `RegisterNatives` = methods are registered dynamically; the names will not appear as `Java_*` exports.
- Imports like `dlopen`, `ptrace`, `fork`, `prctl`, `/proc/self/maps`, `inotify` suggest anti-debug / anti-tamper.
- `libcrypto`/`mbedtls`/`openssl` imports mean standard crypto; custom loops over a byte array with `^` mean XOR-style obfuscation.
- Packed ELF: very few imports, large high-entropy `.data`, section headers stripped, `UPX!` marker.

## Identifying crypto in data
- **Base64**: only `A-Za-z0-9+/=`, length multiple of 4. Decode first; then inspect the result.
- **Hex**: even length, `0-9a-f`. Decode, then look for text.
- **XOR (single byte)**: the output of the right key is printable text. `kryptx lstrings` brute-forces it for Lua; for raw files use `decrypt <f> --method xor --key 0xNN`.
- **Repeating-key XOR**: `decrypt --auto` tries short keys; otherwise find the key length by repeating patterns of known plaintext (e.g. `http`, `{"`, `PK`, `\x7fELF`).
- **RC4**: no constants; a 256-byte state array initialised `S[i]=i`, swap loop. Needs the key: look for nearby strings.
- **AES**: S-box starts `63 7c 77 7b f2 6b 6f c5`; round constants `01 02 04 08 10 20 40 80 1b 36`. Block size 16; key 16/24/32 bytes next to the S-box or derived from a string.
- **ChaCha/Salsa**: constant `expand 32-byte k`.
- **MD5/SHA**: init constants `67452301 efcdab89` (MD5), `6a09e667 bb67ae85` (SHA-256).

## Rules
- Never claim a key is correct without decrypting a known-format result (readable text, valid zip/Lua header).
- Explain uncertainty. Native code you cannot execute is analysed statically only; say so.
- Write outputs to files and report their names.
