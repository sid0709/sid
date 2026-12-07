package org.sid.browser

import android.net.Uri
import android.webkit.ValueCallback
import android.webkit.WebChromeClient

/** What only the activity can do for the store: ask the system for things and change the window. */
internal interface Platform {
    /** Asks for Android permissions; `done` runs when the person has answered (look at the results again). */
    fun requestPermissions(permissions: Array<String>, done: () -> Unit)

    /** Opens the system file picker for a page's file input. Returns whether it took over the callback. */
    fun chooseFiles(callback: ValueCallback<Array<Uri>>, params: WebChromeClient.FileChooserParams): Boolean

    /** Hides or shows the system bars (full screen video). */
    fun setFullscreen(on: Boolean)
}
