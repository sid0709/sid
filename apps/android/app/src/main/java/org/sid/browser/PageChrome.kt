package org.sid.browser

import android.net.Uri
import android.os.Message
import android.view.View
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView

/** The browser-chrome client of one tab: titles, progress, prompts, windows, full screen video. */
internal class PageChrome(private val page: PageView, private val host: PageHost) : WebChromeClient() {

    override fun onReceivedTitle(view: WebView, title: String?) {
        host.pageChanged(page, view.progress < 100)
    }

    override fun onProgressChanged(view: WebView, newProgress: Int) {
        host.progressChanged(page, newProgress)
    }

    override fun onPermissionRequest(request: PermissionRequest) {
        host.permissionRequest(page, request)
    }

    override fun onPermissionRequestCanceled(request: PermissionRequest) {
        host.permissionCancelled(request)
    }

    override fun onGeolocationPermissionsShowPrompt(origin: String, callback: GeolocationPermissions.Callback) {
        host.geolocationRequest(page, origin, callback)
    }

    override fun onGeolocationPermissionsHidePrompt() {
        host.geolocationCancelled(page)
    }

    override fun onShowFileChooser(
        webView: WebView,
        filePathCallback: ValueCallback<Array<Uri>>,
        fileChooserParams: WebChromeClient.FileChooserParams,
    ): Boolean = host.chooseFiles(filePathCallback, fileChooserParams)

    override fun onShowCustomView(view: View, callback: WebChromeClient.CustomViewCallback) {
        host.showCustomView(view, callback)
    }

    override fun onHideCustomView() {
        host.hideCustomView()
    }

    override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message): Boolean {
        if (!isUserGesture) return false
        val transport = resultMsg.obj as? WebView.WebViewTransport ?: return false
        val popup = host.createWindow(page) ?: return false
        transport.webView = popup
        resultMsg.sendToTarget()
        return true
    }

    override fun onCloseWindow(window: WebView) {
        host.closeWindow(page)
    }
}
