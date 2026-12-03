//! Android "All files access" (MANAGE_EXTERNAL_STORAGE) helpers, called through JNI.
//! Without this grant Android 11+ returns an empty /sdcard, so no .apk/.lua is visible.

use jni::{
    objects::{JByteArray, JObject, JObjectArray, JString, JValue},
    JNIEnv, JavaVM,
};

fn with_env<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let r = f(&mut env, &activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    r.ok()
}

/// True when the app may list /sdcard (Android 11+: isExternalStorageManager; older: assume true).
pub fn has_all_files_access() -> bool {
    with_env(|env, _| env.call_static_method("android/os/Environment", "isExternalStorageManager", "()Z", &[])?.z()).unwrap_or(true)
}

fn start_intent(action: &str, uri: Option<&str>) -> bool {
    with_env(|env, act| {
        let action = env.new_string(action)?;
        let intent = if let Some(u) = uri {
            let pkg = env.new_string(u)?;
            let uri = env
                .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[JValue::from(&pkg)])?
                .l()?;
            env.new_object("android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V", &[JValue::from(&action), JValue::from(&uri)])?
        } else {
            env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::from(&action)])?
        };
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0000)])?; // NEW_TASK
        env.call_method(act, "startActivity", "(Landroid/content/Intent;)V", &[JValue::from(&intent)])?;
        Ok(())
    })
    .is_some()
}

/// Opens the system "Allow access to all files" screen for Kryptx.
pub fn request_all_files_access() -> bool {
    start_intent("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION", Some("package:com.kryptx.analyzer"))
        || start_intent("android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION", None)
}

/// Opens a web page in the user's browser.
pub fn open_url(url: &str) -> bool {
    start_intent("android.intent.action.VIEW", Some(url))
}

