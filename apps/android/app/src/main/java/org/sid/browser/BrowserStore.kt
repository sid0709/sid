package org.sid.browser

import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewFeature
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.sid.browser.ui.LinkTarget
import uniffi.sid_mobile.MobileBrowser
import uniffi.sid_mobile.MobileDownloads
import uniffi.sid_mobile.MobileHttps
import uniffi.sid_mobile.MobileLibrary
import uniffi.sid_mobile.MobileSettings
import uniffi.sid_mobile.MobileShields
import uniffi.sid_mobile.MobileState
import uniffi.sid_mobile.MobileTheme
import uniffi.sid_mobile.MobileSync
import uniffi.sid_mobile.SyncException
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage

/**
 * The browser's state holder. Rust owns the tabs, bookmarks, history and settings (the bridge objects
 * below); this class owns one web view per tab and turns what they report into Compose state.
 */
internal class BrowserStore(val activity: ComponentActivity) {
    private val preferences = activity.getSharedPreferences("sid", Context.MODE_PRIVATE)

    val browser = MobileBrowser(preferences.getString("session", "").orEmpty())
    val library = BrowserLibrary.get(activity)
    val shields = MobileShields(File(activity.filesDir, "shields").apply { mkdirs() }.path)
    val https = MobileHttps()
    val downloadList = MobileDownloads(File(activity.filesDir, "downloads.json").path)
    val account = AndroidAccount.get(activity)
    val sync = MobileSync().apply { account?.let { setAccount(it.bridge) } }

    /** What only the activity can do; set by it right after this is made. */
    var platform: Platform? = null

