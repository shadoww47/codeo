package com.codeo.app

import android.app.Application
import com.clerk.api.Clerk

/** Starts Clerk (sign-in) when a publishable key is available, from the build or from Settings > Account. */
class CodeoApp : Application() {
    override fun onCreate() {
        super.onCreate()
        val k = Account.key(this)
        if (k.isNotEmpty()) runCatching { Clerk.initialize(this, publishableKey = k) }
    }
}

object Account {
    /** The Clerk publishable key: typed in Settings, otherwise the one the build was made with. */
    fun key(ctx: android.content.Context): String = Settings(ctx).clerkKey.ifEmpty { BuildConfig.CLERK_KEY }.trim()
    fun enabled(ctx: android.content.Context): Boolean = key(ctx).startsWith("pk_")
}