/// Status bar height from Android's resources (0 if unknown).
fn status_bar_px(env: &mut jni::JNIEnv, act: &jni::objects::JObject) -> i32 {
    let r = (|| -> jni::errors::Result<i32> {
        let res = env.call_method(act, "getResources", "()Landroid/content/res/Resources;", &[])?.l()?;
        let (n, t, p) = (env.new_string("status_bar_height")?, env.new_string("dimen")?, env.new_string("android")?);
        let id = env.call_method(&res, "getIdentifier", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I", &[JValue::from(&n), JValue::from(&t), JValue::from(&p)])?.i()?;
        if id > 0 {
            env.call_method(&res, "getDimensionPixelSize", "(I)I", &[JValue::Int(id)])?.i()
        } else {
            Ok(0)
        }
    })()
    .unwrap_or(0);
    let _ = env.exception_clear();
    r
}

/// Window insets in pixels: (status bar top, system bars bottom, keyboard bottom).
/// The keyboard value is measured from the screen bottom (it includes the navigation bar).
pub fn insets_px() -> Option<(i32, i32, i32)> {
    let (t, b, k) = insets_raw()?;
    // The real status bar height is the truth for the top: some devices report cutout/other
    // insets that would leave a large empty gap. Never trust a reading far above it.
    let st = with_env(|env, act| Ok(status_bar_px(env, act))).unwrap_or(0);
    let top = if t <= 0 {
        0
    } else if st > 0 {
        t.clamp(st, (st as f32 * 1.25) as i32)
    } else {
        t.min(rect_screen_h() / 14)
    };
    Some((top, b, k))
}

/// Raw numbers for diagnostics: JNI insets, content-rect insets, status-bar resource (all px).
pub fn insets_debug() -> String {
    let st = with_env(|env, act| Ok(status_bar_px(env, act))).unwrap_or(-1);
    format!("jni {:?} · rect {:?} · status {st}", insets_jni(), rect_insets())
}

fn insets_raw() -> Option<(i32, i32, i32)> {
    let jni = insets_jni();
    let rect = rect_insets();
    match (jni, rect) {
        (None, None) => crate::devsh::status_top_px().map(|t| (t, 0, 0)),
        (Some(j), None) => Some(j),
        (None, Some((t, b))) => {
            // no JNI: use the NativeActivity content rectangle (status bar on top, nav bar / keyboard at the bottom)
            let big = rect_screen_h() / 8;
            Some((t, if b > big { 0 } else { b }, if b > big { b } else { 0 }))
        }
        (Some((jt, jb, ji)), Some((t, b))) => {
            let big = rect_screen_h() / 8;
            Some((jt.max(t), jb, ji.max(if b > big { b } else { 0 })))
        }
    }
}

fn rect_screen_h() -> i32 {
    crate::ANDROID_APP.get().and_then(|a| a.native_window()).map(|w| w.height()).unwrap_or(2400).max(800)
}

/// (top, bottom) space taken by system UI, from the NativeActivity content rect (no JNI).
fn rect_insets() -> Option<(i32, i32)> {
    let app = crate::ANDROID_APP.get()?;
    let r = app.content_rect();
    let h = app.native_window()?.height();
    if r.right <= r.left || r.bottom <= r.top || h <= 0 {
        return None;
    }
    Some((r.top.max(0), (h - r.bottom).max(0)))
}

fn insets_jni() -> Option<(i32, i32, i32)> {
    with_env(|env, act| {
        let window = env.call_method(act, "getWindow", "()Landroid/view/Window;", &[])?.l()?;
        let decor = env.call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?.l()?;
        let wi = env.call_method(&decor, "getRootWindowInsets", "()Landroid/view/WindowInsets;", &[])?.l()?;
        if wi.is_null() {
            // insets not delivered yet: still reserve the status bar height from resources
            let st = status_bar_px(env, act);
            return Ok((st, 0, 0));
        }
        // API 30+: per-type insets
        let modern = (|| -> jni::errors::Result<(i32, i32, i32)> {
            let sys_t = env.call_static_method("android/view/WindowInsets$Type", "systemBars", "()I", &[])?.i()?;
            let ime_t = env.call_static_method("android/view/WindowInsets$Type", "ime", "()I", &[])?.i()?;
            let cut_t = env.call_static_method("android/view/WindowInsets$Type", "displayCutout", "()I", &[])?.i()?;
            // status bar + notch / punch-hole in one mask
            let sys = env.call_method(&wi, "getInsets", "(I)Landroid/graphics/Insets;", &[JValue::Int(sys_t | cut_t)])?.l()?;
            let ime = env.call_method(&wi, "getInsets", "(I)Landroid/graphics/Insets;", &[JValue::Int(ime_t)])?.l()?;
            Ok((env.get_field(&sys, "top", "I")?.i()?, env.get_field(&sys, "bottom", "I")?.i()?, env.get_field(&ime, "bottom", "I")?.i()?))
        })();
        let (top, bottom, ime) = match modern {
            Ok(v) => v,
            Err(_) => {
                let _ = env.exception_clear();
                // API 23-29: system window insets (bottom includes the keyboard when shown)
                let top = env.call_method(&wi, "getSystemWindowInsetTop", "()I", &[])?.i()?;
                let top = top.max(env.call_method(&wi, "getStableInsetTop", "()I", &[]).and_then(|v| v.i()).unwrap_or(0));
                let bottom = env.call_method(&wi, "getSystemWindowInsetBottom", "()I", &[])?.i()?;
                (top, if bottom > 250 { 0 } else { bottom }, if bottom > 250 { bottom } else { 0 })
            }
        };
        // Floor for the top: the status bar height from Android's resources (some devices report 0 early on).
        let status = status_bar_px(env, act);
        let _ = env.exception_clear();
        let want_top = top.max(status);
        // If the system already places our window below the status bar, adding the inset again would double it.
        let loc_y = (|| -> jni::errors::Result<i32> {
            let arr = env.new_int_array(2)?;
            env.call_method(&decor, "getLocationOnScreen", "([I)V", &[JValue::from(&arr)])?;
            let mut buf = [0i32; 2];
            env.get_int_array_region(&arr, 0, &mut buf)?;
            Ok(buf[1])
        })()
        .unwrap_or(0);
        let _ = env.exception_clear();
        let top = if want_top > 0 && loc_y >= want_top / 2 { 0 } else { want_top };
        Ok((top, bottom, ime))
    })
}

/// Last text Kryptx itself copied. If Android refuses a clipboard read (focus rules, OEM
/// restrictions), copy -> paste inside the app still works through this buffer.
static LAST_COPY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn read_clip_once() -> Option<String> {
    with_env(|env, act| {
        let name = env.new_string("clipboard")?;
        let cm = env.call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::from(&name)])?.l()?;
        let clip = env.call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
        if clip.is_null() || env.call_method(&clip, "getItemCount", "()I", &[])?.i()? < 1 {
            return Ok(None);
        }
        let item = env.call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[JValue::Int(0)])?.l()?;
        // coerceToText handles URIs and HTML; plain getText is the second try
        let mut cs = env.call_method(&item, "coerceToText", "(Landroid/content/Context;)Ljava/lang/CharSequence;", &[JValue::from(act)]).and_then(|v| v.l());
        if cs.as_ref().map_or(true, |o| o.is_null()) {
            let _ = env.exception_clear();
            cs = env.call_method(&item, "getText", "()Ljava/lang/CharSequence;", &[]).and_then(|v| v.l());
        }
        let cs = cs?;
        if cs.is_null() {
            return Ok(None);
        }
        let s = env.call_method(&cs, "toString", "()Ljava/lang/String;", &[])?.l()?;
        let s: String = env.get_string(&JString::from(s))?.into();
        Ok(Some(s))
    })
    .flatten()
}

