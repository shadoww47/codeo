# Kryptx
**Codeo** (formerly Kryptx): an AI coding assistant for phone and PC - chat, a coding agent for any language, a terminal and build tools. Rust engine, Kotlin Android app, React + Tauri desktop app.
One AI agent engine (`ai/ai_engine.py`), two front ends:

- **PC (Windows, Linux, macOS)**: a Claude Code-style chat in your terminal. Run `kryptx` in a project folder.
- **Android app (APK)**: the same agent, with its scripts and shell commands running inside **Termux**.

## PC: `kryptx`
Type `kryptx` in any folder (or double-click `kryptx.exe`): that folder is the project. Everything you type goes to the
AI agent, which reads, writes and runs commands **inside the project folder** without asking (commands that reach
outside it are refused; `/yolo` lifts that). Type `/` for the command menu (arrows + Enter/Tab).

    /help /model /models /provider /key /dir /files /open /new /resume /clear /yolo /thinking /status
    /inspect /deobf /strings /apk /elf /secrets /full /export /exit

Esc stops the agent, Up/Down is history, a trailing `\` + Enter (or Alt+Enter) adds a new line, Ctrl+C twice quits.
Chats are saved and continue with `/resume` (or `kryptx chat --resume`). Settings and chats live in `~/.kryptx`
(Windows: `%APPDATA%\Kryptx`). Model and key profiles: `/models example` writes a template JSON, `/models import <file>` loads it.
`kryptx ai "question"` asks once without the interactive screen; the other subcommands (`inspect`, `deobf`, ...) still work.

## Android: Termux
The app runs the AI engine, the scripts it writes and its shell commands in Termux (real python3 and a real shell).
Settings > Termux has the 3 one-time steps: install Termux, paste one setup command, allow "Run commands in Termux environment", then Test.
The Rust analysis tools in the app (inspect, deobf, strings, APK, ELF) work without Termux.

## Build
    cargo test --lib
    cargo build --release --features embedded-python,lua-runner --bin kryptx   # PC chat (CI does this per OS)
    gradle -p android assembleRelease                                          # Android app (CI does this)

## Git
    git init && git add . && git commit -m "Kryptx v1.0" && git branch -M main
    git remote add origin https://github.com/<you>/kryptx.git && git push -u origin main


## v1.1 highlights
- Drawer menu (☰) with pages: Home, Chat, Saved chats, Files, Outputs, Prompts, Tools, Settings, Terms & Privacy, Help, About.
- Auto-fit to status bar, navigation bar and keyboard (toggle in Settings).
- Stop button, saved chats (per-chat AI memory), code blocks with Copy, model picker.
- Update check on launch (repo `shadoww47/kryptx`): opens the GitHub release page.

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


## v1.5.2
- Black & Red theme: thinner, darker outlines; only buttons, inputs and cards are outlined (separators almost invisible); no hover growth, so outlines are never cut off.

## v1.7.0 highlights
**Lua (v1.6)**
- Real token-based **Lua beautifier and minifier** (`/beautify`, `/minify`, `kryptx beautify|minify`); formatting never changes the code.
- `deobf` now **auto-runs the hooked Lua runner** when the script still loads code at runtime and continues from the deepest captured layer.
- **Hex patcher** (`/patch <offset> <hex>`, `kryptx patch`) and **DEX class browser** (`/dex [filter]`, `kryptx dex file.apk`).
- Tools page: attached-file buttons (Beautify, Minify, Hex, DEX classes, Strings, Search).

**AI shell (Termux-style)**
- With YOLO on, the agent can run **shell commands** in its sandbox folder (`sh` action, time-limited, dangerous commands blocked), **download binary files**, **unzip**, and **install pure-Python packages from PyPI** into `pkgs/`.
- Files the AI creates (decrypted scripts, reports) are **saved to `Download/kryptx_out`** automatically (Settings > Behaviour toggle) or on request (`export` action).
- Android cannot execute downloaded native programs from app storage, so native packages are not supported.

**Android (v1.7)**
- **App lock (PIN, 4-8 digits)** with lock-out after repeated mistakes; re-locks after 45 s away.
- **Notifications** when the AI finishes while the app is in the background.
- **Backup / restore** of chats, usage and settings (API key and PIN excluded unless you opt in).
- **Light theme** and six **accent colours**; Black & Red remains the default.
- Top-bar fix for notch / punch-hole devices, manual top/bottom adjust sliders, stronger clipboard (retry + in-app fallback).
- **Select & copy sheet**: long-press any message > Select text... for real character selection (drag, double-tap word, triple-tap line) with COPY / ALL / SHARE. Terms and Help pages have the same button.
- Termux-style key rows: ESC, TAB, CTRL combos, arrows, symbols.

## v1.7.1
- DEX method viewer: `/smali <class>` or `kryptx dex app.apk --class Name` lists fields and methods with readable signatures (full smali instructions are not included).
- Pinch with two fingers on the Chat page to change the text size.

## v1.7.2
- **Compact input area**: chips and Termux keys are now single swipeable rows (the old layout filled half the screen); a `⌨ hide/keys` button hides the key rows.
- **Clipboard**: paste goes in at the cursor (replacing a selection); long-press menu in every text box has Paste / Cut / Copy / Select all / Clear; Settings > **Test clipboard** shows step by step what works on your phone.
- **Termux**: `/termux` opens Termux and copies the command to reach `Download/kryptx_out`; **To Termux** button on each file in Outputs sends text files straight into Termux. Run `termux-setup-storage` once in Termux.
- **Select**: new `Select text` button in the chat toolbar for the last reply.

## v1.7.3
- Build fixes (missing import in the Select sheet, f32 literal warnings, backup path matching).

## v1.7.4
- Status bar overlap: top inset now always reserves at least the system status-bar height (even before Android delivers insets), minimum 24 dp, fallback 44 dp. If your phone still differs: Settings → adjust top (or `/safe 56 16`).

## v1.7.5
- Insets now also come from the NativeActivity content rectangle (no JNI), so the status bar and keyboard are respected even where the JNI lookup returns nothing (fixes header crossing status icons and the input box hiding behind the keyboard).
- PIN screen: dots are drawn (no more □ boxes), Delete key is a text label.

## v1.7.6
- New `devsh` module: shell fallbacks (`am`, `monkey`, `cmd notification`, `dumpsys`) used when JNI fails for share, open app, send-to-Termux, notifications and status-bar height.
- `/device` (phone info + insets + clipboard diagnostic) and `/trun <cmd>` (run a command inside Termux via RUN_COMMAND; needs `allow-external-apps=true` in `~/.termux/termux.properties`).
- New icon (black rounded square, thin red outline, red brackets, white bars) for the launcher, website favicon and in-app logo (drawn, home + lock screen).
- Outline UI: thinner (0.8 px) and darker, now on every dark theme and all controls; extra accents Crimson, Blood, Ember.

## v1.7.7
- Old "top adjust" / bottom adjust values are reset once (they doubled the gap under the status bar now that detection works). Settings shows the sliders; Home shows the live inset values.
- "+" on New chat is plain ASCII (no missing-glyph box), "Open usage" has normal height, Home has bottom padding.

## v1.7.8
- Auto update: checks GitHub at start and every 6 h while the app runs, and posts a notification once per new version (Android cannot install silently; tap Update in Settings to download). A true background check while the app is closed is not possible without a background service.
- Auto fix: `Config::sanitize` repairs impossible values on load; Settings > "Fix everything" and `/fix` repair settings/folders/auto-fit, check insets, key, engine, permissions and update; the status-bar inset is capped at 80 pt.
- AI agent asks the model to resend malformed JSON actions (2 tries) and gives clearer error hints.

## v1.7.9
- Top inset is clamped to 1.0–1.25x the system `status_bar_height` (fixes the ~100 px empty gap under the status bar); Home shows raw inset numbers (`jni / rect / status`) for diagnosis.
- App integrity: Settings > Privacy & safety > "Verify this app" (signer SHA-256, APK SHA-256, installer), signer pinning on first run with a warning banner if the key changes, debug-build warning, optional screenshot blocking (best effort), Safe mode button.
- Play Protect "App scan recommended" is normal for a new sideloaded APK; tap Scan app once. It can't be bypassed from inside the app.


## v1.8.0
- **New analysis tools** (also `/secrets /manifest /lstrings /full` and Tools page buttons; the AI can call them too):
  `secrets` (URLs, IPs, API keys, JWTs, hashes, base64 blobs, also inside APK/ZIP), `manifest` (decoded AndroidManifest: permissions with risky ones marked, exported components, debuggable/backup/cleartext flags), `lstrings` (hidden Lua strings: escapes, base64/hex, `string.char`, byte tables, single-byte XOR -> `.strings.txt` + annotated copy), `full` (inspect + deobf + manifest + hidden strings + secrets -> `.full.md`).
- **Code viewer** (`/view <file>`, Files > More > View): Lua and smali syntax colours, hex dump for binary files, find, go to line, paging.
- **Files page**: per-file More menu (view, copy path, copy to Termux home, delete with confirmation).
- **Notes**: per-chat notes (`/notes`, `/note text`); the AI saves findings with a `note` action and reads them on every turn.
- **AI action log**: every tool call is logged (`/audit`, Settings > View AI action log).
- **Termux**: script runner page (saved commands, one-tap run via RUN_COMMAND), pull files from Termux through `/sdcard/Kryptx/inbox` (`/inbox`).
- **Presets**: one-tap agent tasks on Home.
- Unit tests for the new std-only modules (`secrets`, `manifest`, `lua_strings`, `syntax`); the Android/egui code is compiled only by CI.

## v1.8.1
- **In-app update**: Home/Settings "Update now" downloads the release APK with a progress bar, verifies it (size, SHA-256 published by GitHub, and that it is signed with the same key as the installed app), then opens Android's installer. Tap *Update*: the old version is replaced in place and your data is kept. Android never allows a silent install.
- **Permission**: "Update now" checks the *install unknown apps* permission and opens that Android screen if it is off (manifest now declares `REQUEST_INSTALL_PACKAGES`).
- **Cleanup**: after the first launch of a new version the downloaded APKs (private copy, `Download/Kryptx`, old `Kryptx-*.apk` in Download) are deleted.
- Optional setting "Download updates automatically": downloads in the background and notifies; you still tap Install.
- Installer route: MediaStore (Android 10+, no extra permission) with an `am start` fallback for older versions.

## v1.9.0
- **AI skills** (Claude-style `SKILL.md`): built-in `lua-obfuscators`, `elf-native-crypto`, `apk-reverse`; import from a GitHub/raw URL, create/edit in-app, enable/disable, pin (always in the prompt). The AI sees each skill's name and description and loads the right one with a `skill` action. Page: Skills (`/skills`, `/skill <name>` pins).
- **Macros**: your own slash commands (Skills > Macros): `/macro name` or `/name`; lines starting with `/` run as commands, the rest becomes one AI prompt.
- **Plan mode** (`/plan`, chip "Plan: on"): the AI writes a plan first; Approve / Reject appears above the input before any tool runs.
- **Chat**: quick-reply chips (Continue, Explain more, Shorter, Save file), "Latest" jump chip, message menu "Edit and resend" / "Resend", per-message tokens with running chat total.
- Unit tests for `skills` (6) plus an end-to-end test of the agent's skill/plan/note logic with a fake model.

## v1.9.5
- **Lua clean-up** (`kryptx clean`, `/clean`): constant folding, dead `if false` removal, junk-local renaming; also part of `full`.
- **Attachment chips** with an x on every attached file, image attach (png/jpg/webp up to 4 MB, sent as vision parts, never stored in the chat file), `/shot` for the newest screenshot.
- **Projects**: group files and chats, add standing instructions that go with every AI request.
- **Export HTML** (`/html`, Outputs > Export HTML); print to PDF from a browser.
- **Local / offline**: ollama, lmstudio, llamacpp presets (no key), and an Offline mode that runs the built-in pipeline instead of calling an AI.
- Not included: biometric unlock. Android's fingerprint prompt needs Java callbacks, and this app is Rust only.

## v1.9.6 - tidy-up
- Side menu grouped into Work / Analyze / AI / App (collapsible).
- Chat bar reduced to a `⋯ Menu` (Analyze, Reply, Chat, Attach, modes) plus Plan, Retry and Latest.
- Home simplified: four actions, one status card, recent files; presets and diagnostics are collapsed.
- Settings and Tools split into collapsible sections; Files and Outputs use one `⋯` menu per file.
- Lock screen: round keys, keyboard digits, attempt counter, "Forgot PIN?" help.

## v1.9.7
- Crash-safe saving (write to temp, then rename) for settings, chats and projects.
- Files page caches directory listings (no disk read every frame).
- Lua clean-up also converts hex literals, drops `while false` loops and empty `do end`.
- Code blocks in chat get a Save button (writes a file to the output folder, copies its path).
- Compact mode (Settings > Text size & theme); first-run guide card on Home.

## v1.9.8 - Windows desktop app
- `kryptx-gui.exe`: the same UI as the Android app (chat, files, projects, skills, tools, settings) in a native window. Data lives in `%APPDATA%\Kryptx`.
- Release assets: `Kryptx-vX-windows-setup.exe` (installer, optional PATH entry for the `kryptx` CLI), `Kryptx-vX-windows-portable.zip`, `SHA256SUMS-windows.txt`.
- Build locally: `cargo build --release --features desktop,embedded-python,lua-runner --bin kryptx-gui --bin kryptx`.
- Not on desktop: APK signature checks, in-app APK install, Termux integration, notifications, status-bar insets. The installer is unsigned, so Windows SmartScreen may warn ("More info" > "Run anyway").

## v1.9.9
- Build fix: register the `syntax` module (the code viewer import failed in CI).

## v1.9.10 (the "1.9.9.1" release)
- **Kryo**, an original anime-style voice assistant: drawn avatar with mood and Jarvis-style ring, a full Kryo page, small face next to replies, cute tone in replies (can be switched off).
- **Voice orders**: say or type "hey Kryo, open files / new chat / analyze this file / clean up this script / attach my screenshot / be quiet". Anything else goes to the AI.
- **Speech**: Android reads replies aloud with the phone's TTS (pitch raised). The Windows app also listens through Windows speech recognition. Android cannot listen from a Rust-only app.
- **Workspace fallback**: if the private sandbox is denied, the AI switches to `Kryptx_out/work` by itself; Settings has an Access check (read / write / scripts / shell) and a workspace mode.
- **Battery**: no continuous spinners, idle wake-up every 5 s (20 s in Battery saver), streaming repaints limited to ~12 per second.
- **Chat redesign**: bubbles, plain AI replies with actions (Copy / Retry / Select / Share / Save), tool steps as expandable cards, file cards for created files, pill input with Stop, welcome screen with suggestions, chat title and workspace badge.
- Cargo only allows three-part versions, so "1.9.9.1" ships as 1.9.10 (the update check compares numbers, so a four-part tag would look older than 1.9.10).

## v1.9.11
- **Models & keys file**: put several providers, API keys and model lists in one JSON file (`examples/kryptx_models.example.json`), then Settings > Models & keys > Import (or `/models import <path>`). Tap a model to make it active. Keys can be written directly, as `"$ENV_NAME"` or as `"file:key.txt"`. Kryptx keeps a private copy, so the imported file can be deleted. "Save example file" writes the template to Kryptx_out.
- **Claude-style chat**: new Warm light / Warm dark themes, flat soft user bubble, AI replies as plain text with a spark icon, centered reading column on wide screens, large multi-line composer with the model name (Enter sends on desktop, Shift+Enter = new line; on Android use the send button), time-of-day greeting with your name.
- **One animation**: the thinking spark while a job runs. The other motion was removed.

## v1.9.12
- Build fix: streaming-repaint throttle used a mutable closure where `Fn` is required (now a Mutex).
- The website (`site/` and the Pages workflow) was removed from the source.

## v1.9.13
- GitHub repo is now `shadoww47/kryptx` (update check, installer, README); old saved setting is migrated.
- Fix: the Warm light / Warm dark themes were reset to Black & Red at startup by the settings check.

## v1.9.14
- Build fix: the CLI-only build (no Android, no GUI) no longer references the Android helper module in `chats.rs`.

## v1.9.15 - permanent signing key (fixes "signed with a different key")
Until now every GitHub build created a brand-new temporary key, so Android refused to install a new APK over an old one. Builds now use one permanent key from repository secrets.

One-time setup (about 3 minutes):
1. On a computer, or in Termux (`pkg install openjdk-17`), run `bash tools/make-keystore.sh`.
2. In the repo go to Settings > Secrets and variables > Actions and add `KRYPTX_KEYSTORE_PASSWORD` and `KRYPTX_KEYSTORE_B64` with the values it prints.
3. Keep `kryptx-release.keystore` and the password safe (a password manager). Never commit them. If they are lost, installed copies can never be updated again.
4. Push a new tag. The build summary shows the signer SHA-256; it must match Settings > Privacy & safety > Verify this app.

Moving from an older install: Android cannot switch signing keys in place. Export a backup (Settings > Backup), uninstall the old Kryptx once, install the new APK, restore. From then on in-app updates work.

## v1.9.16
Windows/desktop build fix: RustPython `threading` no longer enabled off-Android (its sqlite module failed to compile).

## v1.9.17
- Chat: the old start-up text (version, "AI terminal...", mode line) no longer shows under the greeting.
- Chat: the Menu and + pop-ups use tighter rows, so they fit on screen instead of running under the gesture bar.

## v1.9.18
Removed the Kryo voice assistant completely: Kryo page, avatar, text-to-speech, spoken orders, /kryo /speak /hush commands, persona setting and the voice module. Old settings files still load.

## v1.9.19 - why "updated" but the version did not change
Two likely causes, both now handled:
- (Correction in v1.9.21: cargo-apk already derives versionCode/versionName from the Cargo version and refuses them in Cargo.toml, so there is nothing to set.)
- The new APK is signed with a different key than the installed app, so Android silently keeps the old one. The build uses the permanent key (v1.9.15).
The app also now reads the version out of the downloaded APK (refuses it if not newer) and, on next start, says plainly whether the update really installed or why not.

## v1.9.20 - Linux and macOS desktop builds
Same app as Android and Windows. Tag a release and CI attaches `Kryptx-vX-linux-x86_64.tar.gz` (run `./install.sh` inside: installs to ~/.local/bin and adds an app-menu entry) and `Kryptx-vX-macos-arm64.tar.gz`. Build locally on any OS: `cargo build --release --features desktop,embedded-python,lua-runner --bin kryptx-gui --bin kryptx` (Linux needs libxkbcommon, wayland, X11 and GL dev packages). Not code-signed: macOS needs right-click > Open the first time.

## v1.9.21
CI fixes: removed the versionName/versionCode step (cargo-apk rejects it: "version_name should not be set in TOML"); Windows checksum step no longer writes into the folder it is reading.

## v1.9.22 - Termux for Android, terminal chat for PC
- **PC builds are now a terminal chat** (like Claude Code): prompt line with a live `/` command menu, streamed agent steps, project folder as working directory, auto-run inside it, saved chats + `/resume`, model/key profiles. The desktop window (`kryptx-gui`) and its egui code are gone. The Windows installer now installs `kryptx.exe`, adds it to PATH and creates a Start-menu entry; Linux/macOS get a `.tar.gz` with `install.sh`.
- **Android runs everything in Termux**: the APK no longer embeds Python. The engine is started in Termux through RUN_COMMAND; output comes back through a shared folder (`Download/kryptx_out/.run`). The per-run script deletes itself at once because it carries the API key.
- New `tools/termux-setup.sh` (installs python/curl, enables `allow-external-apps`, checks storage, downloads the `kryptx` helper for the AI's analysis tools). CI publishes it as `kryptx-termux-aarch64` (that job is allowed to fail without blocking the APK).
- The APK is built with `--features app`; the plain CLI/chat (also inside Termux) is built without it.

## v1.9.23 - icon, skills, plugins, MCP, hooks, memory, custom commands (PC chat)
- **Icon**: `kryptx.exe` and the Windows installer carry the { ||| } logo; the Linux/macOS tar.gz has `kryptx.png`, a `kryptx.desktop` entry and an `install.sh` that adds the app-menu entry.
- **Skills** (`/skills`): `SKILL.md` folders and plain `.md` files both work, from `~/.kryptx/skills`, plugins and `<project>/.kryptx/skills`. `/skills install <github/raw url | file | folder>`, `/skills remove <name>`.
- **Plugins** (`/plugin install <user/repo | url | .zip | folder>`): a folder with `plugin.json` plus any of `skills/`, `commands/`, `hooks.json`, `tools/*.py`, `mcp.json`. Kryptx shows what it contains and asks before installing. `/plugin list|info|remove`.
- **MCP servers** (`/mcp add <name> <command> [args]`, `/mcp tools`, `/mcp remove`): stdio servers in `~/.kryptx/mcp.json` (same `mcpServers` format as other tools); the agent sees their tools and calls them. `kryptx mcp list|tools|call` also works from a normal shell.
- **Hooks** (`/hooks`, `/hooks example`): `PreToolUse` (exit code 2 blocks the tool), `PostToolUse`, `UserPromptSubmit`, `Stop` in `~/.kryptx/settings.json`, plugins, or the project's `.kryptx/settings.json`.
- **Memory**: `KRYPTX.md` in `~/.kryptx` and in the project root is read at the start of every turn. `/init` has the agent write the project one; `/memory` shows both.
- **Custom commands**: `~/.kryptx/commands/<name>.md` (or plugin / `<project>/.kryptx/commands`) becomes `/name`; `$ARGUMENTS` and `$1`..`$9` are filled in; they show in the "/" menu.
- **Trust**: hooks and MCP servers defined inside a project (it might be a cloned repo) stay off until you type `/trust` in that folder. Plugins you install yourself are trusted.

## v1.9.24 - Claude Code style: no slash commands (PC chat)
- **Just talk to it.** There is no "/" menu any more. Say "install this plugin: user/repo", "add an MCP server for the filesystem", "remember that we use tabs", "create a KRYPTX.md" and the agent does it (it asks you first). Your custom command files are offered to the agent as skills; typing `/name` still runs one if you like.
- **Asks permission per action** (default): every command, file write, install, download, plugin/MCP call and setup change shows `Allow Kryptx to …?  [y] yes  [a] yes, don't ask again for this tool  [n] no (Esc)`. Reading, searching and the built-in analysis tools run without asking. Shift+Tab cycles *ask → auto-run inside this folder → YOLO*.
- **Settings screen**: Ctrl+K (or F2, or `?` on an empty line): model, provider and API key, model profiles, permissions, thinking lines, project folder, chats (new, continue, export), skills, plugins, MCP servers, hooks and memory (incl. trust), file tools, status. Arrow keys and Enter only.
- **Look**: boxed prompt with a status line (mode, model), steps as `● tool(args)` with `⎿` results.
- **`kx`**: short command for the same program (Linux/macOS `install.sh` links it; Windows installer and portable zip include `kx.cmd`).

## v1.9.25 - welcome screen (PC chat)
First start (or while no API key is set) opens a Claude Code-style welcome screen: scene, then a numbered "Select how to connect" list (NVIDIA, Groq, OpenRouter, OpenAI, local model, import profiles file, skip) and a hidden API key prompt. Run it again from Ctrl+K > Welcome screen. All lists accept a number key as well as arrows.

## v1.9.26 - paste works on Windows
Ctrl+V and Shift+Insert paste from the clipboard in the chat and in every input box (API key, paths, URLs). Right-click paste in Windows Terminal also works: an Enter that arrives together with more text is treated as part of the paste, so a multi-line paste no longer sends half-written messages.

## v2.0.0 - new apps: Kotlin + Compose (Android), React + TypeScript + Tauri (PC)
The engine is unchanged (Rust analysis tools + the Python agent, skills, plugins, MCP, hooks, memory). What changed is the app around it:

| Part | Technology | Folder |
|------|-----------|--------|
| Android app | Kotlin + Jetpack Compose, a little Java (file sharing), engine runs in Termux | `android/` |
| PC app (Windows, Linux, macOS) | Tauri window with a React + TypeScript UI, Rust engine behind it | `desktop/`, `web/` |
| Web views | the same React UI renders previews and agent-made pages (also inside the Android app via WebView) | `web/` |
| Terminal chat | unchanged (`kryptx`, `kx`) | `src/chat_tui.rs` |

**Android** (package `com.kryptx.analyzer`, same signing key, so it updates over the old app once the keystore secrets are set): chat with per-action permission prompts, voice dictation, file upload (and Share to Kryptx / Open with Kryptx), a Preview tab (React web view), settings with a Termux check and setup command, saved chats. Build: `gradle -p android assembleRelease` after `npm --prefix web run build`; CI does both. Skills, plugins and MCP servers stay desktop-only for now.

**PC app**: chat with the same permission prompts, settings (model, key, permissions, skills, plugins, MCP servers, hooks, memory), preview tab, saved chats, welcome screen. Paste works normally because it is a real text box. Installers (.msi / setup.exe, .deb / .AppImage, .dmg) come from the `build-tauri.yml` workflow and are attached to the release next to the terminal builds. Run it on a folder: `kryptx-desktop <folder>`.

Developing: `npm --prefix web install && npm --prefix web run dev` shows the UI in a browser with a mock engine.

## v2.1.0 — Claude-style design everywhere

Android, desktop and the shared web UI now share one look: warm paper-and-terracotta colours (with a dark theme), serif headings and answers (Lora, bundled), a side menu with recent chats, a rounded message card with a round send button, right-aligned user bubbles, plain-text answers, and tidy cards for tool steps and permission prompts. Fonts are bundled so the app looks the same on every phone.


## v2.0.0 — Codeo

First Codeo release (rename of Kryptx): new name and icon, Claude-style design with animations, four modes on Android (Chat, Code, Terminal, Build), project folders, model switcher, skills, search, share/export, accent colour and text size, read aloud, notifications, app lock, encrypted key and chats, privacy mode, wipe all data, secret scanner, tamper warnings, R8 shrinking and HTTPS-only networking. Also: Claude-style side menu and Projects screen (pin, archive, rename, duplicate, delete, goal in CODEO.md), settings rows with colour-mode tiles and font style, incognito chat, chat rename/pin/delete, voice mode, starter chips, limit card, haptics, default tab, project templates, file browser/editor, web preview, prompt library, model comparison, local model (Ollama) helper, memory and CODEO.md, tutor skills. Lua deobfuscation and APK reverse engineering were removed from the apps and the agent.
