package com.ryzex.dexai

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.IBinder
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.webkit.WebChromeClient
import android.webkit.WebSettings
import android.webkit.WebView
import android.widget.FrameLayout
import android.widget.TextView
import android.content.pm.ServiceInfo
import kotlin.math.min

/**
 * Floating AI chat overlay. It reuses the app's existing local web UI and Rust server.
 */
class FloatingChatService : Service() {
    private lateinit var wm: WindowManager
    private var bubble: TextView? = null
    private var panel: FrameLayout? = null
    private var webView: WebView? = null
    private var port: Int = -1
    private var panelMaximized = false
    private var bubbleParams: WindowManager.LayoutParams? = null
    @Volatile internal var appInForeground = false
    @Volatile private var destroyed = false

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        instance = this
        startAsForeground()
        wm = getSystemService(Context.WINDOW_SERVICE) as WindowManager
        Thread {
            port = NativeBridge.startServer(applicationContext)
            if (port > 0) android.os.Handler(mainLooper).post { showBubble() }
            else stopSelf()
        }.start()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            // From the notification button: close the floating button and keep it off until re-enabled.
            FloatingPrefs.set(this, false)
            stopSelf()
        }
        return START_STICKY
    }

    private fun startAsForeground() {
        val channelId = "ryzex_floating_chat"
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(channelId, "Floating AI chat", NotificationManager.IMPORTANCE_LOW))
        val stopIntent = android.app.PendingIntent.getService(
            this, 1,
            Intent(this, FloatingChatService::class.java).setAction(ACTION_STOP),
            android.app.PendingIntent.FLAG_IMMUTABLE or android.app.PendingIntent.FLAG_UPDATE_CURRENT
        )
        val notification = Notification.Builder(this, channelId)
            .setContentTitle("Ryzex DEX AI")
            .setContentText("Floating AI chat is available")
            .setSmallIcon(android.R.drawable.stat_notify_chat)
            .setOngoing(true)
            .addAction(
                Notification.Action.Builder(
                    android.graphics.drawable.Icon.createWithResource(this, android.R.drawable.ic_menu_close_clear_cancel),
                    "ปิดปุ่มลอย",
                    stopIntent
                ).build()
            )
            .build()
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(2, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else startForeground(2, notification)
    }

    private fun overlayType(): Int =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        else @Suppress("DEPRECATION") (WindowManager.LayoutParams.TYPE_PHONE)

    private fun showBubble() {
        if (destroyed || bubble != null || !android.provider.Settings.canDrawOverlays(this)) return
        val v = TextView(this).apply {
            text = "AI"
            textSize = 16f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
            typeface = Typeface.DEFAULT_BOLD
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Color.rgb(88, 101, 242))
                setStroke(dp(2), Color.WHITE)
            }
            elevation = dp(8).toFloat()
            isClickable = true
        }
        val p = WindowManager.LayoutParams(dp(58), dp(58), overlayType(),
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT).apply {
            gravity = Gravity.TOP or Gravity.START
            x = dp(12); y = dp(180)
        }
        v.setOnTouchListener(object : View.OnTouchListener {
            var downX = 0f; var downY = 0f; var startX = 0; var startY = 0; var moved = false
            override fun onTouch(view: View, event: MotionEvent): Boolean {
                when (event.action) {
                    MotionEvent.ACTION_DOWN -> {
                        downX = event.rawX; downY = event.rawY
                        startX = p.x; startY = p.y; moved = false
                        return true
                    }
                    MotionEvent.ACTION_MOVE -> {
                        val dx = (event.rawX - downX).toInt()
                        val dy = (event.rawY - downY).toInt()
                        if (kotlin.math.abs(dx) > dp(5) || kotlin.math.abs(dy) > dp(5)) moved = true
                        val bounds = resources.displayMetrics
                        p.x = (startX + dx).coerceIn(0, (bounds.widthPixels - dp(58)).coerceAtLeast(0))
                        p.y = (startY + dy).coerceIn(0, (bounds.heightPixels - dp(58)).coerceAtLeast(0))
                        try { wm.updateViewLayout(view, p) } catch (_: Exception) { }
                        return true
                    }
                    MotionEvent.ACTION_UP -> {
                        if (!moved) showPanel()
                        return true
                    }
                }
                return false
            }
        })
        try {
            wm.addView(v, p)
            bubble = v
            bubbleParams = p
            applyBubbleVisibility()
        } catch (_: Exception) { }
    }

    /** The bubble is for use over other apps; hide it while this app is on screen or the panel is open. */
    internal fun applyBubbleVisibility() {
        bubble?.visibility = if (panel != null || appInForeground) View.GONE else View.VISIBLE
    }

    private fun showPanel() {
        if (panel != null) return
        val root = FrameLayout(this).apply {
            background = GradientDrawable().apply {
                setColor(Color.rgb(20, 22, 28))
                cornerRadius = dp(18).toFloat()
                setStroke(dp(1), Color.rgb(75, 80, 95))
            }
            clipToOutline = true
        }
        val header = FrameLayout(this).apply { setBackgroundColor(Color.rgb(35, 39, 50)) }
        val title = TextView(this).apply {
            text = "Ryzex AI"
            setTextColor(Color.WHITE)
            textSize = 15f
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(14), 0, 0, 0)
        }
        header.addView(title, FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, dp(48), Gravity.START).apply { marginEnd = dp(144) })
        val minimize = TextView(this).apply {
            text = "—"
            textSize = 22f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
            setOnClickListener { hidePanel() }
        }
        header.addView(minimize, FrameLayout.LayoutParams(dp(48), dp(48), Gravity.END))
        val close = TextView(this).apply {
            text = "×"
            textSize = 25f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
            setOnClickListener { closeForGood() }
        }
        header.addView(close, FrameLayout.LayoutParams(dp(48), dp(48), Gravity.END).apply { rightMargin = dp(48) })
        // Toggle between the normal window and full screen: the chat list is cramped
        // in a window, so one tap gives it the whole screen.
        val maximize = TextView(this).apply {
            text = "□"
            textSize = 22f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
            setOnClickListener { toggleMaximize() }
        }
        header.addView(maximize, FrameLayout.LayoutParams(dp(48), dp(48), Gravity.END).apply { rightMargin = dp(96) })

        val wv = WebView(this).apply {
            setBackgroundColor(Color.rgb(15, 16, 18))
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            // Slightly smaller text so more of the conversation fits in the window.
            settings.textZoom = 90
            webChromeClient = WebChromeClient()
            // ?overlay=1 switches the web UI to a compact layout (see index.css).
            loadUrl("http://127.0.0.1:$port/?overlay=1")
        }
        webView = wv
        root.addView(header, FrameLayout.LayoutParams(-1, dp(48), Gravity.TOP))
        root.addView(wv, FrameLayout.LayoutParams(-1, -1).apply { topMargin = dp(48) })

        panelMaximized = false
        val metrics = resources.displayMetrics
        val width = min(metrics.widthPixels - dp(8), dp(560)).coerceAtLeast(dp(220))
        val availableHeight = (metrics.heightPixels - dp(48)).coerceAtLeast(dp(240))
        val height = min((availableHeight * 0.94f).toInt(), availableHeight).coerceAtLeast(dp(220))
        val params = WindowManager.LayoutParams(width, height, overlayType(),
            WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
            PixelFormat.TRANSLUCENT).apply {
            gravity = Gravity.CENTER
            softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
        }
        try {
            wm.addView(root, params)
            panel = root
            bubble?.visibility = View.GONE
        } catch (_: Exception) { wv.destroy(); webView = null }
    }

    private fun toggleMaximize() {
        val view = panel ?: return
        val p = view.layoutParams as? WindowManager.LayoutParams ?: return
        val metrics = resources.displayMetrics
        panelMaximized = !panelMaximized
        if (panelMaximized) {
            p.width = WindowManager.LayoutParams.MATCH_PARENT
            p.height = WindowManager.LayoutParams.MATCH_PARENT
        } else {
            val availableHeight = (metrics.heightPixels - dp(48)).coerceAtLeast(dp(240))
            p.width = min(metrics.widthPixels - dp(8), dp(560)).coerceAtLeast(dp(220))
            p.height = min((availableHeight * 0.94f).toInt(), availableHeight).coerceAtLeast(dp(220))
        }
        try { wm.updateViewLayout(view, p) } catch (_: Exception) { }
    }

    private fun hidePanel() {
        panel?.let { try { wm.removeView(it) } catch (_: Exception) { } }
        panel = null
        panelMaximized = false
        webView?.destroy()
        webView = null
        applyBubbleVisibility()
    }

    /** × in the panel: remove the floating chat completely and remember it, so it does not return on the next launch. */
    private fun closeForGood() {
        FloatingPrefs.set(this, false)
        android.widget.Toast.makeText(
            this,
            "ปิดปุ่มลอยแล้ว เปิดใหม่ได้ที่ ตั้งค่า > Roblox & หน้าตา",
            android.widget.Toast.LENGTH_LONG
        ).show()
        stopSelf()
    }

    override fun onDestroy() {
        destroyed = true
        if (instance === this) instance = null
        hidePanel()
        bubble?.let { try { wm.removeView(it) } catch (_: Exception) { } }
        bubble = null
        super.onDestroy()
    }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    companion object {
        const val ACTION_STOP = "com.ryzex.dexai.FLOATING_STOP"

        @Volatile private var instance: FloatingChatService? = null

        /** Called by MainActivity: true while the app is on screen (bubble hidden), false when it leaves. */
        fun setAppInForeground(inForeground: Boolean) {
            val s = instance ?: return
            android.os.Handler(s.mainLooper).post {
                s.appInForeground = inForeground
                s.applyBubbleVisibility()
            }
        }
    }
}
