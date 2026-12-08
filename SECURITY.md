# Security

## Reporting a vulnerability
Please report vulnerabilities privately through a GitHub Security Advisory on https://github.com/shadoww47/kryptx (Security tab, "Report a vulnerability"). Do not open a public issue for security problems. We aim to respond within a few days.

## How Codeo protects you
- **Keys and chats:** the API key is encrypted with the Android Keystore; chats and memory are stored encrypted.
- **No telemetry:** nothing is sent anywhere except what you choose to send (see [PRIVACY_POLICY.md](PRIVACY_POLICY.md)).
- **Secret check:** before a message goes out, Codeo warns if it contains something that looks like an API key, token or password.
- **Static analysis:** the Rust tools read files; they never execute them.
- **Code mode limits:** the agent works inside the chosen project folder, and commands that reach outside it need your approval. Installing tools always asks first.
- **App lock and wipe:** optional lock, privacy mode and a wipe-all-data action.

## Verifying your install
Settings > Security and privacy shows the signing-certificate SHA-256 and the APK SHA-256. Compare the APK hash with `sha256sum` of the file on the GitHub release. The app pins the signing key on first run and warns if it ever changes.

Google Play Protect may say "App scan recommended" for a new sideloaded app; choose Scan app once. Every release is signed with the same keystore so the app builds reputation.

## Supported versions
Only the latest release receives fixes.