/// Reads text from the Android clipboard (egui cannot on NativeActivity).
/// Tries twice, then falls back to the last text copied inside Kryptx.
pub fn clipboard_text() -> Option<String> {
    for attempt in 0..2 {
        if let Some(s) = read_clip_once() {
            if !s.is_empty() {
                return Some(s);
            }
        }
        if attempt == 0 {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
    LAST_COPY.lock().ok().map(|g| g.clone()).filter(|s| !s.is_empty())
}

/// Puts text on the Android clipboard. Returns false if Android refused (the in-app buffer still holds it).
pub fn set_clipboard(text: &str) -> bool {
    if let Ok(mut g) = LAST_COPY.lock() {
        *g = text.to_string();
    }
    with_env(|env, act| {
        let name = env.new_string("clipboard")?;
        let cm = env.call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::from(&name)])?.l()?;
        let label = env.new_string("Kryptx")?;
        let t = env.new_string(text)?;
        let clip = env
            .call_static_method(
                "android/content/ClipData",
                "newPlainText",
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                &[JValue::from(&label), JValue::from(&t)],
            )?
            .l()?;
        env.call_method(&cm, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[JValue::from(&clip)])?;
        Ok(())
    })
    .is_some()
}

/// Phone's current UTC offset in seconds (includes daylight saving).
pub fn tz_offset_secs() -> i64 {
    with_env(|env, _| {
        let tz = env.call_static_method("java/util/TimeZone", "getDefault", "()Ljava/util/TimeZone;", &[])?.l()?;
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let off = env.call_method(&tz, "getOffset", "(J)I", &[JValue::Long(now_ms)])?.i()?;
        Ok(off as i64 / 1000)
    })
    .unwrap_or(0)
}

