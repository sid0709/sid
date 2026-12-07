package org.sid.browser

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.sid_mobile.MobileListRequest
import uniffi.sid_mobile.MobileShields
import uniffi.sid_mobile.filterLists

/**
 * Keeps the blocker's lists fresh: loads the engine kept on disk at start, then once a day downloads
 * the lists that changed and builds a new engine. Everything slow runs on a background thread.
 */
internal class ShieldsUpdater(
    private val shields: MobileShields,
    private val scope: CoroutineScope,
    private val finished: () -> Unit,
) {
    private val running = AtomicBoolean(false)

    /** A download or a rebuild is going on. Compose state. */
    var updating by mutableStateOf(false)
        private set

    /** At app start: put the saved engine to work, then check the lists if a day has passed. */
    fun start() = schedule(force = false, loadFirst = true)

    /** The app came back to the front. */
    fun updateIfDue() = schedule(force = false, loadFirst = false)

    /** "Update lists now": every list is downloaded, whether or not a day has passed. */
    fun updateNow() = schedule(force = true, loadFirst = false)

    private fun schedule(force: Boolean, loadFirst: Boolean) {
        if (!running.compareAndSet(false, true)) return
        updating = true
        scope.launch {
            try {
                withContext(Dispatchers.IO) {
                    try {
                        if (loadFirst) shields.loadEngine()
                        refresh(force)
                    } catch (error: RuntimeException) {
                        // A broken list or an engine that does not build leaves the old engine at work.
                    }
                }
            } finally {
                running.set(false)
                updating = false
                finished()
            }
        }
    }

    private fun refresh(force: Boolean) {
        var requests = shields.listsToFetch()
        if (requests.isEmpty() && force) {
            requests = filterLists().map { list -> MobileListRequest(list.id, list.url, null) }
        }
        if (requests.isEmpty()) return
        var reached = false
        var changed = false
        for (request in requests) {
            when (val answer = fetch(request)) {
                is Fetched.NotModified -> reached = true
                is Fetched.Text -> {
                    reached = true
                    if (shields.storeList(request.id, answer.text, answer.etag)) changed = true
                }
                is Fetched.Failed -> Unit
            }
        }
        // Offline: do not note a check, so the next start tries again.
        if (reached) shields.listsChecked()
        if (changed) shields.rebuildEngine()
    }

    private sealed interface Fetched {
        data object NotModified : Fetched
        data object Failed : Fetched
        class Text(val text: String, val etag: String?) : Fetched
    }

    private fun fetch(request: MobileListRequest): Fetched {
        if (!request.url.startsWith("https://")) return Fetched.Failed
        var connection: HttpURLConnection? = null
        return try {
            val opened = URL(request.url).openConnection() as HttpURLConnection
            connection = opened
            opened.connectTimeout = TIMEOUT_MS
            opened.readTimeout = TIMEOUT_MS
            opened.instanceFollowRedirects = true
            request.etag?.let { tag -> opened.setRequestProperty("If-None-Match", tag) }
            when (opened.responseCode) {
                HttpURLConnection.HTTP_NOT_MODIFIED -> Fetched.NotModified
                HttpURLConnection.HTTP_OK -> {
                    val bytes = opened.inputStream.use { stream -> readAtMost(stream, MOST_BYTES) }
                    if (bytes == null) Fetched.Failed else Fetched.Text(bytes.toString(Charsets.UTF_8), opened.getHeaderField("ETag"))
                }
                else -> Fetched.Failed
            }
        } catch (error: IOException) {
            Fetched.Failed
        } finally {
            connection?.disconnect()
        }
    }

    private companion object {
        const val TIMEOUT_MS = 60_000
        const val MOST_BYTES = 32 * 1024 * 1024
    }
}
