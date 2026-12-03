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
pub mod mdhtml;
pub mod native;
pub mod pin;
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
pub mod voice;

#[cfg(any(target_os = "android", feature = "desktop"))]
pub mod android_app;
#[cfg(target_os = "android")]
pub mod android_perm;
#[cfg(all(feature = "desktop", not(target_os = "android")))]
#[path = "desktop_perm.rs"]
pub mod android_perm;

/// Native Windows / Linux / macOS window with the same UI as the Android app.
#[cfg(all(feature = "desktop", not(target_os = "android")))]
pub fn run_desktop() -> Result<(), String> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 760.0]).with_min_inner_size([420.0, 520.0]).with_title("Kryptx"),
        ..Default::default()
    };
    eframe::run_native("Kryptx", opts, Box::new(|cc| Ok(Box::new(android_app::KryptxApp::new(cc))))).map_err(|e| e.to_string())
}

/// The NativeActivity handle: lets the UI read the system-bar/keyboard rectangle without JNI.
#[cfg(target_os = "android")]
pub static ANDROID_APP: std::sync::OnceLock<android_activity::AndroidApp> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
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
