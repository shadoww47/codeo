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


## v1.4 highlights
- **Auto-try**: network/API errors, empty or cut-off replies, silent connection drops, the step limit and app-closed-mid-run are retried / continued automatically (Settings > Auto-try).
- **Usage page**: estimated tokens, requests, time and cost; daily / monthly / per-chat limits (warn at 80%, stop at 100%); meter in the Chat header.
- **Termux-style copy & paste**: line-range select mode, Copy last, extra keys row (/ - _ | ~ .), command history (Prev / Next), Paste everywhere.


## v1.5 highlights
- **Multi-file chats**: `+` on any file, *Attach whole folder*, `/attach`, `/detach`; the AI sees every attached file.
- **Search across files** (`/search`, `kryptx search`): text or `--hex` bytes through folders and inside APK/ZIP entries.
- **Reports** (`/report [--run]`, `kryptx report`): one Markdown file per attached file (hashes, analysis, recovered source, strings).
- **Export**: *Zip all outputs*, *Copy to Download*, `/bundle`; **Share** text of answers, selections and text outputs through the Android share sheet.

## v1.5.1 highlights
- **Black & Red outline theme** (new default): pure black background, red outlines on cards, buttons and bubbles. Switch in Settings > Text size & theme.
- **Termux-style key rows**: ESC (clear input / leave select), TAB (completes /commands), sticky CTRL + C/V/A/L/Z, arrows, HOME/END, and a symbols row `: = " ' ( ) { } [ ] < > $ & * #`.
- New **apinex** provider preset (OpenAI-compatible endpoint, editable in Settings > AI).

## Website (GitHub Pages)
`site/` is a static website: **TypeScript** UI plus a dependency-free **Rust → WebAssembly** decoder (Base64, hex, Lua escapes, XOR, ROT13, plus a QR code generator).
- Test the Rust part: `cargo test --manifest-path site/wasm/Cargo.toml`
- Build locally: `cd site && npm install && npm run all` (needs the `wasm32-unknown-unknown` target), output in `site/dist/`
- Deploy: in the GitHub repo go to Settings > Pages > Source = **GitHub Actions**, then push to `main`. The `Website` workflow builds and publishes it.

## v1.5.2
- Black & Red theme: thinner, darker outlines; only buttons, inputs and cards are outlined (separators almost invisible); no hover growth, so outlines are never cut off.
- Website: softer outlines, same fix.
