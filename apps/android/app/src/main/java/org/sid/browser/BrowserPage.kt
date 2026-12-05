package org.sid.browser

import android.content.Context
import android.graphics.Bitmap
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import uniffi.sid_mobile.allowedPageAddress

internal fun createPage(
    context: Context,
    tabId: ULong,
    changed: (ULong, WebView, Boolean) -> Unit,
    finished: (ULong, WebView) -> Unit,
): WebView = WebView(context).apply {
    settings.javaScriptEnabled = true
    settings.domStorageEnabled = true
    settings.allowFileAccess = false
    settings.allowContentAccess = false
    settings.setSupportMultipleWindows(false)
    settings.javaScriptCanOpenWindowsAutomatically = false

    webViewClient = object : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
            request.isForMainFrame && !allowedPageAddress(request.url.toString())

        override fun onPageStarted(view: WebView, url: String, icon: Bitmap?) = changed(tabId, view, true)
        override fun onPageFinished(view: WebView, url: String) {
            changed(tabId, view, false)
            finished(tabId, view)
        }
        override fun doUpdateVisitedHistory(view: WebView, url: String, reload: Boolean) =
            changed(tabId, view, view.progress < 100)

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame) changed(tabId, view, false)
        }
    }
    webChromeClient = object : WebChromeClient() {
        override fun onReceivedTitle(view: WebView, title: String) = changed(tabId, view, view.progress < 100)
    }
}
