# Kryptx v1.0
Pure-Rust Lua decrypt / deobfuscation lab (Android APK + CLI) with a bundled zero-dependency Python AI engine.

## Build
    cargo test --lib                                   # unit tests
    cargo build --release --bin kryptx                 # CLI
    cargo install cargo-apk --locked
    keytool -genkeypair -keystore kryptx-release.keystore -alias kryptx -keyalg RSA -keysize 2048 -validity 10000 -storepass kryptx-release -keypass kryptx-release -dname "CN=Kryptx"
    cargo apk build --release --lib --features embedded-python   # APK with RustPython inside

## CLI
    kryptx decrypt file.lua --auto            kryptx encrypt file.lua --method xor --key K
    kryptx deobf file.lua                     kryptx inspect game.apk
    kryptx ai --agent -f enc.lua "decrypt this"
