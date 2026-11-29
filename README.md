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


## v1.1 highlights
- Drawer menu (☰) with pages: Home, Chat, Saved chats, Files, Outputs, Prompts, Tools, Settings, Terms & Privacy, Help, About.
- Auto-fit to status bar, navigation bar and keyboard (toggle in Settings).
- Stop button, saved chats (per-chat AI memory), code blocks with Copy, model picker.
- Update check on launch (repo `reyanshraw/kryptx`): opens the GitHub release page.

### Releasing an update
```
git tag v1.1.0 && git push origin v1.1.0
```
The workflow builds the APK and attaches it to a GitHub Release; installed apps compare the tag with their version.


## v1.2 highlights
- Live streaming replies, automatic retries, optional fallback model, wait-time / reply-length settings.
- Chat bubbles, Markdown rendering, syntax-coloured code blocks, collapsible tool steps.
- Retry / Edit last message, Find in chat, Export chat as Markdown, time + token estimate per reply.
- `/yolo` and `/thinking` modes (both on by default).


## v1.3 highlights
- **Hooked Lua runner** (`/run`, CLI `kryptx run file.lua`): real Lua 5.4 (vendored C source, cargo feature `lua-runner`), sandboxed, time + memory limits, captures every `loadstring` layer and traces URL / API calls - built for MoonSec, IronBrew, Prometheus, Luraph loaders. The AI's `lua_hook` action uses it automatically.
- **Compare page** (`/diff`): line diff of original vs deobfuscated output.
