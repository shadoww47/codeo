//! Android "All files access" (MANAGE_EXTERNAL_STORAGE) helpers, called through JNI.
//! Without this grant Android 11+ returns an empty /sdcard, so no .apk/.lua is visible.

use jni::{
    objects::{JObject, JString, JValue},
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

/// Window insets in pixels: (status bar top, system bars bottom, keyboard bottom).
/// The keyboard value is measured from the screen bottom (it includes the navigation bar).
pub fn insets_px() -> Option<(i32, i32, i32)> {
    with_env(|env, act| {
        let window = env.call_method(act, "getWindow", "()Landroid/view/Window;", &[])?.l()?;
        let decor = env.call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?.l()?;
        let wi = env.call_method(&decor, "getRootWindowInsets", "()Landroid/view/WindowInsets;", &[])?.l()?;
        if wi.is_null() {
            return Ok((0, 0, 0));
        }
        // API 30+: per-type insets
        let modern = (|| -> jni::errors::Result<(i32, i32, i32)> {
            let sys_t = env.call_static_method("android/view/WindowInsets$Type", "systemBars", "()I", &[])?.i()?;
            let ime_t = env.call_static_method("android/view/WindowInsets$Type", "ime", "()I", &[])?.i()?;
            let sys = env.call_method(&wi, "getInsets", "(I)Landroid/graphics/Insets;", &[JValue::Int(sys_t)])?.l()?;
            let ime = env.call_method(&wi, "getInsets", "(I)Landroid/graphics/Insets;", &[JValue::Int(ime_t)])?.l()?;
            Ok((env.get_field(&sys, "top", "I")?.i()?, env.get_field(&sys, "bottom", "I")?.i()?, env.get_field(&ime, "bottom", "I")?.i()?))
        })();
        match modern {
            Ok(v) => Ok(v),
            Err(_) => {
                let _ = env.exception_clear();
                // API 23-29: system window insets (bottom includes the keyboard when shown)
                let top = env.call_method(&wi, "getSystemWindowInsetTop", "()I", &[])?.i()?;
                let bottom = env.call_method(&wi, "getSystemWindowInsetBottom", "()I", &[])?.i()?;
                Ok((top, if bottom > 250 { 0 } else { bottom }, if bottom > 250 { bottom } else { 0 }))
            }
        }
    })
}

/// Reads text from the Android clipboard (egui cannot on NativeActivity).
pub fn clipboard_text() -> Option<String> {
    with_env(|env, act| {
        let name = env.new_string("clipboard")?;
        let cm = env.call_method(act, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[JValue::from(&name)])?.l()?;
        let clip = env.call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
        if clip.is_null() {
            return Ok(None);
        }
        if env.call_method(&clip, "getItemCount", "()I", &[])?.i()? < 1 {
            return Ok(None);
        }
        let item = env.call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[JValue::Int(0)])?.l()?;
        let cs = env.call_method(&item, "coerceToText", "(Landroid/content/Context;)Ljava/lang/CharSequence;", &[JValue::from(act)])?.l()?;
        if cs.is_null() {
            return Ok(None);
        }
        let s = env.call_method(&cs, "toString", "()Ljava/lang/String;", &[])?.l()?;
        let s: String = env.get_string(&JString::from(s))?.into();
        Ok(Some(s))
    })
    .flatten()
}

/// Puts text on the Android clipboard. Returns false if it failed.
pub fn set_clipboard(text: &str) -> bool {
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
pub fn share_text(title: &str, text: &str) -> bool {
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