    /** Private tabs need WebView profiles; without them there are no private tabs at all. */
    val privateSupported: Boolean = try {
        WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)
    } catch (error: RuntimeException) {
        false
    }

    // Compose state.
    var state: MobileState by mutableStateOf(browser.state())
        private set
    var settings: MobileSettings by mutableStateOf(library.settings())
        private set
    var libraryVersion by mutableIntStateOf(0)
        private set
    var downloadsVersion by mutableIntStateOf(0)
        private set
    var settingsVersion by mutableIntStateOf(0)
        private set
    val previews = mutableStateMapOf<ULong, Bitmap>()
    val progress = mutableStateMapOf<ULong, Int>()
    val certificateErrors = mutableStateMapOf<ULong, Boolean>()
    val pageGeneration = mutableStateMapOf<ULong, Int>()
    var customView: View? by mutableStateOf(null)
        private set
    var linkTarget: LinkTarget? by mutableStateOf(null)
    var accountInboxRequested by mutableStateOf(false)
    private var customViewCallback: WebChromeClient.CustomViewCallback? = null

    /** One web view per tab, made when the tab is first shown and kept until it closes. */
    val pages = HashMap<ULong, PageView>()
    private var savedSession = ""

    val host = StoreHost(this)
    val actions = PageActions(this)
    val permissions = PermissionBroker(activity, library, { platform }, { libraryChanged() })
    val downloads = DownloadsController(
        activity, downloadList, activity.lifecycleScope,
        { downloadsVersion++ },
        { id, argument -> toast(id, argument) },
    )
    private val updater = ShieldsUpdater(shields, activity.lifecycleScope) { settingsVersion++ }

    val listsUpdating: Boolean get() = updater.updating

    init {
        refresh()
        downloads.start()
        updater.start()
        if (account != null) {
            activity.lifecycleScope.launch {
                account.state.map { it.libraryRevision }.distinctUntilChanged().drop(1).collect { libraryChanged() }
            }
            activity.lifecycleScope.launch {
                activity.repeatOnLifecycle(Lifecycle.State.STARTED) {
                    while (isActive) {
                        try {
                            syncAccountNow()
                        } catch (_: SyncException) {
                            // The next foreground tick or worker can retry a transient failure.
                        }
                        delay(45_000)
                    }
                }
            }
        }
    }

    suspend fun syncAccountNow() {
        if (state.privateMode) return
        val tabs = browser.syncTabs()
        withContext(Dispatchers.IO) { account?.sync(tabs) }
    }

    fun toast(@StringRes id: Int, argument: String = "") {
        Toast.makeText(activity, activity.getString(id, argument), Toast.LENGTH_SHORT).show()
    }

    fun toastText(text: String) {
        Toast.makeText(activity, text, Toast.LENGTH_SHORT).show()
    }

    /** Whether the app draws dark now (the person's choice, or the system's). */
    fun isDark(): Boolean = when (settings.theme) {
        MobileTheme.DARK -> true
        MobileTheme.LIGHT -> false
        MobileTheme.SYSTEM ->
            (activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    }

    /** Whether the device has a network that reaches the internet. */
    fun isOnline(): Boolean {
        val manager = activity.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return true
        val network = manager.activeNetwork ?: return false
        val capabilities = manager.getNetworkCapabilities(network) ?: return false
        return capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
    }

    // Tabs ------------------------------------------------------------------------------------

    fun activePage(): PageView? = state.active?.let { tab -> pages[tab.id] }

    /** Requests the blocker stopped on the page in front. */
    fun blockedCount(): Int = activePage()?.blocked?.get() ?: 0

    /** Reads the model again, makes sure the tab in front has a web view, and saves the session. */
    fun refresh() {
        var next = browser.state()
        var tries = 0
        while (tries < 4) {
            tries++
            val active = next.active ?: break
            val existing = pages[active.id]
            if (existing != null && !existing.destroyed) break
            if (ensurePage(active.id, active.address, active.`private`, active.isStartPage) != null) break
            // A private page that cannot have its own profile is never shown in the regular one.
            browser.close(active.id)
            toast(R.string.browser_private_unavailable)
            next = browser.state()
        }
        state = next
        account?.privateMode = next.privateMode
        val session = browser.session()
        if (session != savedSession) {
            savedSession = session
            preferences.edit().putString("session", session).apply()
        }
    }

    private fun ensurePage(id: ULong, address: String, inPrivate: Boolean, isStart: Boolean): PageView? {
        val existing = pages[id]
        if (existing != null && !existing.destroyed) return existing
        val page = PageFactory.create(activity, id, inPrivate, host, settings.blockThirdPartyCookies) ?: return null
        pages[id] = page
        pageGeneration[id] = (pageGeneration[id] ?: 0) + 1
        if (!isStart) load(page, address)
        return page
    }

    /** Loads an address in a tab's page: HTTPS first, the site's user agent, no error page in the way. */
    fun load(page: PageView, address: String) {
        page.errorAddress = null
        val secure = https.upgrade(page.tabId, address, settings.httpsOnly)
        page.lastUpgrade = secure
        val target = secure ?: address
        host.applyAgent(page, library.usesDesktopSite(target))
        page.pageUrl = target
        page.webView.loadUrl(target)
    }

    fun openTab(address: String = "", inPrivate: Boolean = state.privateMode, background: Boolean = false): ULong? {
        if (inPrivate && !privateSupported) {
            toast(R.string.browser_private_unavailable)
            return null
        }
        capturePreview()
        val id = browser.open(address, inPrivate, background)
        if (background && isWebPage(address)) ensurePage(id, address, inPrivate, false)
        refresh()
        return id
    }

    fun selectTab(id: ULong) {
        capturePreview()
        actions.closeFind()
        browser.select(id)
        refresh()
    }

    fun closeTab(id: ULong) {
        val wasPrivate = pages[id]?.isPrivate ?: state.tabs.firstOrNull { tab -> tab.id == id }?.`private` ?: false
        discard(id)
        browser.close(id)
        refresh()
        if (wasPrivate && state.privateCount == 0u) dropPrivateProfile()
    }

    /** Closes every tab of the set in front (a regular set keeps one new tab). */
    fun closeAllTabs() {
        val wasPrivate = state.privateMode
        state.tabs.map { tab -> tab.id }.forEach { id -> discard(id) }
        browser.closeAll(wasPrivate)
        refresh()
        if (wasPrivate) dropPrivateProfile()
    }

    fun reopenClosedTab(index: UInt) {
        browser.reopenClosedAt(index) ?: return
        refresh()
    }

    fun setPrivateMode(on: Boolean) {
        if (on && !privateSupported) return
        capturePreview()
        actions.closeFind()
        browser.setPrivateMode(on)
        refresh()
    }

    fun moveTab(id: ULong, before: ULong) {
        browser.moveBefore(id, before)
        refresh()
    }

    private fun discard(id: ULong) {
        if (state.active?.id == id) actions.closeFind()
        pages.remove(id)?.let { page ->
            permissions.cancel(page)
            destroy(page)
        }
        previews.remove(id)
        progress.remove(id)
        certificateErrors.remove(id)
        pageGeneration.remove(id)
        https.forgetTab(id)
    }

    /** The web view of a page whose process ended is dropped; the tab gets a new one when it is shown. */
    fun discardPage(page: PageView) {
        if (pages[page.tabId] === page) pages.remove(page.tabId)
        permissions.cancel(page)
        destroy(page)
    }

    private fun destroy(page: PageView) {
        page.destroyed = true
        (page.container.parent as? ViewGroup)?.removeView(page.container)
        page.webView.stopLoading()
        page.webView.webViewClient = WebViewClient()
        page.webView.webChromeClient = null
        page.webView.destroy()
    }

    /** The last private tab is gone: its WebView profile (cookies, storage, cache) goes with it. */
    private fun dropPrivateProfile() {
        if (!privateSupported) return
        try {
            ProfileStore.getInstance().deleteProfile(PageFactory.PRIVATE_PROFILE)
        } catch (error: RuntimeException) {
            clearPrivateProfile()
        }
    }

    private fun clearPrivateProfile() {
        try {
            val profile = ProfileStore.getInstance().getProfile(PageFactory.PRIVATE_PROFILE) ?: return
            profile.cookieManager.removeAllCookies(null)
            profile.webStorage.deleteAllData()
            profile.geolocationPermissions.clearAll()
        } catch (error: RuntimeException) {
            // Nothing more can be done: the next private tab starts with what is left.
        }
    }

    fun capturePreview() {
        val tab = state.active ?: return
        val page = pages[tab.id] ?: return
        if (tab.isStartPage && !tab.loading) {
            previews.remove(tab.id)
            return
        }
        PreviewCache.capture(page.webView)?.let { bitmap -> previews[tab.id] = bitmap }
    }

    // Navigation ---------------------------------------------------------------------------------

    /** Text typed in the address bar: an address or a search with the chosen engine. */
    fun navigate(input: String) {
        val tab = state.active ?: return
        val address = library.addressFor(input, tab.`private`)
        if (!isWebPage(address)) return
        openInActive(address)
    }

    fun openInActive(address: String) {
        val tab = state.active
        if (tab == null) {
            openTab(address)
            return
        }
        val page = pages[tab.id] ?: return
        // Show the page's own view at once, before the engine reports the load.
        browser.committed(tab.id, address, "", true, tab.canGoBack, tab.canGoForward)
        load(page, address)
        refresh()
    }

    /** A link from another app: in the start page tab if that is in front, else in a new regular tab. */
    fun openExternal(address: String) {
        val tab = state.active
        if (tab != null && tab.isStartPage && !tab.`private`) openInActive(address) else openTab(address, inPrivate = false)
    }

    /** Text from another app: an address opens, anything else is searched for. */
    fun openExternalText(text: String) {
        val address = library.addressFor(text.trim(), false)
        if (isWebPage(address)) openExternal(address)
    }

    fun goBack() {
        val view = activePage()?.webView ?: return
        if (view.canGoBack()) view.goBack()
    }

    fun goForward() {
        val view = activePage()?.webView ?: return
        if (view.canGoForward()) view.goForward()
    }

    fun reloadOrStop() {
        val tab = state.active ?: return
        val page = pages[tab.id] ?: return
        if (tab.loading) {
            page.webView.stopLoading()
            page.container.isRefreshing = false
            progress.remove(tab.id)
            host.pageChanged(page, false)
        } else {
            reload(page)
        }
    }

    /** An error page cannot be reloaded (it is a page of its own): the address it stands for is asked for again. */
    fun reload(page: PageView) {
        val failed = page.errorAddress
        if (failed != null) load(page, failed) else page.webView.reload()
    }

    // Full screen video -----------------------------------------------------------------------------

    fun enterCustomView(view: View, callback: WebChromeClient.CustomViewCallback) {
        if (customView != null) {
            callback.onCustomViewHidden()
            return
        }
        customView = view
        customViewCallback = callback
        platform?.setFullscreen(true)
    }

    fun leaveCustomView() {
        if (customView == null) return
        val callback = customViewCallback
        customView = null
        customViewCallback = null
        platform?.setFullscreen(false)
        callback?.onCustomViewHidden()
    }

    // What the screens may call (the contract) ------------------------------------------------------

    fun libraryChanged() {
        libraryVersion++
    }

    fun applySettings(settings: MobileSettings) {
        library.updateSettings(settings)
        this.settings = library.settings()
        for (page in pages.values) {
            CookieManager.getInstance().setAcceptThirdPartyCookies(page.webView, !this.settings.blockThirdPartyCookies)
            val address = page.webView.url
            if (address != null) page.webView.settings.textZoom = library.textSize(address).toInt()
        }
        settingsVersion++
    }

    fun clearBrowsingData(history: Boolean, siteData: Boolean, cache: Boolean) {
        if (history) {
            library.clearHistory(null)
            libraryChanged()
        }
        if (siteData) {
            CookieManager.getInstance().removeAllCookies(null)
            CookieManager.getInstance().flush()
            WebStorage.getInstance().deleteAllData()
        }
        if (cache) {
            // The cache belongs to the profile, not to a page: any web view of it can clear it.
            val view = WebView(activity)
            view.clearCache(true)
            view.destroy()
        }
    }

    fun setShieldsEnabled(enabled: Boolean) {
        shields.setEnabled(enabled)
        settingsVersion++
        activePage()?.let { page -> reload(page) }
    }

    fun setSiteBlocking(address: String, blocks: Boolean) {
        shields.setSiteBlocking(address, blocks)
        settingsVersion++
        val tab = state.active ?: return
        if (displayHost(tab.address) == displayHost(address)) pages[tab.id]?.let { page -> reload(page) }
    }

    fun updateListsNow() = updater.updateNow()

    fun openDownload(id: String) = downloads.open(id)

    fun cancelDownload(id: String) = downloads.cancel(id)

    fun deleteDownload(id: String) = downloads.delete(id)

    fun clearFinishedDownloads() = downloads.clearFinished()

    // Life of the activity ------------------------------------------------------------------------

    fun resumed() {
        updater.updateIfDue()
    }

    fun dispose() {
        downloads.dispose()
        pages.values.toList().forEach { page -> destroy(page) }
        pages.clear()
        browser.destroy()
        shields.destroy()
        https.destroy()
        downloadList.destroy()
        sync.destroy()
    }
}

/** The UI and WorkManager edit the same regular-profile library, even across Activity restarts. */
internal object BrowserLibrary {
    private var instance: MobileLibrary? = null

    @Synchronized
    fun get(context: Context): MobileLibrary = instance ?: MobileLibrary(File(context.filesDir, "library.json").path)
        .also { instance = it }
}
