//! Kryptx v1.0 - Pure Rust Lua decrypt / deobfuscation lab.

pub mod access;
pub mod ai_bridge;
pub mod apk;
pub mod backup;
pub mod binfo;
pub mod bundle;
pub mod calc;
pub mod chats;
pub mod cli;
pub mod config;
pub mod deobf;
pub mod devsh;
pub mod dex;
pub mod ext;
pub mod diff;
pub mod hexedit;
pub mod legal;
pub mod lua_clean;
pub mod lua_crypto;
pub mod lua_fmt;
pub mod lua_inspector;
pub mod lua_run;
pub mod lua_strings;
pub mod lua_unwrap;
pub mod manifest;
pub mod mcp;
pub mod mdhtml;
pub mod native;
pub mod pin;
pub mod plugins;
pub mod profiles;
pub mod projects;
pub mod net;
pub mod python_rt;
pub mod report;
pub mod search;
pub mod secrets;
pub mod shell;
pub mod skills;
pub mod syntax;
pub mod tools;
pub mod updater;
pub mod usage;
pub mod util;

#[cfg(all(target_os = "android", feature = "app"))]
pub mod android_app;
#[cfg(all(target_os = "android", feature = "app"))]
pub mod android_perm;

pub mod tui_core;
pub mod termux;
pub mod chat_ext;
/// Claude Code-style terminal chat (PC builds and Termux).
pub mod chat_tui;

/// The NativeActivity handle: lets the UI read the system-bar/keyboard rectangle without JNI.
#[cfg(all(target_os = "android", feature = "app"))]
pub static ANDROID_APP: std::sync::OnceLock<android_activity::AndroidApp> = std::sync::OnceLock::new();

#[cfg(all(target_os = "android", feature = "app"))]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    let _ = ANDROID_APP.set(app.clone());
    let opts = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |b| {
            b.with_android_app(app);
        })),
        ..Default::default()
    };
    let _ = eframe::run_native("Kryptx", opts, Box::new(|cc| Ok(Box::new(android_app::KryptxApp::new(cc)))));
}
