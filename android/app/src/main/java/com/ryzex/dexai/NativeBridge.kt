package com.ryzex.dexai

import android.content.Context
import java.io.File

/** JNI bridge to the Rust backend (libryzex_android.so). */
object NativeBridge {
    init {
        System.loadLibrary("ryzex_android")
    }

    /** Starts the loopback server (idempotent). Returns the bound port, or -1 on failure. */
    @JvmStatic
    external fun start(dataDir: String, preferredPort: Int): Int

    fun startServer(context: Context): Int {
        try {
            android.system.Os.setenv("RYZEX_NATIVE_LIB_DIR", context.applicationInfo.nativeLibraryDir, true)
        } catch (_: Throwable) {
        }
        val dir = File(context.filesDir, "ryzex-dex-ai")
        dir.mkdirs()
        return start(dir.absolutePath, 0)
    }
}
