# Codeo Privacy Policy

Last updated: December 2026

Codeo (formerly Kryptx) is built so that your data stays with you. There are no analytics and no telemetry. Accounts are optional: Codeo works fully without one.

## What stays on your device
- Chats, memory, custom instructions, projects and settings are stored in the app's private storage. Chats and memory are encrypted.
- Your API key is encrypted with the Android Keystore.
- Files you attach are copied to the app's private cache and are removed with it.
- Exports (zips, Markdown, images) are created only when you tap an export or share button.

## What leaves your device
Only what you choose to send, and only to these places:

| When | What is sent | To whom |
|---|---|---|
| You send a message | Your message, attached files, chat history, memory and custom instructions | The AI provider endpoint you configured |
| Web search is on | Your search query | Your SearXNG server if set, otherwise DuckDuckGo, then Wikipedia |
| You paste a link or use Research | The link or page address | r.jina.ai, a free page reader, and the page itself |
| GitHub connector token set | The token, with requests for GitHub pages | GitHub |
| Dictation or voice mode | Audio | Android's speech recognition service, under Google's or your device maker's policy |
| Read aloud | Text | Android's on-device or system text-to-speech engine |
| Update check | A request for the latest release | GitHub |
| You sign in (optional) | Your sign-in details and device information | Clerk (clerk.com), and the provider you pick: Discord, GitHub or Google |
| Google Drive backup is on (optional) | An encrypted copy of your chats and settings; the passphrase never leaves your phone | Your own Google Drive, in a hidden app folder |

Each of those services has its own privacy policy, which applies to the data they receive. Codeo does not run any server of its own.

## Your controls
- Incognito chat is never saved.
- Privacy mode in Settings stops chats from being stored.
- Settings > Security and privacy can lock the app and wipe all data.
- Delete a chat from its menu, or clear everything with the wipe option.

## Children
Codeo is not directed at children under 13.

## Changes
Changes to this policy are published in this file in the repository.

## Contact
Open an issue at https://github.com/shadoww47/codeo, or use a private security advisory for sensitive reports.
