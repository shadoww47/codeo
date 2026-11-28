//! Android "All files access" (MANAGE_EXTERNAL_STORAGE) helpers, called through JNI.
//! Without this grant Android 11+ returns an empty /sdcard, so no .apk/.lua is visible.

use jni::{
    objects::{JObject, JValue},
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

fn start_intent(action: &str, with_package_uri: bool) -> bool {
    with_env(|env, act| {
        let action = env.new_string(action)?;
        let intent = if with_package_uri {
            let pkg = env.new_string("package:com.kryptx.analyzer")?;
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
    start_intent("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION", true)
        || start_intent("android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION", false)
}
