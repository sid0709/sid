package org.sid.browser

import android.app.SearchManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import org.sid.browser.ui.BrowserApp

/** The one activity: it owns the permission and file launchers and routes the intents other apps send. */
class MainActivity : ComponentActivity() {
    private var store: BrowserStore? = null
    private var permissionsDone: (() -> Unit)? = null
    private var fileCallback: ValueCallback<Array<Uri>>? = null

    private val permissionLauncher =
        registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
            val done = permissionsDone
            permissionsDone = null
            done?.invoke()
        }

    private val fileLauncher =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            val callback = fileCallback
            fileCallback = null
            callback?.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(result.resultCode, result.data))
        }

    private val platform = object : Platform {
        override fun requestPermissions(permissions: Array<String>, done: () -> Unit) {
            permissionsDone = done
            permissionLauncher.launch(permissions)
        }

        override fun chooseFiles(callback: ValueCallback<Array<Uri>>, params: WebChromeClient.FileChooserParams): Boolean {
            // Only one picker at a time: the page that asked before gets "nothing chosen".
            fileCallback?.onReceiveValue(null)
            fileCallback = callback
            try {
                fileLauncher.launch(params.createIntent())
            } catch (error: ActivityNotFoundException) {
                fileCallback = null
                callback.onReceiveValue(null)
            }
            return true
        }

        override fun setFullscreen(on: Boolean) {
            val controller = WindowCompat.getInsetsController(window, window.decorView)
            if (on) {
                controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                controller.hide(WindowInsetsCompat.Type.systemBars())
            } else {
                controller.show(WindowInsetsCompat.Type.systemBars())
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val created = BrowserStore(this)
        created.platform = platform
        store = created
        // A recreated activity gets the intent that started it again: it was handled the first time.
        if (savedInstanceState == null) route(intent)
        setContent { BrowserApp(created) }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        route(intent)
    }

    override fun onResume() {
        super.onResume()
        store?.resumed()
    }

    override fun onDestroy() {
        store?.dispose()
        store = null
        super.onDestroy()
    }

    /** Links open in a tab, shared text opens or is searched, a bookmarks file is offered for import. */
    private fun route(incoming: Intent) {
        val target = store ?: return
        when (incoming.action) {
            AndroidAccount.OPEN_INBOX -> if (!target.state.privateMode) target.accountInboxRequested = true
            Intent.ACTION_VIEW -> {
                val data = incoming.data ?: return
                when (data.scheme?.lowercase()) {
                    "http", "https" -> target.openExternal(data.toString())
                    "content", "file" -> target.actions.offerBookmarksFile(data)
                }
            }
            Intent.ACTION_SEND -> incoming.getStringExtra(Intent.EXTRA_TEXT)?.let { text -> target.openExternalText(text) }
            Intent.ACTION_WEB_SEARCH ->
                incoming.getStringExtra(SearchManager.QUERY)?.let { text -> target.openExternalText(text) }
            Intent.ACTION_PROCESS_TEXT ->
                incoming.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString()?.let { text -> target.openExternalText(text) }
        }
    }
}