/// Opens the Android share sheet with plain text (Discord, Telegram, WhatsApp, mail ...).
fn share_text_jni(title: &str, text: &str) -> bool {
    let text: String = text.chars().take(90_000).collect(); // Intent size limit
    with_env(|env, act| {
        let action = env.new_string("android.intent.action.SEND")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::from(&action)])?;
        let mime = env.new_string("text/plain")?;
        env.call_method(&intent, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::from(&mime)])?;
        let key = env.new_string("android.intent.extra.TEXT")?;
        let val = env.new_string(&text)?;
        env.call_method(&intent, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[JValue::from(&key), JValue::from(&val)])?;
        let t = env.new_string(title)?;
        let chooser = env
            .call_static_method("android/content/Intent", "createChooser", "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;", &[JValue::from(&intent), JValue::from(&t)])?
            .l()?;
        env.call_method(&chooser, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0000)])?;
        env.call_method(act, "startActivity", "(Landroid/content/Intent;)V", &[JValue::from(&chooser)])?;
        Ok(())
    })
    .is_some()
}

// ---------------------------------------------------------------- notifications

use std::sync::atomic::{AtomicU64, Ordering};

static LAST_FRAME_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Called once per UI frame. While the app is in the background the UI stops drawing.
pub fn touch_frame() {
    LAST_FRAME_MS.store(now_ms(), Ordering::Relaxed);
}

/// True when the UI has not drawn for a few seconds (app minimised or screen off).
pub fn in_background() -> bool {
    let last = LAST_FRAME_MS.load(Ordering::Relaxed);
    last != 0 && now_ms().saturating_sub(last) > 4000
}

/// Android 13+ needs the user to allow notifications once.
pub fn request_notification_permission() -> bool {
    with_env(|env, act| {
        let sdk = env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()?;
        if sdk < 33 {
            return Ok(());
        }
        let perm = env.new_string("android.permission.POST_NOTIFICATIONS")?;
        let string_class = env.find_class("java/lang/String")?;
        let arr = env.new_object_array(1, string_class, &perm)?;
        env.call_method(act, "requestPermissions", "([Ljava/lang/String;I)V", &[JValue::from(&arr), JValue::Int(4321)])?;
        Ok(())
    })
    .is_some()
}

/// Shows a notification ("AI finished"). Returns false if Android refused.
fn notify_jni(title: &str, text: &str) -> bool {
    with_env(|env, act| {
        let sdk = env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()?;
        let name = env.new_string("notification")?;
        let nm = env.call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::from(&name)])?.l()?;
        let chan_id = env.new_string("kryptx_done")?;
        let builder = if sdk >= 26 {
            let label = env.new_string("Kryptx")?;
            let chan = env.new_object("android/app/NotificationChannel", "(Ljava/lang/String;Ljava/lang/CharSequence;I)V", &[JValue::from(&chan_id), JValue::from(&label), JValue::Int(3)])?;
            env.call_method(&nm, "createNotificationChannel", "(Landroid/app/NotificationChannel;)V", &[JValue::from(&chan)])?;
            env.new_object("android/app/Notification$Builder", "(Landroid/content/Context;Ljava/lang/String;)V", &[JValue::from(act), JValue::from(&chan_id)])?
        } else {
            env.new_object("android/app/Notification$Builder", "(Landroid/content/Context;)V", &[JValue::from(act)])?
        };
        let (t, x) = (env.new_string(title)?, env.new_string(text)?);
        let icon = env.get_static_field("android/R$drawable", "stat_notify_chat", "I")?.i()?;
        env.call_method(&builder, "setContentTitle", "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;", &[JValue::from(&t)])?;
        env.call_method(&builder, "setContentText", "(Ljava/lang/CharSequence;)Landroid/app/Notification$Builder;", &[JValue::from(&x)])?;
        env.call_method(&builder, "setSmallIcon", "(I)Landroid/app/Notification$Builder;", &[JValue::Int(icon)])?;
        env.call_method(&builder, "setAutoCancel", "(Z)Landroid/app/Notification$Builder;", &[JValue::Bool(1)])?;
        let n = env.call_method(&builder, "build", "()Landroid/app/Notification;", &[])?.l()?;
        env.call_method(&nm, "notify", "(ILandroid/app/Notification;)V", &[JValue::Int(1), JValue::from(&n)])?;
        Ok(())
    })
    .is_some()
}

