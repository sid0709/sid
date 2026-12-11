package org.sid.browser

import android.net.Uri
import android.webkit.CookieManager
import android.webkit.URLUtil
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.lifecycleScope
import androidx.webkit.WebViewCompat
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.sid_mobile.MobileDownloadWarning
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.downloadWarning
import uniffi.sid_mobile.shareableLink

/** Where the find bar stands: the words, which match is shown (from 1) and how many there are. */
internal class FindState(val query: String, val ordinal: Int, val count: Int)

/** A download that waits for the person's word because the file may be harmful. */
internal class PendingDownload(val request: DownloadRequest, val warning: MobileDownloadWarning)

/** A bookmarks file another app handed over, waiting for the person's word. */
internal class PendingImport(val name: String, val html: String)

/** What the page menu and the sheets do to the page in front. */
internal class PageActions(private val store: BrowserStore) {
    var find: FindState? by mutableStateOf(null)
        private set
    var pendingDownload: PendingDownload? by mutableStateOf(null)
        private set
    var pendingImport: PendingImport? by mutableStateOf(null)
        private set

    /** Moves along the history of the page in front: negative goes back that many pages, positive forward. */
    fun goBy(offset: Int) {
        val view = store.activePage()?.webView ?: return
        if (view.canGoBackOrForward(offset)) view.goBackOrForward(offset)
    }

    // Find in page ----------------------------------------------------------------------------

    fun openFind() {
        val page = store.activePage() ?: return
        find = FindState("", 0, 0)
        page.webView.setFindListener { ordinal, count, _ ->
            val query = find?.query.orEmpty()
            find = FindState(query, if (count > 0) ordinal + 1 else 0, count)
        }
    }

    fun findQuery(text: String) {
        val view = store.activePage()?.webView ?: return
        find = FindState(text, 0, 0)
        if (text.isEmpty()) view.clearMatches() else view.findAllAsync(text)
    }

    fun findStep(forward: Boolean) {
        store.activePage()?.webView?.findNext(forward)
    }

    fun closeFind() {
        if (find == null) return
        val view = store.activePage()?.webView
        view?.clearMatches()
        view?.setFindListener(null)
        find = null
    }

    // The page in front -------------------------------------------------------------------------

    fun toggleDesktopSite() {
        val tab = store.state.active ?: return
        val page = store.pages[tab.id] ?: return
        val on = !store.library.usesDesktopSite(tab.address)
        store.library.setDesktopSite(tab.address, on)
        store.host.applyAgent(page, on)
        store.reload(page)
        store.libraryChanged()
    }

    fun setTextSize(percent: UInt) {
        val tab = store.state.active ?: return
        val page = store.pages[tab.id] ?: return
        store.library.setSiteTextSize(tab.address, percent)
        page.webView.settings.textZoom = percent.toInt()
        store.libraryChanged()
    }

    fun addToReadingList() {
        val tab = store.state.active ?: return
        val title = tab.title.ifEmpty { displayHost(tab.address) }
        if (store.library.addToReadingList(title, tab.address)) {
            store.libraryChanged()
            store.toast(R.string.browser_reading_added)
        } else {
            store.toast(R.string.browser_reading_exists)
        }
    }

    fun sharePage() {
        val tab = store.state.active ?: return
        ExternalIntents.share(store.activity, tab.title, tab.address, store.activity.getString(R.string.browser_share_title))
    }

    fun shareLink(address: String) {
        ExternalIntents.share(store.activity, "", address, store.activity.getString(R.string.browser_share_title))
    }

    fun openInOtherApp() {
        val tab = store.state.active ?: return
        ExternalIntents.openInOtherApp(store.activity, tab.address, store.activity.getString(R.string.browser_open_with_title))
    }

    /** Copies the link without its tracking parameters. */
    fun copyLink(address: String) {
        ExternalIntents.copy(store.activity, store.activity.getString(R.string.browser_link_label), shareableLink(address))
        store.toast(R.string.browser_copied)
    }

    /** Copies text as it is (the answer to a sum). */
    fun copyText(text: String) {
        ExternalIntents.copy(store.activity, store.activity.getString(R.string.browser_link_label), text)
        store.toast(R.string.browser_copied)
    }

    // Downloads -----------------------------------------------------------------------------------

    fun startDownload(page: PageView, url: String, userAgent: String, disposition: String, mimeType: String) {
        val name = URLUtil.guessFileName(url, disposition, mimeType)
        val agent = userAgent.ifBlank { page.webView.settings.userAgentString.orEmpty() }
        val request = DownloadRequest(url, agent, mimeType, cookieFor(page, url), name)
        val warning = downloadWarning(name, url)
        if (warning == null) store.downloads.begin(request) else pendingDownload = PendingDownload(request, warning)
    }

    fun downloadImage(url: String) {
        val page = store.activePage() ?: return
        startDownload(page, url, "", "", "")
    }

    fun confirmDownload() {
        val pending = pendingDownload ?: return
        pendingDownload = null
        store.downloads.begin(pending.request)
    }

    fun cancelPendingDownload() {
        pendingDownload = null
    }

    /** The cookies a download needs: those of the page's own profile (a private tab has its own jar). */
    private fun cookieFor(page: PageView, url: String): String? = try {
        if (page.isPrivate) {
            WebViewCompat.getProfile(page.webView).cookieManager.getCookie(url)
        } else {
            CookieManager.getInstance().getCookie(url)
        }
    } catch (error: RuntimeException) {
        null
    }

    // A bookmarks file from another app ----------------------------------------------------------------

    fun offerBookmarksFile(uri: Uri) {
        store.activity.lifecycleScope.launch {
            val html = withContext(Dispatchers.IO) { readFile(uri) }
            if (html == null || !html.contains("NETSCAPE-Bookmark-file", ignoreCase = true)) {
                store.toast(R.string.browser_file_unsupported)
                return@launch
            }
            val name = uri.lastPathSegment?.substringAfterLast('/')?.take(60).orEmpty()
            pendingImport = PendingImport(name.ifBlank { store.activity.getString(R.string.browser_import_source) }, html)
        }
    }

    fun confirmImport() {
        val pending = pendingImport ?: return
        pendingImport = null
        val result = store.library.importBookmarksHtml(pending.html, pending.name)
        store.libraryChanged()
        val added = result.added.toInt()
        store.toastText(store.activity.resources.getQuantityString(R.plurals.browser_import_added, added, added))
    }

    fun cancelImport() {
        pendingImport = null
    }

    private fun readFile(uri: Uri): String? = try {
        store.activity.contentResolver.openInputStream(uri)?.use { stream -> readAtMost(stream, MOST_FILE_BYTES) }
            ?.toString(Charsets.UTF_8)
    } catch (error: IOException) {
        null
    } catch (error: SecurityException) {
        null
    }

    private companion object {
        const val MOST_FILE_BYTES = 8 * 1024 * 1024
    }
}
