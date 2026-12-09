plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// CI passes these; local builds fall back to defaults.
// versionCode must beat every APK ever published under this package (the old Rust app used a smaller number).
val kxVersionName = System.getenv("CODEO_VERSION_NAME") ?: "2.1.0"
val kxVersionCode = System.getenv("CODEO_VERSION_CODE")?.toIntOrNull() ?: 2_001_000
val kxKeystore = System.getenv("CODEO_KEYSTORE")

android {
    namespace = "com.codeo.app"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.codeo.app"
        // optional Clerk publishable key (pk_...), set by CI; can also be typed in Settings > Account
        buildConfigField("String", "CLERK_KEY", "\"" + (System.getenv("CODEO_CLERK_KEY") ?: "") + "\"")
        minSdk = 24
        targetSdk = 34
        versionCode = kxVersionCode
        versionName = kxVersionName
        buildConfigField("String", "EXPECTED_SIG", "\"${System.getenv("CODEO_SIG_SHA256") ?: ""}\"")
    }

    signingConfigs {
        if (kxKeystore != null) {
            create("release") {
                storeFile = file(kxKeystore)
                storePassword = System.getenv("KRYPTX_KEYSTORE_PASSWORD")
                keyAlias = "kryptx"
                keyPassword = System.getenv("KRYPTX_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (kxKeystore != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    lint {
        checkReleaseBuilds = false
        abortOnError = false
    }
    packaging { resources.excludes += "/META-INF/{AL2.0,LGPL2.1}" }
}

// The AI engine (Python), the built-in skills and the React web UI are shared with the other builds.
val kxAssets = layout.buildDirectory.dir("generated/kxassets")
val syncAssets by tasks.registering(Sync::class) {
    from("../../ai/ai_engine.py")
    from("../../web/dist") { into("web") }
    into(kxAssets)
}
android.sourceSets.getByName("main").assets.srcDir(kxAssets)
// every task that reads the assets folder (merge, lint, packaging) must wait for the sync
tasks.configureEach {
    if (name != syncAssets.name && (name.contains("Assets") || name.contains("Lint", ignoreCase = true))) dependsOn(syncAssets)
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2025.10.01")
    implementation(composeBom)
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.biometric:biometric:1.1.0")
    implementation("androidx.fragment:fragment-ktx:1.8.3")
    implementation("androidx.activity:activity-compose:1.9.2")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.2")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.2")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.8.1")
    implementation("androidx.webkit:webkit:1.11.0")
    implementation("com.clerk:clerk-android-api:1.5.1")
    implementation("com.google.android.gms:play-services-auth:21.3.0")
    debugImplementation("androidx.compose.ui:ui-tooling")
}