/// Step-by-step clipboard self-test for Settings > Diagnostics (shows which part fails on this device).
pub fn clipboard_diag() -> String {
    let mut out = String::new();
    let probe = format!("kryptx-test-{}", now_ms() % 100000);
    let svc = with_env(|env, act| {
        let name = env.new_string("clipboard")?;
        let cm = env.call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::from(&name)])?.l()?;
        Ok(!cm.is_null())
    });
    out += &format!("1. ClipboardManager available: {}\n", match svc { Some(true) => "yes", Some(false) => "no (null)", None => "ERROR (JNI call failed)" });
    out += &format!("2. Write to clipboard: {}\n", if set_clipboard(&probe) { "ok" } else { "FAILED (Android refused)" });
    match read_clip_once() {
        Some(s) if s == probe => out += "3. Read back from Android: ok (matches)\n",
        Some(s) => out += &format!("3. Read back: got other text ({} chars) - another app changed it, or Android returned old data\n", s.chars().count()),
        None => out += "3. Read back from Android: FAILED (empty or blocked; Android 10+ only lets the focused app read the clipboard)\n",
    }
    out += &format!("4. In-app fallback buffer: {}\n", if clipboard_text().as_deref() == Some(probe.as_str()) { "ok (paste inside Kryptx always works)" } else { "empty" });
    out += "Tip: if step 3 fails, copy text in another app, come back, and tap Paste again (the app must be in front).\n";
    out
}

/// Sends text straight to one app (e.g. Termux `com.termux`) with ACTION_SEND. False if the app is missing.
fn send_to_package_jni(pkg: &str, text: &str) -> bool {
    let text: String = text.chars().take(90_000).collect();
    with_env(|env, act| {
        let action = env.new_string("android.intent.action.SEND")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::from(&action)])?;
        let mime = env.new_string("text/plain")?;
        env.call_method(&intent, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::from(&mime)])?;
        let key = env.new_string("android.intent.extra.TEXT")?;
        let val = env.new_string(&text)?;
        env.call_method(&intent, "putExtra", "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;", &[JValue::from(&key), JValue::from(&val)])?;
        let p = env.new_string(pkg)?;
        env.call_method(&intent, "setPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::from(&p)])?;
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0000)])?;
        env.call_method(act, "startActivity", "(Landroid/content/Intent;)V", &[JValue::from(&intent)])?;
        Ok(())
    })
    .is_some()
}

/// Opens an installed app by package name. False if it is not installed.
fn open_package_jni(pkg: &str) -> bool {
    with_env(|env, act| {
        let pm = env.call_method(act, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        let p = env.new_string(pkg)?;
        let intent = env.call_method(&pm, "getLaunchIntentForPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[JValue::from(&p)])?.l()?;
        if intent.is_null() {
            return Err(jni::errors::Error::NullPtr("app not installed"));
        }
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0000)])?;
        env.call_method(act, "startActivity", "(Landroid/content/Intent;)V", &[JValue::from(&intent)])?;
        Ok(())
    })
    .is_some()
}

// ---- public entry points: JNI first, then the shell fallback (devsh) ----

pub fn share_text(title: &str, text: &str) -> bool {
    share_text_jni(title, text) || crate::devsh::share_text(text)
}

pub fn notify(title: &str, text: &str) -> bool {
    notify_jni(title, text) || crate::devsh::notify(title, text)
}

pub fn send_to_package(pkg: &str, text: &str) -> bool {
    send_to_package_jni(pkg, text) || crate::devsh::send_text_to(pkg, text)
}

pub fn open_package(pkg: &str) -> bool {
    open_package_jni(pkg) || crate::devsh::open_package(pkg)
}

// ---------------------------------------------------------------- app integrity

