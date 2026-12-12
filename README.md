<div align="center">

# Codeo

**An AI assistant and coding agent for your phone and your terminal.**

Chat with the model you choose, bring your own API key, and keep your data on your device.

[![Build APK](https://github.com/shadoww47/codeo/actions/workflows/build-apk.yml/badge.svg)](https://github.com/shadoww47/codeo/actions/workflows/build-apk.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](Cargo.toml)
![Platform](https://img.shields.io/badge/platform-Android%20%7C%20Windows%20%7C%20Linux%20%7C%20macOS-lightgrey)

[Download](https://github.com/shadoww47/codeo/releases/latest) &nbsp;|&nbsp; [Features](#features) &nbsp;|&nbsp; [Setup](#setup) &nbsp;|&nbsp; [Privacy](#privacy) &nbsp;|&nbsp; [Build](#build-from-source)

</div>

> Codeo was formerly called Kryptx. It now has a new Android package id (`com.codeo.app`), so it installs as a new app: export any chats you want to keep from the old app first (Zip and export). The terminal command is `codeo`, and its settings folder moves from `~/.kryptx` to `~/.codeo` on first run.

## Overview

Codeo has two parts that share one agent engine:

| | Android app | Terminal (`codeo`) |
|---|---|---|
| Chat | Direct to your provider, streaming answers | Interactive prompt in your project folder |
| Coding agent | Runs scripts and shell commands in Termux | Runs inside the folder you start it in |
| Tools | Inspect, strings, ELF, secret scan | Same, as subcommands |
| Platforms | Android 7.0+ | Windows, Linux, macOS |

Codeo works with any OpenAI-compatible endpoint: NVIDIA NIM, Groq, OpenRouter, OpenAI, or a local server such as Ollama.

## Features

### Chat (Android)
- Streaming answers with Markdown, tables, syntax-coloured code blocks and a copy button on every block.
- Thinking shown in a collapsible section when the model provides it.
- Free web search: your own SearXNG server, then DuckDuckGo, then Wikipedia. Links you paste are read automatically.
- Research mode: plans several searches, reads the top pages and writes a cited report.
- Attach images, documents, text files and zips. Take a photo straight from the Add sheet.
- Voice: dictate into the message box, or open full-screen voice mode for a spoken back-and-forth.
- Answer actions: copy, share as text, image or zip of its code blocks, read aloud, retry, edit.
- Retry and edit keep the earlier version as a separate saved chat.
- Suggested follow-up questions and choice cards when the model needs a decision.
- HTML and SVG code blocks open in a live preview.
- Compare two models on the same question.

### Organisation
- Projects with their own goal, notes and knowledge files. "Chat with knowledge" answers using them.
- Pinned chats, folders, full-text chat search and a chat title menu (rename, pin, delete).
- Prompt library, skills (reusable playbooks) and a Zip and export screen for projects and chats.

### Backup
- No accounts or sign-in. Encrypted backup to the hidden app folder of your Google Drive, with restore on another phone. See [SETUP_ACCOUNTS.md](SETUP_ACCOUNTS.md).
- Backup and restore to a file, and updates installed from inside the app.

### Personalisation
- Custom instructions and memory added to every message.
- Response styles: Concise, Explanatory, Formal and Learning.
- Warm light and dark themes, accent colours, serif or sans answers, Inter typeface.
- Incognito chat that is never saved.
- Home-screen widget, Quick Settings tile and launcher shortcuts (New chat, Voice, Code).

### Code mode
A coding agent that reads, writes and runs code in a project folder, with step-by-step output, plans, diffs and permission prompts. It uses the Python agent and, on Android, Termux. The agent source is a set of modules in `ai/codeo_engine/`; run `python3 tools/bundle_engine.py` to rebuild the single file `ai/ai_engine.py` that ships in the app (CI checks it is up to date). Tools: read (line ranges), write, exact-text `edit_file`, search, find, project map, shell, Python, web, plans, notes and skills. It trims old context to save tokens, stops repeating failing steps, and checks its work before finishing.

### Security and analysis tools (Rust)
`inspect`, `strings`, `hex`, `search`, `secrets`, `elf`, `html`, `bundle`, `chat`, `mcp`, `ext`, `ai`. All analysis is static; Codeo never executes the files it inspects.

## Setup

### Android
1. Download the APK from [Releases](https://github.com/shadoww47/codeo/releases/latest) and install it.
2. Open Codeo, choose a provider, paste your API key and pick a model.
3. Chat mode works right away. Code mode additionally needs Termux:
   Settings > Engine status has the one-time steps (install Termux, paste the setup command, allow "Run commands in Termux environment").

Verify your download in Settings > Security and privacy: the app shows the signing-certificate fingerprint and APK hash, and warns if the signing key ever changes.

### Terminal (Windows, Linux, macOS)
Run `codeo` inside any project folder. That folder becomes the project, and the agent works inside it.

```
/help  /model  /models  /provider  /key  /dir  /files  /open
/new   /resume /clear   /yolo      /thinking  /status
/inspect  /strings  /elf  /secrets  /export  /exit
```

`Esc` stops the agent, `Up`/`Down` browse history, `Alt+Enter` adds a new line, `Ctrl+C` twice quits. Settings and chats live in `~/.codeo` (Windows: `%APPDATA%\Codeo`). Ask once without the interactive screen: `codeo ai "question"`.

## Privacy

- No accounts. No analytics, no telemetry.
- Your API key is encrypted with the Android Keystore. Chats and memory are stored encrypted on the device.
- Messages go only to the provider endpoint you configured. Web search sends the query to the search provider in use, and pasted links are fetched through `r.jina.ai`.

See [PRIVACY_POLICY.md](PRIVACY_POLICY.md), [TERMS_OF_SERVICE.md](TERMS_OF_SERVICE.md) and [SECURITY.md](SECURITY.md).

## Build from source

```
cargo test --lib
cargo build --release --features embedded-python --bin codeo    # terminal app
cd web && npm install && npm run build && cd ..                  # web UI used by the app
gradle -p android assembleRelease                                # Android app
```

Requirements: Rust (stable), Node 20+, JDK 17, Android SDK 34, Gradle 8.9.

## Releasing

```
git tag -f v2.5.0 && git push -f origin v2.5.0
```

The tag triggers CI to build the signed APK and the Windows installer and attach them to a GitHub Release. Installed apps compare the release tag with their own version.

## Repository layout

| Path | Contents |
|---|---|
| `android/` | Kotlin and Jetpack Compose app |
| `src/` | Rust engine, CLI and analysis tools |
| `ai/` | Python agent engine |
| `web/` | React and TypeScript UI shown inside the app |
| `skills/` | Built-in skill playbooks |
| `installer/`, `tools/` | Windows installer and setup scripts |

## Contributing

Issues and pull requests are welcome. Keep changes focused, build locally first, and describe what you tested. Report security problems privately (see [SECURITY.md](SECURITY.md)).

## License

MIT. Inter typeface under the SIL Open Font License; DejaVu Sans Mono under its Bitstream Vera licence.

## Engine core (Rust) and Git

- `src/engine_core/` is a dependency-free Rust module reached as `codeo core <op>` (JSON on stdin, JSON on stdout). The Python engine uses it for `search`, `find`, `project_map`, `read_file`, `edit_file`, diffs, command checks and context trimming, and falls back to its own Python code when the helper is missing or older. Update the helper by running the Termux setup command again.
- Test it: `cargo test --lib engine_core`, then `CODEO_BIN=target/release/codeo python3 tools/test_engine.py` (CI runs both in the `engine-tests` job).
- Git tools for the agent: `git` (clone, status, diff, add, commit, branch, checkout, pull, push, ...; no force pushes or hard resets) and `pr` (opens a GitHub pull request). The token is set in Settings > Connectors > GitHub, is encrypted on the phone, is passed to the engine only as `CODEO_GIT_TOKEN` and is only ever offered to github.com.
- Rust engine (opt-in, Settings > Code engine): `codeo agent <same flags as the Python engine>` runs the agent loop in Rust (model calls with retries, context trimming, permissions, sessions, read/search tools). Writing and editing files (with undo and diffs), listing, reading and searching run natively; shell, network and git go through a persistent Python tool server (`ai_engine.py --tool-server`), so undo, diffs and export behave identically. Helper agents (`agent` / `agents` actions: researcher, reviewer, tester, planner) are Python scripts (`ai_engine.py --sub ROLE`) run in parallel. Plan mode, extensions/MCP, chat mode, non-code roles and attached files are handed to the Python engine automatically. Tests: `cargo test --lib rust_engine` and `tools/test_rust_agent.py`.
- Safety nets: a run stops itself after 8 failures in a row or when the model repeats the same action; `exit 126` explains Android's non-executable storage; `run_binary` runs ARM64 programs through the system loader and `install_tool` (YOLO only, asks first) copies one into the Termux home.
- Review mode (Settings > Agent > permissions): file changes are shown as a diff before they are written, everything else runs automatically. The Rust engine runs `sh` (YOLO) and `git` natively.
- Per-chat model (model picker > Only for this chat) and PDF export (Export screen).
- Type `/` in the message box for slash commands (`/skill name`, `/clone`, `/commit`, `/push`, `/pr`, `/zip`, `/unzip`, `/plan`).
