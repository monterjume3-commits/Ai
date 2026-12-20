package com.ryzex.dexai

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import android.os.Build
import android.os.Bundle
import android.os.Message
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.TextView

class MainActivity : Activity() {

    private lateinit var webView: WebView
    private var fileCallback: ValueCallback<Array<Uri>>? = null

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
        startForegroundService(Intent(this, ServerService::class.java))
        // Ask once for overlay permission, then launch the draggable floating AI chat.
        if (!FloatingPrefs.enabled(this)) {
            // The user closed the floating button; it stays off until re-enabled in Settings.
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && !Settings.canDrawOverlays(this)) {
            try {
                startActivityForResult(
                    Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:$packageName")),
                    REQUEST_OVERLAY
                )
            } catch (_: Exception) { }
        } else {
            startFloatingChat()
        }

        webView = WebView(this).apply {
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
            setBackgroundColor(0xFF0F1012.toInt())
            settings.javaScriptEnabled = true
            addJavascriptInterface(FloatingBridge(), "RyzexNative")
            settings.domStorageEnabled = true
            settings.allowFileAccess = false
            settings.allowContentAccess = true
            settings.setSupportMultipleWindows(true)
            settings.javaScriptCanOpenWindowsAutomatically = true
            settings.mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                    return openExternallyIfNeeded(request.url)
                }
            }
            webChromeClient = object : WebChromeClient() {
                // window.open(url) from the UI -> hand the URL to the system browser.
                override fun onCreateWindow(
                    view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message
                ): Boolean {
                    val popup = WebView(view.context)
                    popup.webViewClient = object : WebViewClient() {
                        override fun shouldOverrideUrlLoading(v: WebView, request: WebResourceRequest): Boolean {
                            startActivity(Intent(Intent.ACTION_VIEW, request.url))
                            v.destroy()
                            return true
                        }
                    }
                    (resultMsg.obj as WebView.WebViewTransport).webView = popup
                    resultMsg.sendToTarget()
                    return true
                }

                // <input type="file"> (attach .lua files / images)
                override fun onShowFileChooser(
                    webView: WebView,
                    callback: ValueCallback<Array<Uri>>,
                    params: FileChooserParams
                ): Boolean {
                    fileCallback?.onReceiveValue(null)
                    fileCallback = callback
                    return try {
                        startActivityForResult(params.createIntent(), REQUEST_FILE)
                        true
                    } catch (e: Exception) {
                        fileCallback = null
                        false
                    }
                }
            }
        }
        setContentView(TextView(this).apply {
            text = "Starting Ryzex DEX AI…"
            setTextColor(0xFFA1A7B3.toInt())
            setBackgroundColor(0xFF0F1012.toInt())
            textSize = 16f
            gravity = android.view.Gravity.CENTER
        })

        Thread {
            val port = NativeBridge.startServer(applicationContext)
            runOnUiThread {
                if (port > 0) {
                    setContentView(webView)
                    webView.loadUrl("http://127.0.0.1:$port/")
                } else {
                    (findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as? TextView)
                        ?.text = "Failed to start the local server."
                }
            }
        }.start()
    }

    private fun openExternallyIfNeeded(uri: Uri): Boolean {
        val host = uri.host ?: return false
        if (host == "127.0.0.1" || host == "localhost") return false
        return try {
            startActivity(Intent(Intent.ACTION_VIEW, uri))
            true
        } catch (e: Exception) {
            false
        }
    }

    /** Lets the web Settings screen switch the floating button on/off. */
    inner class FloatingBridge {
        @JavascriptInterface
        fun isEnabled(): Boolean = FloatingPrefs.enabled(this@MainActivity)

        @JavascriptInterface
        fun setEnabled(enabled: Boolean) {
            runOnUiThread { setFloatingEnabled(enabled) }
        }

        /** เทอร์มินัล: มีสิทธิ์เข้าถึงไฟล์ในเครื่อง (/sdcard) หรือยัง */
        @JavascriptInterface
        fun hasStorageAccess(): Boolean = storageGranted()

        /** เปิดหน้าตั้งค่าให้ผู้ใช้อนุญาตการเข้าถึงไฟล์ */
        @JavascriptInterface
        fun requestStorageAccess() {
            runOnUiThread { askStorageAccess() }
        }
    }

    private fun storageGranted(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            android.os.Environment.isExternalStorageManager()
        } else {
            checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
        }

    private fun askStorageAccess() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            try {
                startActivity(
                    Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:$packageName"))
                )
            } catch (_: Exception) {
                try {
                    startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
                } catch (_: Exception) { }
            }
        } else {
            requestPermissions(
                arrayOf(
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE
                ),
                2
            )
        }
    }

    private fun setFloatingEnabled(enabled: Boolean) {
        FloatingPrefs.set(this, enabled)
        if (!enabled) {
            stopService(Intent(this, FloatingChatService::class.java))
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && !Settings.canDrawOverlays(this)) {
            try {
                startActivityForResult(
                    Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:$packageName")),
                    REQUEST_OVERLAY
                )
            } catch (_: Exception) { }
        } else {
            startFloatingChat()
        }
    }

    override fun onResume() {
        super.onResume()
        FloatingChatService.setAppInForeground(true)
    }

    override fun onStop() {
        super.onStop()
        FloatingChatService.setAppInForeground(false)
    }

    private fun startFloatingChat() {
        if (!FloatingPrefs.enabled(this)) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && !Settings.canDrawOverlays(this)) return
        val intent = Intent(this, FloatingChatService::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) startForegroundService(intent) else startService(intent)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == REQUEST_OVERLAY) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M || Settings.canDrawOverlays(this)) {
                startFloatingChat()
            }
        } else if (requestCode == REQUEST_FILE) {
            fileCallback?.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(resultCode, data))
            fileCallback = null
        } else {
            @Suppress("DEPRECATION")
            super.onActivityResult(requestCode, resultCode, data)
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (::webView.isInitialized && webView.canGoBack()) {
            webView.goBack()
        } else {
            // Keep the server running in the background instead of finishing the app.
            moveTaskToBack(true)
        }
    }

    companion object {
        private const val REQUEST_FILE = 42
        private const val REQUEST_OVERLAY = 43
    }
}
