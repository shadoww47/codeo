# Codeo release rules (R8 shrinks and renames code, which also makes the APK harder to read).
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod
-keepclassmembers class * { @android.webkit.JavascriptInterface <methods>; }
-keep class com.codeo.app.PreviewBridge { *; }
-dontwarn org.slf4j.**
