package org.sid.browser

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.view.View
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import java.net.URISyntaxException
import java.util.concurrent.atomic.AtomicInteger
import org.sid.browser.ui.LinkTarget
import uniffi.sid_mobile.errorPageHtml
import uniffi.sid_mobile.isWebPage
import uniffi.sid_mobile.requestKind

/** The store's side of what the web view clients ask for. */
internal class StoreHost(private val store: BrowserStore) : PageHost {
    override val httpsOnly: Boolean get() = store.settings.httpsOnly

    /** Requests the blocker stopped since the app started, over the tabs that are not private: what the new tab page shows. */
    var blockedThisSession by mutableIntStateOf(0)
        private set
    private val blockedTotal = AtomicInteger(0)

    private fun live(page: PageView): Boolean = !page.destroyed && store.pages[page.tabId] === page

    override fun pageChanged(page: PageView, loading: Boolean) {
        if (!live(page)) return
        val view = page.webView
        val address = view.url ?: return
        val title = view.title.orEmpty()
        store.browser.committed(page.tabId, address, title, loading, view.canGoBack(), view.canGoForward())
        store.refresh()
        // Some pages name themselves after the visit was recorded.
        if (!page.isPrivate && page.visit == address && title.isNotEmpty() && title != page.visitTitle) {
            page.visitTitle = title
            store.library.retitleVisit(title, address)
        }
    }

    override fun pageStarted(page: PageView, url: String) {
        if (!live(page)) return
        page.pageUrl = url
        page.blocked.set(0)
        page.visit = null
        page.visitTitle = ""
        if (url != page.errorAddress) store.certificateErrors.remove(page.tabId)
        page.webView.settings.textZoom = store.library.textSize(url).toInt()
        store.progress[page.tabId] = 5
        pageChanged(page, true)
    }

    override fun pageFinished(page: PageView, url: String) {
        if (!live(page)) return
        page.container.isRefreshing = false
        store.progress.remove(page.tabId)
        page.lastUpgrade = null
        pageChanged(page, false)
        val address = page.webView.url ?: url
        // A private tab leaves no visit, and an error page is not one.
        if (page.isPrivate || url == page.errorAddress || !isWebPage(address)) return
        val title = page.webView.title.orEmpty()
        if (store.library.recordVisit(title, address)) {
            page.visit = address
            page.visitTitle = title
            store.libraryChanged()
        }
    }

    override fun progressChanged(page: PageView, percent: Int) {
        if (!live(page)) return
        if (percent >= 100) {
            store.progress.remove(page.tabId)
            page.container.isRefreshing = false
        } else {
            store.progress[page.tabId] = percent
        }
    }

    override fun reload(page: PageView) {
        if (live(page)) store.reload(page)
    }

    override fun shouldBlock(page: PageView, request: WebResourceRequest): Boolean = try {
        val url = request.url.toString()
        val headers = request.requestHeaders
        val accept = headers?.get("Accept") ?: headers?.get("accept") ?: ""
        val kind = requestKind(url, accept, request.isForMainFrame)
        val blocked = store.shields.shouldBlock(url, page.pageUrl, kind)
        if (blocked) {
            page.blocked.incrementAndGet()
            // A private tab adds nothing to what the new tab page of the other tabs reports.
            if (!page.isPrivate) blockedThisSession = blockedTotal.incrementAndGet()
        }
        blocked
    } catch (error: RuntimeException) {
        // The bridge is gone (the app is closing): let the request through.
        false
    }

    override fun hidingScript(url: String): String? = try {
        store.shields.hidingScript(url)
    } catch (error: RuntimeException) {
        null
    }

    override fun upgrade(page: PageView, url: String): String? =
        store.https.upgrade(page.tabId, url, store.settings.httpsOnly)

    override fun wantsDesktop(url: String): Boolean = store.library.usesDesktopSite(url)

    override fun applyAgent(page: PageView, desktop: Boolean) {
        page.webView.settings.userAgentString = PageFactory.agentFor(store.activity, desktop)
        page.desktop = desktop
    }

