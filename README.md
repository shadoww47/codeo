# Kryptx v1.0
AI terminal for Lua deobfuscation and reverse engineering. Rust app (Android APK + CLI) with a bundled
zero-dependency Python AI engine (`ai/ai_engine.py`, run by an embedded RustPython - nothing to install).

## Use
Open **Files**, attach a file, then type. Everything you type goes to the AI agent (tools: Rust engines,
web search, scripts, restricted Lua hook). Slash commands run the Rust engines instantly:
`/inspect /deobf /decrypt /encrypt /strings /hex /elf /apk /open /save /copy /key /provider /model /install /help`

Supports Lua (source/bytecode, loadstring wrappers, XOR/RC4/Base64, MoonSec/IronBrew/Prometheus fingerprints),
APK/DEX/manifest, native ELF, and any binary (hex, strings, entropy).

## Build
    cargo test --lib
    cargo build --release --bin kryptx                          # desktop CLI
    cargo apk build --release --lib --features embedded-python  # APK (CI does this)

## Git
    git init && git add . && git commit -m "Kryptx v1.0" && git branch -M main
    git remote add origin https://github.com/<you>/kryptx.git && git push -u origin main