/// SHA-256 of the APK signing certificate (same value `apksigner verify --print-certs` shows).
pub fn signer_sha256() -> Option<String> {
    use sha2::{Digest, Sha256};
    with_env(|env, act| {
        let pm = env.call_method(act, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        let pkg = env.call_method(act, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
        let sdk = env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()?;
        let sig = if sdk >= 28 {
            let pi = env.call_method(&pm, "getPackageInfo", "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;", &[JValue::from(&pkg), JValue::Int(0x0800_0000)])?.l()?;
            let si = env.get_field(&pi, "signingInfo", "Landroid/content/pm/SigningInfo;")?.l()?;
            let arr = env.call_method(&si, "getApkContentsSigners", "()[Landroid/content/pm/Signature;", &[])?.l()?;
            env.get_object_array_element(&JObjectArray::from(arr), 0)?
        } else {
            let pi = env.call_method(&pm, "getPackageInfo", "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;", &[JValue::from(&pkg), JValue::Int(0x40)])?.l()?;
            let arr = env.get_field(&pi, "signatures", "[Landroid/content/pm/Signature;")?.l()?;
            env.get_object_array_element(&JObjectArray::from(arr), 0)?
        };
        let ba = env.call_method(&sig, "toByteArray", "()[B", &[])?.l()?;
        let bytes = env.convert_byte_array(JByteArray::from(ba))?;
        Ok(hex::encode(Sha256::digest(&bytes)))
    })
}

/// Path of the installed base APK.
pub fn apk_path() -> Option<String> {
    with_env(|env, act| {
        let s = env.call_method(act, "getPackageCodePath", "()Ljava/lang/String;", &[])?.l()?;
        let s: String = env.get_string(&JString::from(s))?.into();
        Ok(s)
    })
}

/// True for a debuggable build (a release APK should never be).
pub fn is_debuggable() -> bool {
    with_env(|env, act| {
        let ai = env.call_method(act, "getApplicationInfo", "()Landroid/content/pm/ApplicationInfo;", &[])?.l()?;
        Ok(env.get_field(&ai, "flags", "I")?.i()? & 2 != 0)
    })
    .unwrap_or(false)
}

/// Package that installed the app (None = sideloaded / unknown).
pub fn installer() -> Option<String> {
    with_env(|env, act| {
        let pm = env.call_method(act, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        let pkg = env.call_method(act, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
        let r = env.call_method(&pm, "getInstallerPackageName", "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::from(&pkg)])?.l()?;
        if r.is_null() {
            return Ok(None);
        }
        let s: String = env.get_string(&JString::from(r))?.into();
        Ok(Some(s))
    })
    .flatten()
}

/// Best effort FLAG_SECURE: blocks screenshots and hides the window in the recent-apps list.
/// Android only allows this from the UI thread once the window exists, so it may report false.
pub fn set_secure(on: bool) -> bool {
    with_env(|env, act| {
        let w = env.call_method(act, "getWindow", "()Landroid/view/Window;", &[])?.l()?;
        env.call_method(&w, if on { "addFlags" } else { "clearFlags" }, "(I)V", &[JValue::Int(0x2000)])?;
        Ok(())
    })
    .is_some()
}

/// SHA-256 of a file, streamed.
pub fn file_sha256(path: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 64 * 1024]);
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(hex::encode(h.finalize()))
}

// ---------------------------------------------------------------- in-app updates

fn put_str(env: &mut JNIEnv, cv: &JObject, k: &str, v: &str) -> jni::errors::Result<()> {
    let (k, v) = (env.new_string(k)?, env.new_string(v)?);
    env.call_method(cv, "put", "(Ljava/lang/String;Ljava/lang/String;)V", &[JValue::from(&k), JValue::from(&v)])?;
    Ok(())
}

fn put_int(env: &mut JNIEnv, cv: &JObject, k: &str, v: i32) -> jni::errors::Result<()> {
    let k = env.new_string(k)?;
    let n = env.new_object("java/lang/Integer", "(I)V", &[JValue::Int(v)])?;
    env.call_method(cv, "put", "(Ljava/lang/String;Ljava/lang/Integer;)V", &[JValue::from(&k), JValue::from(&n)])?;
    Ok(())
}

fn sdk_int(env: &mut JNIEnv) -> jni::errors::Result<i32> {
    env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()
}

/// True when the user allowed "install unknown apps" for Kryptx.
pub fn can_install_packages() -> bool {
    with_env(|env, act| {
        if sdk_int(env)? < 26 {
            return Ok(true);
        }
        let pm = env.call_method(act, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        env.call_method(&pm, "canRequestPackageInstalls", "()Z", &[])?.z()
    })
    .unwrap_or(false)
}

/// Opens Android's "Install unknown apps" screen for Kryptx.
pub fn open_install_permission() -> bool {
    start_intent("android.settings.MANAGE_UNKNOWN_APP_SOURCES", Some("package:com.kryptx.analyzer"))
}

/// Signing certificate SHA-256 of an APK file (None if Android cannot read it).
pub fn archive_signer_sha256(path: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    with_env(|env, act| {
        let pm = env.call_method(act, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])?.l()?;
        let p = env.new_string(path)?;
        let pi = env.call_method(&pm, "getPackageArchiveInfo", "(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;", &[JValue::from(&p), JValue::Int(0x0800_0000)])?.l()?;
        if pi.is_null() {
            return Ok(None);
        }
        let si = env.get_field(&pi, "signingInfo", "Landroid/content/pm/SigningInfo;")?.l()?;
        if si.is_null() {
            return Ok(None);
        }
        let arr = env.call_method(&si, "getApkContentsSigners", "()[Landroid/content/pm/Signature;", &[])?.l()?;
        let sig = env.get_object_array_element(&JObjectArray::from(arr), 0)?;
        let ba = env.call_method(&sig, "toByteArray", "()[B", &[])?.l()?;
        let bytes = env.convert_byte_array(JByteArray::from(ba))?;
        Ok(Some(hex::encode(Sha256::digest(&bytes))))
    })
    .flatten()
}

/// Hands the APK to Android's package installer. The user taps "Update"; the old version is replaced
/// in place (same package and signing key) and keeps its data.
pub fn install_apk(path: &str) -> bool {
    install_via_mediastore(path) || crate::devsh::install_apk_file(path)
}

fn install_via_mediastore(path: &str) -> bool {
    use std::io::Read;
    with_env(|env, act| {
        if sdk_int(env)? < 29 {
            return Ok(false);
        }
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Kryptx-update.apk".into());
        let cv = env.new_object("android/content/ContentValues", "()V", &[])?;
        put_str(env, &cv, "_display_name", &name)?;
        put_str(env, &cv, "mime_type", "application/vnd.android.package-archive")?;
        put_str(env, &cv, "relative_path", "Download/Kryptx")?;
        put_int(env, &cv, "is_pending", 1)?;
        let coll = env.get_static_field("android/provider/MediaStore$Downloads", "EXTERNAL_CONTENT_URI", "Landroid/net/Uri;")?.l()?;
        let resolver = env.call_method(act, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
        let uri = env.call_method(&resolver, "insert", "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;", &[JValue::from(&coll), JValue::from(&cv)])?.l()?;
        if uri.is_null() {
            return Ok(false);
        }
        let os = env.call_method(&resolver, "openOutputStream", "(Landroid/net/Uri;)Ljava/io/OutputStream;", &[JValue::from(&uri)])?.l()?;
        if os.is_null() {
            return Ok(false);
        }
        let mut f = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(_) => return Ok(false),
        };
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = match f.read(&mut buf) {
                Ok(n) => n,
                Err(_) => return Ok(false),
            };
            if n == 0 {
                break;
            }
            let arr = env.byte_array_from_slice(&buf[..n])?;
            env.call_method(&os, "write", "([B)V", &[JValue::from(&arr)])?;
            env.delete_local_ref(arr)?;
        }
        env.call_method(&os, "close", "()V", &[])?;
        let cv2 = env.new_object("android/content/ContentValues", "()V", &[])?;
        put_int(env, &cv2, "is_pending", 0)?;
        let null = JObject::null();
        env.call_method(
            &resolver,
            "update",
            "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I",
            &[JValue::from(&uri), JValue::from(&cv2), JValue::from(&null), JValue::from(&null)],
        )?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[JValue::from(&action)])?;
        let mime = env.new_string("application/vnd.android.package-archive")?;
        env.call_method(&intent, "setDataAndType", "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;", &[JValue::from(&uri), JValue::from(&mime)])?;
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x1000_0001)])?; // NEW_TASK | GRANT_READ_URI_PERMISSION
        env.call_method(act, "startActivity", "(Landroid/content/Intent;)V", &[JValue::from(&intent)])?;
        Ok(true)
    })
    .unwrap_or(false)
}

