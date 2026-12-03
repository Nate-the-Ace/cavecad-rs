package app.cavecad.android

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Bundle
import android.util.Log
import android.view.KeyEvent
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.core.content.ContextCompat

/**
 * CaveCAD in a web view, with the phone's hardware action keys passed to the page as `cave-hwkey` events
 * (detail { key, phase }). The page maps them to survey actions (apps/web/src/lib/hardware-keys.ts).
 *
 * Sonim sends PTT, SOS and Yellow as broadcasts; Camera and Focus arrive as ordinary key events. The broadcasts are
 * listened for only while this screen is showing, so the keys act on CaveCAD only while it is the active app.
 */
class MainActivity : android.app.Activity() {
    private lateinit var web: WebView
    private lateinit var ble: BleBridge
    private var receiverOn = false

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val (key, phase) = when (intent.action) {
                ACTION_PTT_DOWN -> "ptt" to "down"
                ACTION_PTT_UP -> "ptt" to "up"
                ACTION_SOS_DOWN -> "sos" to "down"
                ACTION_SOS_UP -> "sos" to "up"
                ACTION_YELLOW_DOWN -> "yellow" to "down"
                ACTION_YELLOW_UP -> "yellow" to "up"
                else -> return
            }
            sendKey(key, phase)
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        web = WebView(this)
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        }
        web.webViewClient = object : WebViewClient() {
            // The app's own files are served from assets under one https origin, with the right type for wasm.
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                val url = request.url
                if (url.host != HOST) return null
                val path = url.path?.trimStart('/')?.ifEmpty { "index.html" } ?: return null
                return try {
                    // the page's Bluetooth stand-in needs the native door defined before its own script runs
                    val stream = if (path == "index.html") {
                        val html = assets.open(path).bufferedReader().use { it.readText() }
                        java.io.ByteArrayInputStream(html.replaceFirst("<head>", "<head><script>${BleBridge.SHIM}</script>").toByteArray())
                    } else {
                        assets.open(path)
                    }
                    WebResourceResponse(mimeOf(path), if (isText(path)) "utf-8" else null, stream)
                } catch (e: java.io.IOException) {
                    WebResourceResponse("text/plain", "utf-8", 404, "Not found", emptyMap(), java.io.ByteArrayInputStream(ByteArray(0)))
                }
            }

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = request.url.host != HOST
        }
        ble = BleBridge(this, web)
        web.addJavascriptInterface(ble, "CaveNative")
        val missing = ble.neededPermissions().filter { checkSelfPermission(it) != android.content.pm.PackageManager.PERMISSION_GRANTED }
        if (missing.isNotEmpty()) requestPermissions(missing.toTypedArray(), 1)
        setContentView(web)
        web.loadUrl("https://$HOST/index.html")
    }

    override fun onResume() {
        super.onResume()
        if (!receiverOn) {
            val filter = IntentFilter().apply {
                addAction(ACTION_PTT_DOWN)
                addAction(ACTION_PTT_UP)
                addAction(ACTION_SOS_DOWN)
                addAction(ACTION_SOS_UP)
                addAction(ACTION_YELLOW_DOWN)
                addAction(ACTION_YELLOW_UP)
            }
            ContextCompat.registerReceiver(this, receiver, filter, ContextCompat.RECEIVER_EXPORTED)
            receiverOn = true
        }
        web.onResume()
    }

    override fun onPause() {
        if (receiverOn) {
            unregisterReceiver(receiver)
            receiverOn = false
        }
        web.onPause()
        super.onPause()
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        Log.d(TAG, "keyDown code=$keyCode scan=${event.scanCode} repeat=${event.repeatCount}")
        val key = keyName(keyCode) ?: return super.onKeyDown(keyCode, event)
        if (event.repeatCount == 0) sendKey(key, "down")
        return true
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        Log.d(TAG, "keyUp code=$keyCode scan=${event.scanCode}")
        val key = keyName(keyCode) ?: return super.onKeyUp(keyCode, event)
        sendKey(key, "up")
        return true
    }

    override fun onDestroy() {
        ble.close()
        super.onDestroy()
    }

    @Deprecated("Back goes back in the page first")
    override fun onBackPressed() {
        if (web.canGoBack()) web.goBack() else super.onBackPressed()
    }

    private fun sendKey(key: String, phase: String) {
        Log.d(TAG, "send $key $phase")
        // key and phase are fixed words from this file, never page or broadcast data, so they are safe to put in script
        web.post {
            web.evaluateJavascript(
                "window.dispatchEvent(new CustomEvent('cave-hwkey',{detail:{key:'$key',phase:'$phase'}}))",
                null,
            )
        }
    }

    private fun keyName(code: Int): String? = when (code) {
        KeyEvent.KEYCODE_CAMERA -> "camera"
        KeyEvent.KEYCODE_FOCUS -> "focus"
        else -> null
    }

    private fun isText(path: String) = path.endsWith(".html") || path.endsWith(".js") || path.endsWith(".css") || path.endsWith(".json") || path.endsWith(".svg")

    private fun mimeOf(path: String) = when (path.substringAfterLast('.', "")) {
        "html" -> "text/html"
        "js", "mjs" -> "text/javascript"
        "css" -> "text/css"
        "json" -> "application/json"
        "wasm" -> "application/wasm"
        "svg" -> "image/svg+xml"
        else -> "application/octet-stream"
    }

    companion object {
        private const val TAG = "CaveHwKey"
        private const val HOST = "appassets.cavecad.app"
        private const val ACTION_PTT_DOWN = "com.sonim.intent.action.PTT_KEY_DOWN"
        private const val ACTION_PTT_UP = "com.sonim.intent.action.PTT_KEY_UP"
        private const val ACTION_SOS_DOWN = "com.sonim.intent.action.SOS_KEY_DOWN"
        private const val ACTION_SOS_UP = "com.sonim.intent.action.SOS_KEY_UP"
        private const val ACTION_YELLOW_DOWN = "com.sonim.intent.action.YELLOW_KEY_DOWN"
        private const val ACTION_YELLOW_UP = "com.sonim.intent.action.YELLOW_KEY_UP"
    }
}
