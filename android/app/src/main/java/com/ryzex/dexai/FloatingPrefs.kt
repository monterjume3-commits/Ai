package com.ryzex.dexai

import android.content.Context

/** Remembers whether the user wants the floating AI button (on by default). */
object FloatingPrefs {
    private const val FILE = "ryzex_prefs"
    private const val KEY = "floating_enabled"

    fun enabled(ctx: Context): Boolean =
        ctx.getSharedPreferences(FILE, Context.MODE_PRIVATE).getBoolean(KEY, true)

    fun set(ctx: Context, value: Boolean) {
        ctx.getSharedPreferences(FILE, Context.MODE_PRIVATE).edit().putBoolean(KEY, value).apply()
    }
}
