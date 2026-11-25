package app.cavecad.android

import android.annotation.SuppressLint
import android.content.Context
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebViewAssetLoader

/** The one WebView the app owns: the bundled CaveCAD web app in ?shell=app mode. */
object WebHost {
    const val START_URL = "https://appassets.androidplatform.net/index.html?shell=app"

    @SuppressLint("SetJavaScriptEnabled")
    fun create(context: Context): WebView {
        val loader = WebViewAssetLoader.Builder()
            .setDomain("appassets.androidplatform.net")
            .addPathHandler("/", WebViewAssetLoader.AssetsPathHandler(context))
            .build()
        if (BuildConfig.DEBUG) WebView.setWebContentsDebuggingEnabled(true)
        return WebView(context).apply {
            setBackgroundColor(0)
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                allowFileAccess = false
                allowContentAccess = false
                cacheMode = WebSettings.LOAD_NO_CACHE
                mediaPlaybackRequiresUserGesture = false
            }
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                    val resp = loader.shouldInterceptRequest(request.url) ?: return null
                    val headers = HashMap<String, String>(resp.responseHeaders ?: emptyMap())
                    headers["Cache-Control"] = "no-store"
                    val isWasm = request.url.path?.endsWith(".wasm") == true
                    // The loader's response carries no status code, so use the 3-argument form.
                    return WebResourceResponse(if (isWasm) "application/wasm" else resp.mimeType, resp.encoding, resp.data)
                        .also { it.responseHeaders = headers }
                }
            }
        }
    }

    fun load(web: WebView) = web.loadUrl(START_URL)
}
