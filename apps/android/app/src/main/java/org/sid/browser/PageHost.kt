package org.sid.browser

import android.net.Uri
import android.view.View
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import org.sid.browser.ui.LinkTarget

/** What a tab's web view clients ask of the app. Implemented by [BrowserStore]; called on the main thread unless said. */
internal interface PageHost {
    /** Pages are asked for over HTTPS first. */
    val httpsOnly: Boolean

    /** The page's address, title, loading state or history changed. */
    fun pageChanged(page: PageView, loading: Boolean)

    /** A load of the main frame started. */
    fun pageStarted(page: PageView, url: String)

    /** A load of the main frame ended. */
    fun pageFinished(page: PageView, url: String)

    fun progressChanged(page: PageView, percent: Int)

    /** The pull-to-refresh gesture or a toolbar button asks for the page again. */
    fun reload(page: PageView)

    /** Whether the request is to be stopped. Called on a thread of the web view, not the main thread. */
    fun shouldBlock(page: PageView, request: WebResourceRequest): Boolean

    /** The script that hides what ads leave on the page, or null. */
    fun hidingScript(url: String): String?

    /** The HTTPS address to load in place of an HTTP one, or null. */
    fun upgrade(page: PageView, url: String): String?

    /** The page is to be asked for as a computer's (or a phone's) page: the address's site decides. */
    fun wantsDesktop(url: String): Boolean

    /** Applies the user agent for the mode to the page (the page is loaded again by the caller). */
    fun applyAgent(page: PageView, desktop: Boolean)

    /** A load of the main frame failed: shows the error page. */
    fun loadFailed(page: PageView, failingUrl: String, code: Int, description: String)

    /** The certificate of the main frame's site was refused. */
    fun certificateRefused(page: PageView, failingUrl: String)

    /** A link the page cannot show (mailto:, tel:, intent:, other apps' schemes). Only with a user gesture. */
    fun openOutside(uri: Uri)

    /** The address of a link on the proceed page was chosen: loads the HTTP address in the tab. */
    fun proceedOverHttp(page: PageView, link: String): Boolean

    /** A page opens a window: returns the web view for it (a new tab), or null to refuse. */
    fun createWindow(page: PageView): WebView?

    /** The page closes its own window (`window.close()`). */
    fun closeWindow(page: PageView)

    fun permissionRequest(page: PageView, request: PermissionRequest)

    fun permissionCancelled(request: PermissionRequest)

    fun geolocationRequest(page: PageView, origin: String, callback: GeolocationPermissions.Callback)

    fun geolocationCancelled(page: PageView)

    fun showCustomView(view: View, callback: WebChromeClient.CustomViewCallback)

    fun hideCustomView()

    fun chooseFiles(callback: ValueCallback<Array<Uri>>, params: WebChromeClient.FileChooserParams): Boolean

    fun download(page: PageView, url: String, userAgent: String, disposition: String, mimeType: String)

    /** A long press on a link or an image. */
    fun longPress(page: PageView, target: LinkTarget)

    /** The page's render process ended: the web view is dead. Returns whether it was handled. */
    fun renderProcessGone(page: PageView): Boolean
}
