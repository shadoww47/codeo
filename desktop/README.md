# Kryptx desktop

React + TypeScript UI (`../web`) in a Tauri window; the Rust engine (`kryptx` crate) and the Python agent run behind it.

```
npm --prefix ../web install
npx @tauri-apps/cli@2 dev      # live reload
npx @tauri-apps/cli@2 build    # installers in src-tauri/target/release/bundle
```

Open it on a folder: `kryptx-desktop <folder>` (otherwise it starts in your home folder; change it in Settings).
