//! Built-in source viewer: every source file is compiled into the binary.

pub const FILES: &[(&str, &str)] = &[
    ("Cargo.toml", include_str!("../Cargo.toml")),
    ("ai/ai_engine.py", include_str!("../ai/ai_engine.py")),
    ("src/lib.rs", include_str!("lib.rs")),
    ("src/cli.rs", include_str!("cli.rs")),
    ("src/main.rs", include_str!("main.rs")),
    ("src/android_app.rs", include_str!("android_app.rs")),
    ("src/ai_bridge.rs", include_str!("ai_bridge.rs")),
    ("src/python_rt.rs", include_str!("python_rt.rs")),
    ("src/config.rs", include_str!("config.rs")),
    ("src/util.rs", include_str!("util.rs")),
    ("src/lua_crypto.rs", include_str!("lua_crypto.rs")),
    ("src/deobf.rs", include_str!("deobf.rs")),
    ("src/lua_inspector.rs", include_str!("lua_inspector.rs")),
    ("src/tools.rs", include_str!("tools.rs")),
    ("src/termux.rs", include_str!("termux.rs")),
    ("src/legal.rs", include_str!("legal.rs")),
    ("src/embedded_src.rs", include_str!("embedded_src.rs")),
    ("PRIVACY_POLICY.md", include_str!("../PRIVACY_POLICY.md")),
    ("TERMS_OF_SERVICE.md", include_str!("../TERMS_OF_SERVICE.md")),
    ("SECURITY.md", include_str!("../SECURITY.md")),
];

pub fn export_all() -> Result<String, String> {
    let root = crate::config::export_dir().join("kryptx_src");
    for (name, body) in FILES {
        let p = root.join(name);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(&p, body).map_err(|e| e.to_string())?;
    }
    Ok(format!("exported {} files to {}", FILES.len(), root.display()))
}
