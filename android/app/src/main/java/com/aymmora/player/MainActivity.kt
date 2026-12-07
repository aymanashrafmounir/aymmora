package com.aymmora.player

import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.view.WindowInsets
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.WindowCompat
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature

internal const val HOST = "sonora-albumaty.ayman-mogza206.workers.dev"
internal const val ORIGIN = "https://$HOST"
private const val ASSET_PATH = "/__android__/"
private const val HOME = "$ORIGIN${ASSET_PATH}index.html"

class MainActivity : ComponentActivity() {
    private lateinit var webView: WebView
    private var bridge: PlaybackBridge? = null
    private var filePicker: ValueCallback<Array<Uri>>? = null
    private val pickAudio = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val uri = result.data?.data?.takeIf { result.resultCode == RESULT_OK && it.scheme == "content" }
        filePicker?.onReceiveValue(uri?.let { arrayOf(it) })
        filePicker = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (BuildConfig.DEBUG) WebView.setWebContentsDebuggingEnabled(true)
        webView = WebView(this)
        val root = FrameLayout(this)
        val background = Color.rgb(13, 15, 18)
        root.setBackgroundColor(background)
        webView.setBackgroundColor(background)
        root.addView(webView)
        setContentView(root)
        if (Build.VERSION.SDK_INT >= 30) {
            WindowCompat.setDecorFitsSystemWindows(window, false)
            root.setOnApplyWindowInsetsListener { view, insets ->
                val bounds = insets.getInsets(
                    WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime()
                )
                view.setPadding(bounds.left, bounds.top, bounds.right, bounds.bottom)
                insets
            }
        }
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() = backToAppOrLauncher()
        })

        webView.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            setSupportMultipleWindows(false)
        }
        val assets = WebViewAssetLoader.Builder()
            .setDomain(HOST)
            .addPathHandler(ASSET_PATH, WebViewAssetLoader.AssetsPathHandler(this))
            .build()
        webView.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                val url = request.url
                if (url.scheme != "https" || url.host != HOST || !url.path.orEmpty().startsWith(ASSET_PATH)) {
                    return null
                }
                val response = assets.shouldInterceptRequest(url) ?: return missingAsset()
                if (url.path.orEmpty().endsWith(".wasm")) response.mimeType = "application/wasm"
                return response
            }

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                if (!request.isForMainFrame || isHome(request.url)) return false
                if (request.url.scheme == "https" && request.hasGesture()) {
                    try {
                        startActivity(Intent(Intent.ACTION_VIEW, request.url))
                    } catch (_: ActivityNotFoundException) {
                        // The device has no app that can open HTTPS links.
                    }
                }
                return true
            }

            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                finish()
                return true
            }
        }
        webView.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(
                webView: WebView,
                callback: ValueCallback<Array<Uri>>,
                params: FileChooserParams
            ): Boolean {
                filePicker?.onReceiveValue(null)
                filePicker = callback
                val picker = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                    putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("audio/*", "application/ogg"))
                }
                try {
                    pickAudio.launch(picker)
                } catch (_: ActivityNotFoundException) {
                    filePicker = null
                    callback.onReceiveValue(null)
                }
                return true
            }
        }

        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            val playback = PlaybackBridge(this)
            bridge = playback
            WebViewCompat.addWebMessageListener(webView, "AymmoraAndroid", setOf(ORIGIN)) { view, message, origin, main, reply ->
                if (main && origin.toString() == ORIGIN && view.url?.let { isHome(Uri.parse(it)) } == true) {
                    message.data?.let { playback.receive(it, reply) }
                }
            }
            webView.loadUrl(HOME)
        } else {
            webView.loadData(
                "<p>Update Android System WebView to use Aymmora.</p>", "text/html", "utf-8"
            )
        }
    }

    private fun backToAppOrLauncher() {
        webView.evaluateJavascript(
            "(() => { const dialog = [...document.querySelectorAll('dialog[open]')].at(-1); " +
                "if (!dialog) return false; " +
                "if (dialog.requestClose) dialog.requestClose(); " +
                "else if (dialog.dispatchEvent(new Event('cancel', { cancelable: true }))) dialog.close(); " +
                "return true; })()"
        ) { handled ->
            if (handled != "true") moveTaskToBack(true)
        }
    }

    override fun onDestroy() {
        filePicker?.onReceiveValue(null)
        bridge?.close()
        if (::webView.isInitialized) {
            (webView.parent as? FrameLayout)?.removeView(webView)
            webView.destroy()
        }
        super.onDestroy()
    }

    private fun missingAsset() = WebResourceResponse(
        "text/plain", "UTF-8", 404, "Not Found", emptyMap(), "Not found".byteInputStream()
    )

    private fun isHome(url: Uri) = url.buildUpon().fragment(null).build().toString() == HOME
}
