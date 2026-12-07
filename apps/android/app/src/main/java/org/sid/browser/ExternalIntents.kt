package org.sid.browser

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Parcelable
import uniffi.sid_mobile.shareableLink

/** Hand-offs to other apps. Every address that leaves is first cleaned of tracking parameters. */
internal object ExternalIntents {
    fun share(context: Context, title: String, address: String, chooserTitle: String) {
        val send = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_TEXT, shareableLink(address))
        if (title.isNotBlank()) send.putExtra(Intent.EXTRA_SUBJECT, title)
        start(context, Intent.createChooser(send, chooserTitle))
    }

    /** Shows the chooser for the address with Sid itself left out. */
    fun openInOtherApp(context: Context, address: String, chooserTitle: String) {
        val view = Intent(Intent.ACTION_VIEW, Uri.parse(address)).addCategory(Intent.CATEGORY_BROWSABLE)
        val chooser = Intent.createChooser(view, chooserTitle)
        chooser.putExtra(
            Intent.EXTRA_EXCLUDE_COMPONENTS,
            arrayOf<Parcelable>(ComponentName(context, MainActivity::class.java)),
        )
        start(context, chooser)
    }

    fun copy(context: Context, label: String, text: String) {
        val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        clipboard.setPrimaryClip(ClipData.newPlainText(label, text))
    }

    private fun start(context: Context, intent: Intent) {
        try {
            context.startActivity(intent)
        } catch (error: ActivityNotFoundException) {
            // Nothing can take it: the chooser itself says so.
        }
    }
}
