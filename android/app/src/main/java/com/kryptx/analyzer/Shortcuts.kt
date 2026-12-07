package com.kryptx.analyzer

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.widget.RemoteViews

private const val NEW_CHAT = "com.kryptx.analyzer.NEW_CHAT"
private const val OPEN_CODE = "com.kryptx.analyzer.OPEN_CODE"

private fun launch(ctx: Context, action: String, code: Int): PendingIntent {
    val i = Intent(ctx, MainActivity::class.java).setAction(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
    return PendingIntent.getActivity(ctx, code, i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
}

/** Home-screen widget: "Ask Codeo", Code and New chat open the app straight to that place. */
class CodeoWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        for (id in ids) {
            val v = RemoteViews(context.packageName, R.layout.codeo_widget)
            v.setOnClickPendingIntent(R.id.widget_root, launch(context, NEW_CHAT, 1))
            v.setOnClickPendingIntent(R.id.widget_ask, launch(context, NEW_CHAT, 1))
            v.setOnClickPendingIntent(R.id.widget_new, launch(context, NEW_CHAT, 2))
            v.setOnClickPendingIntent(R.id.widget_code, launch(context, OPEN_CODE, 3))
            manager.updateAppWidget(id, v)
        }
    }
}

/** Quick Settings tile: swipe down, tap "Codeo" for a new chat. */
class CodeoTile : TileService() {
    override fun onStartListening() {
        qsTile?.apply {
            state = Tile.STATE_INACTIVE
            label = "Codeo"
            updateTile()
        }
    }

    override fun onClick() {
        val pi = launch(this, NEW_CHAT, 4)
        if (Build.VERSION.SDK_INT >= 34) startActivityAndCollapse(pi)
        else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(Intent(this, MainActivity::class.java).setAction(NEW_CHAT).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }
}