/// Deletes the update APKs Kryptx itself put into Download/Kryptx (allowed without a prompt; others are untouched).
pub fn delete_media_apks() {
    let _ = with_env(|env, act| {
        if sdk_int(env)? < 29 {
            return Ok(());
        }
        let coll = env.get_static_field("android/provider/MediaStore$Downloads", "EXTERNAL_CONTENT_URI", "Landroid/net/Uri;")?.l()?;
        let resolver = env.call_method(act, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
        let w = env.new_string("_display_name LIKE ?")?;
        let a = env.new_string("Kryptx-%.apk")?;
        let arr = env.new_object_array(1, "java/lang/String", &a)?;
        env.call_method(&resolver, "delete", "(Landroid/net/Uri;Ljava/lang/String;[Ljava/lang/String;)I", &[JValue::from(&coll), JValue::from(&w), JValue::from(&arr)])?;
        Ok(())
    });
}

// ---- Kryo voice: Android text-to-speech through JNI (speaking only: speech recognition needs Java callbacks) ----
static TTS: std::sync::OnceLock<jni::objects::GlobalRef> = std::sync::OnceLock::new();

/// Reads `text` aloud with the phone's TTS voice (pitch raised for a cute tone). Runs on its own thread; best effort.
pub fn speak(text: &str) -> bool {
    let text = text.to_string();
    std::thread::spawn(move || {
        let ready = with_env(|env, act| {
            if TTS.get().is_none() {
                let null = JObject::null();
                let tts = env.new_object("android/speech/tts/TextToSpeech", "(Landroid/content/Context;Landroid/speech/tts/TextToSpeech$OnInitListener;)V", &[JValue::Object(act), JValue::Object(&null)])?;
                let g = env.new_global_ref(tts)?;
                let _ = TTS.set(g);
            }
            Ok(())
        });
        if ready.is_none() {
            return;
        }
        // the engine initialises asynchronously: retry until speak() reports success
        for _ in 0..12 {
            let ok = with_env(|env, _| {
                let Some(t) = TTS.get() else { return Ok(false) };
                env.call_method(t, "setPitch", "(F)I", &[JValue::Float(1.45)])?;
                env.call_method(t, "setSpeechRate", "(F)I", &[JValue::Float(1.08)])?;
                let s = env.new_string(&text)?;
                let id = env.new_string("kryo")?;
                let null = JObject::null();
                let r = env.call_method(t, "speak", "(Ljava/lang/CharSequence;ILandroid/os/Bundle;Ljava/lang/String;)I", &[JValue::Object(&s), JValue::Int(0), JValue::Object(&null), JValue::Object(&id)])?.i()?;
                Ok(r == 0)
            })
            .unwrap_or(false);
            if ok {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    });
    true
}

pub fn stop_speaking() {
    let _ = with_env(|env, _| {
        if let Some(t) = TTS.get() {
            env.call_method(t, "stop", "()I", &[])?;
        }
        Ok(())
    });
}

/// Speech recognition is not available in a Rust-only Android app.
pub fn can_listen() -> bool {
    false
}
pub fn listen(_secs: u32) -> Option<String> {
    None
}