    override fun loadFailed(page: PageView, failingUrl: String, code: Int, description: String) {
        if (!live(page)) return
        // A certificate error already has its page; the failure that follows it is the same one.
        if (code == WebErrors.FAILED_SSL_HANDSHAKE && page.errorAddress == failingUrl) return
        val kind = WebErrors.kind(code, store.isOnline())
        // An address that was asked for over HTTPS first and did not answer: offer the HTTP one once.
        val httpAddress = store.https.fallback(page.tabId, failingUrl)
        val proceed = httpAddress?.let { address -> store.https.offerHttp(page.tabId, address) }
        showError(page, failingUrl, kind, description, proceed)
    }

    override fun certificateRefused(page: PageView, failingUrl: String) {
        if (!live(page)) return
        store.certificateErrors[page.tabId] = true
        showError(page, failingUrl, ErrorKind.SecureConnection, "", null)
    }

    private fun showError(page: PageView, failingUrl: String, kind: ErrorKind, detail: String, proceed: String?) {
        val text = ErrorPages.text(store.activity, kind, detail, offersHttp = proceed != null)
        val html = errorPageHtml(text, failingUrl, proceed, store.isDark())
        page.errorAddress = failingUrl
        page.webView.loadDataWithBaseURL(failingUrl, html, "text/html", "UTF-8", failingUrl)
    }

    override fun openOutside(uri: Uri) {
        val scheme = uri.scheme?.lowercase().orEmpty()
        if (scheme in NEVER_OUTSIDE) return
        val intent = try {
            if (scheme == "intent") {
                // A link may carry any intent: keep only what a browser link may do.
                Intent.parseUri(uri.toString(), Intent.URI_INTENT_SCHEME).apply {
                    addCategory(Intent.CATEGORY_BROWSABLE)
                    component = null
                    selector = null
                }
            } else {
                Intent(Intent.ACTION_VIEW, uri)
            }
        } catch (error: URISyntaxException) {
            return
        }
        try {
            store.activity.startActivity(intent)
        } catch (error: ActivityNotFoundException) {
            // No app for it: nothing to show.
        }
    }

    override fun proceedOverHttp(page: PageView, link: String): Boolean {
        if (!store.https.isProceedLink(link)) return false
        val target = store.https.acceptHttp(page.tabId, link)
        if (target != null && live(page)) store.load(page, target)
        return true
    }

    override fun createWindow(page: PageView): WebView? {
        val id = store.openTab("", inPrivate = page.isPrivate, background = false) ?: return null
        val created = store.pages[id] ?: return null
        // Until the opener fills the window the tab counts as loading, so its start page does not show.
        store.browser.committed(id, "about:blank", "", true, false, false)
        store.refresh()
        return created.webView
    }

    override fun closeWindow(page: PageView) {
        page.webView.post { if (live(page)) store.closeTab(page.tabId) }
    }

    override fun permissionRequest(page: PageView, request: PermissionRequest) =
        store.permissions.request(page, request)

    override fun permissionCancelled(request: PermissionRequest) = store.permissions.cancel(request)

    override fun geolocationRequest(page: PageView, origin: String, callback: GeolocationPermissions.Callback) =
        store.permissions.geolocation(page, origin, callback)

    override fun geolocationCancelled(page: PageView) = store.permissions.cancel(page)

    override fun showCustomView(view: View, callback: WebChromeClient.CustomViewCallback) =
        store.enterCustomView(view, callback)

    override fun hideCustomView() = store.leaveCustomView()

    override fun chooseFiles(callback: ValueCallback<Array<Uri>>, params: WebChromeClient.FileChooserParams): Boolean =
        store.platform?.chooseFiles(callback, params) ?: false

    override fun download(page: PageView, url: String, userAgent: String, disposition: String, mimeType: String) =
        store.actions.startDownload(page, url, userAgent, disposition, mimeType)

    override fun longPress(page: PageView, target: LinkTarget) {
        if (live(page) && store.state.active?.id == page.tabId) store.linkTarget = target
    }

    override fun renderProcessGone(page: PageView): Boolean {
        store.discardPage(page)
        // The tab in front gets a new web view and asks for its address again.
        store.refresh()
        return true
    }

    private companion object {
        /** Links of these kinds are never handed to another app. */
        val NEVER_OUTSIDE = setOf("javascript", "data", "file", "content", "about", "blob", "ws", "wss", "http", "https")
    }
}
