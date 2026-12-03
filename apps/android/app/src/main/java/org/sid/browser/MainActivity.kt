package org.sid.browser

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.material3.MaterialTheme
import uniffi.sid_mobile.allowedPageAddress

class MainActivity : ComponentActivity() {
    private lateinit var browser: BrowserStore

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        browser = BrowserStore(this)
        if (savedInstanceState == null) openIncoming(intent)
        enableEdgeToEdge()
        setContent { MaterialTheme { BrowserScreen(browser) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        openIncoming(intent)
    }

    override fun onDestroy() {
        browser.dispose()
        super.onDestroy()
    }

    private fun openIncoming(intent: Intent) {
        if (intent.action == Intent.ACTION_VIEW) {
            intent.dataString?.takeIf(::allowedPageAddress)?.let(browser::open)
        }
    }
}
