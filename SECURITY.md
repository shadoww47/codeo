# Security & Safety

- All analysis is static; Kryptx never *executes* the scripts it inspects (Lua is decoded, not run).
- The AI agent can only write and run scripts **inside the sandbox folder** (`<app files>/sandbox`), with path checks, output caps and a timeout. Installing a package or tool always requires your explicit approval.
- Report vulnerabilities privately via a GitHub Security Advisory on the repository.

## Verifying your install
Settings > Privacy & safety > **Verify this app** prints the signing-certificate SHA-256 and the APK SHA-256. Compare the APK hash with `sha256sum kryptx-release.apk` of the file on the GitHub release. The app pins the signing key on first run and shows a warning if it ever changes.

Google Play Protect says "App scan recommended" for any new sideloaded app it has not seen; choose *Scan app* once. Keep signing every release with the same keystore so the app builds reputation.
