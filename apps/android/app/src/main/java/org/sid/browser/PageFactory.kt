package org.sid.browser

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebSettings
import android.webkit.WebView
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import androidx.webkit.WebViewCompat
import org.sid.browser.ui.LinkTarget
import uniffi.sid_mobile.allowedPageAddress

/** Makes the web view of a tab and wires its clients. */
internal object PageFactory {
    /** The name of the WebView profile all private tabs share. It is deleted when the last one closes. */
    const val PRIVATE_PROFILE = "private"

    /**
     * A new page for the tab, or null when a private page cannot get its own profile (it must never
     * fall back to the regular one).
     */
    @SuppressLint("SetJavaScriptEnabled", "ClickableViewAccessibility")
    fun create(activity: Activity, tabId: ULong, inPrivate: Boolean, host: PageHost, blockThirdParty: Boolean): PageView? {
        val webView = WebView(activity)
        if (inPrivate) {
            try {
                WebViewCompat.setProfile(webView, PRIVATE_PROFILE)
            } catch (error: RuntimeException) {
                webView.destroy()
                return null
            }
        }
        val container = SwipeRefreshLayout(activity)
        container.addView(
            webView,
            ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT),
        )
        val page = PageView(tabId, inPrivate, webView, container)

        val settings = webView.settings
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        settings.setSupportMultipleWindows(true)
        settings.javaScriptCanOpenWindowsAutomatically = false
        settings.useWideViewPort = true
        settings.loadWithOverviewMode = true
        settings.setSupportZoom(true)
        settings.builtInZoomControls = true
        settings.displayZoomControls = false

        webView.webViewClient = PageClient(page, host)
        webView.webChromeClient = PageChrome(page, host)
        webView.setDownloadListener { url, userAgent, disposition, mimeType, _ ->
            host.download(page, url, userAgent, disposition, mimeType)
        }
        webView.setOnLongClickListener { view -> longPressed(view as WebView, page, host) }
        container.setOnRefreshListener { host.reload(page) }
        container.setOnChildScrollUpCallback { _, _ -> webView.scrollY > 0 }
        CookieManager.getInstance().setAcceptThirdPartyCookies(webView, !blockThirdParty)
        return page
    }

    /** The user agent for the mode: the WebView's own, or the same with the phone parts of it replaced. */
    fun agentFor(activity: Activity, desktop: Boolean): String? =
        if (desktop) DesktopAgent.from(WebSettings.getDefaultUserAgent(activity)) else null

    private fun longPressed(view: WebView, page: PageView, host: PageHost): Boolean {
        val result = view.hitTestResult
        val extra = result.extra
        when (result.type) {
            WebView.HitTestResult.SRC_ANCHOR_TYPE -> {
                if (extra == null || !allowedPageAddress(extra)) return false
                host.longPress(page, LinkTarget(linkUrl = extra, imageUrl = null))
            }
            WebView.HitTestResult.IMAGE_TYPE -> {
                if (extra == null || !allowedPageAddress(extra)) return false
                host.longPress(page, LinkTarget(linkUrl = null, imageUrl = extra))
            }
            WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE -> {
                if (extra == null || !allowedPageAddress(extra)) return false
                // The extra is the image; the link it sits in comes from the focused node.
                val handler = Handler(Looper.getMainLooper()) { message ->
                    val link = message.data?.getString("url")?.takeIf { allowedPageAddress(it) }
                    host.longPress(page, LinkTarget(linkUrl = link, imageUrl = extra))
                    true
                }
                view.requestFocusNodeHref(handler.obtainMessage())
            }
            else -> return false
        }
        return true
    }
}
