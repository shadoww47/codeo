<div align="center">

# Codeo

**An AI assistant and coding agent for your phone and your terminal.**

Chat with the model you choose, bring your own API key, and keep your data on your device.

[![Build APK](https://github.com/shadoww47/kryptx/actions/workflows/build-apk.yml/badge.svg)](https://github.com/shadoww47/kryptx/actions/workflows/build-apk.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](Cargo.toml)
![Platform](https://img.shields.io/badge/platform-Android%20%7C%20Windows%20%7C%20Linux%20%7C%20macOS-lightgrey)

[Download](https://github.com/shadoww47/kryptx/releases/latest) &nbsp;|&nbsp; [Features](#features) &nbsp;|&nbsp; [Setup](#setup) &nbsp;|&nbsp; [Privacy](#privacy) &nbsp;|&nbsp; [Build](#build-from-source)

</div>

> Codeo was formerly called Kryptx. The repository, package name (`com.kryptx.analyzer`) and the `kryptx` command keep the old name so existing installs update cleanly.

## Overview

Codeo has two parts that share one agent engine:

| | Android app | Terminal (`kryptx`) |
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

### Personalisation
- Custom instructions and memory added to every message.
- Response styles: Concise, Explanatory, Formal and Learning.
- Warm light and dark themes, accent colours, serif or sans answers, Inter typeface.
- Incognito chat that is never saved.
- Home-screen widget, Quick Settings tile and launcher shortcuts (New chat, Voice, Code).

### Code mode
A coding agent that reads, writes and runs code in a project folder, with step-by-step output, plans, diffs and permission prompts. It uses the Python agent in `ai/ai_engine.py` and, on Android, Termux.

### Security and analysis tools (Rust)
`inspect`, `strings`, `hex`, `search`, `secrets`, `elf`, `html`, `bundle`, `chat`, `mcp`, `ext`, `ai`. All analysis is static; Codeo never executes the files it inspects.

## Setup

### Android
1. Download the APK from [Releases](https://github.com/shadoww47/kryptx/releases/latest) and install it.
2. Open Codeo, choose a provider, paste your API key and pick a model.
3. Chat mode works right away. Code mode additionally needs Termux:
   Settings > Engine status has the one-time steps (install Termux, paste the setup command, allow "Run commands in Termux environment").

Verify your download in Settings > Security and privacy: the app shows the signing-certificate fingerprint and APK hash, and warns if the signing key ever changes.

### Terminal (Windows, Linux, macOS)
Run `kryptx` inside any project folder. That folder becomes the project, and the agent works inside it.

```
/help  /model  /models  /provider  /key  /dir  /files  /open
/new   /resume /clear   /yolo      /thinking  /status
/inspect  /strings  /elf  /secrets  /export  /exit
```

`Esc` stops the agent, `Up`/`Down` browse history, `Alt+Enter` adds a new line, `Ctrl+C` twice quits. Settings and chats live in `~/.kryptx` (Windows: `%APPDATA%\Kryptx`). Ask once without the interactive screen: `kryptx ai "question"`.

## Privacy

- No accounts, no analytics, no telemetry.
- Your API key is encrypted with the Android Keystore. Chats and memory are stored encrypted on the device.
- Messages go only to the provider endpoint you configured. Web search sends the query to the search provider in use, and pasted links are fetched through `r.jina.ai`.

See [PRIVACY_POLICY.md](PRIVACY_POLICY.md), [TERMS_OF_SERVICE.md](TERMS_OF_SERVICE.md) and [SECURITY.md](SECURITY.md).

## Build from source

```
cargo test --lib
cargo build --release --features embedded-python --bin kryptx    # terminal app
cd web && npm install && npm run build && cd ..                  # web UI used by the app
gradle -p android assembleRelease                                # Android app
```

Requirements: Rust (stable), Node 20+, JDK 17, Android SDK 34, Gradle 8.9.

## Releasing

```
git tag -f v2.0.0 && git push -f origin v2.0.0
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
