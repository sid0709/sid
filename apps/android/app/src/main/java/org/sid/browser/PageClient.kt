package org.sid.browser

import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import java.io.ByteArrayInputStream

/** The navigation client of one tab: what loads, what is stopped, what fails. */
internal class PageClient(private val page: PageView, private val host: PageHost) : WebViewClient() {

    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
        val uri = request.url
        val url = uri.toString()
        if (host.proceedOverHttp(page, url)) return true
        val scheme = uri.scheme?.lowercase()
        if (scheme != "http" && scheme != "https") {
            // mailto:, tel:, intent: and other apps' links: only when a person asked for it by touching.
            if (request.isForMainFrame && request.hasGesture()) host.openOutside(uri)
            return true
        }
        if (!request.isForMainFrame) return false
        page.errorAddress = null
        val secure = if (scheme == "http") host.upgrade(page, url) else null
        val upgraded = secure != null && secure != page.lastUpgrade
        val target = if (upgraded) secure.orEmpty() else url
        val desktop = host.wantsDesktop(target)
        if (upgraded || desktop != page.desktop) {
            if (upgraded) page.lastUpgrade = target
            host.applyAgent(page, desktop)
            view.loadUrl(target)
            return true
        }
        return false
    }

    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
        if (request.isForMainFrame) return null
        return if (host.shouldBlock(page, request)) {
            WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(ByteArray(0)))
        } else {
            null
        }
    }

    override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
        page.started = url
        if (url != page.errorAddress) page.errorAddress = null
        host.pageStarted(page, url)
        host.hidingScript(url)?.let { script -> view.evaluateJavascript(script, null) }
    }

    override fun onPageFinished(view: WebView, url: String) {
        host.pageFinished(page, url)
        host.hidingScript(url)?.let { script -> view.evaluateJavascript(script, null) }
    }

    override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
        host.pageChanged(page, view.progress < 100)
    }

    override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
        if (!request.isForMainFrame) return
        host.loadFailed(page, request.url.toString(), error.errorCode, error.description?.toString().orEmpty())
    }

    override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
        // No way past a certificate error: the safe default.
        handler.cancel()
        val failing = error.url.orEmpty()
        if (sameHost(failing, page.started)) host.certificateRefused(page, failing)
    }

    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean =
        host.renderProcessGone(page)

    private fun sameHost(first: String, second: String): Boolean {
        val one = Uri.parse(first).host ?: return false
        return one.equals(Uri.parse(second).host, ignoreCase = true)
    }
}
