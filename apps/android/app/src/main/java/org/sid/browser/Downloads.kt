package org.sid.browser

import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Environment
import androidx.core.content.ContextCompat
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.sid_mobile.MobileDownloadState
import uniffi.sid_mobile.MobileDownloads
import uniffi.sid_mobile.uniqueFileName

/** What a page asked to download. */
internal class DownloadRequest(
    val url: String,
    val userAgent: String,
    val mimeType: String,
    val cookie: String?,
    val fileName: String,
)

/**
 * Downloads through the system's DownloadManager into the app's own folder (no storage permission),
 * and keeps the bridge's list up to date by polling while one runs.
 */
internal class DownloadsController(
    private val context: Context,
    private val list: MobileDownloads,
    private val scope: CoroutineScope,
    private val changed: () -> Unit,
    private val notice: (Int, String) -> Unit,
) {
    private val manager = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
    private val ids = context.getSharedPreferences("downloads", Context.MODE_PRIVATE)
    private var polling: Job? = null
    private var registered = false

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == DownloadManager.ACTION_DOWNLOAD_COMPLETE) update()
        }
    }

    /** Listens for finished downloads and picks up what ran while the app was away. */
    fun start() {
        if (!registered) {
            ContextCompat.registerReceiver(
                context,
                receiver,
                IntentFilter(DownloadManager.ACTION_DOWNLOAD_COMPLETE),
                ContextCompat.RECEIVER_EXPORTED,
            )
            registered = true
        }
        reconcile()
        update()
    }

    fun dispose() {
        polling?.cancel()
        if (registered) {
            try {
                context.unregisterReceiver(receiver)
            } catch (error: IllegalArgumentException) {
                // Already gone.
            }
            registered = false
        }
    }

    private fun downloadsFolder(): File? = context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)

    /** Starts a download. Returns whether the system took it. */
    fun begin(request: DownloadRequest): Boolean {
        val uri = Uri.parse(request.url)
        if (uri.scheme != "http" && uri.scheme != "https") {
            notice(R.string.browser_download_unsupported, "")
            return false
        }
        val folder = downloadsFolder()
        if (folder == null) {
            notice(R.string.browser_download_failed_start, "")
            return false
        }
        folder.mkdirs()
        val name = uniqueFileName(request.fileName, folder.list()?.toList().orEmpty())
        val managerId = try {
            val job = DownloadManager.Request(uri)
            job.setTitle(name)
            job.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
            job.setDestinationInExternalFilesDir(context, Environment.DIRECTORY_DOWNLOADS, name)
            if (request.mimeType.isNotBlank()) job.setMimeType(request.mimeType)
            if (request.userAgent.isNotBlank()) job.addRequestHeader("User-Agent", request.userAgent)
            if (!request.cookie.isNullOrBlank()) job.addRequestHeader("Cookie", request.cookie)
            manager.enqueue(job)
        } catch (error: RuntimeException) {
            notice(R.string.browser_download_failed_start, "")
            return false
        }
        val id = list.start(name, request.url)
        ids.edit().putLong(id, managerId).apply()
        notice(R.string.browser_download_started, name)
        changed()
        ensurePolling()
        return true
    }

    /** Opens a finished download in an app that can show it. */
    fun open(id: String) {
        val managerId = ids.getLong(id, -1L)
        val uri = if (managerId >= 0L) manager.getUriForDownloadedFile(managerId) else null
        if (uri == null) {
            notice(R.string.browser_download_missing, "")
            return
        }
        val type = manager.getMimeTypeForDownloadedFile(managerId)
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, type ?: "*/*")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            context.startActivity(intent)
        } catch (error: ActivityNotFoundException) {
            notice(R.string.browser_download_no_app, "")
        }
    }

    fun cancel(id: String) {
        val managerId = ids.getLong(id, -1L)
        if (managerId >= 0L) manager.remove(managerId)
        list.finish(id, MobileDownloadState.CANCELLED)
        changed()
    }

    /** Removes the entry and the file (the manager deletes what it wrote). */
    fun delete(id: String) {
        val item = list.find(id)
        removeFile(id, item?.fileName)
        list.remove(id)
        changed()
    }

    fun clearFinished() {
        for (item in list.list()) {
            if (item.state != MobileDownloadState.RUNNING) removeFile(item.id, item.fileName)
        }
        list.clearFinished()
        changed()
    }

    private fun removeFile(id: String, fileName: String?) {
        val managerId = ids.getLong(id, -1L)
        if (managerId >= 0L) {
            manager.remove(managerId)
            ids.edit().remove(id).apply()
        } else if (fileName != null) {
            downloadsFolder()?.let { folder -> File(folder, fileName).delete() }
        }
    }

    private class Snapshot(val status: Int, val bytes: Long, val total: Long)

    private fun read(managerId: Long): Snapshot? {
        val cursor = manager.query(DownloadManager.Query().setFilterById(managerId)) ?: return null
        return cursor.use {
            if (!it.moveToFirst()) {
                null
            } else {
                Snapshot(
                    status = it.getInt(it.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS)),
                    bytes = it.getLong(it.getColumnIndexOrThrow(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR)),
                    total = it.getLong(it.getColumnIndexOrThrow(DownloadManager.COLUMN_TOTAL_SIZE_BYTES)),
                )
            }
        }
    }

    /** After a restart the bridge calls every download that was running failed; the manager knows better. */
    private fun reconcile() {
        for (item in list.list()) {
            if (item.state != MobileDownloadState.FAILED) continue
            val managerId = ids.getLong(item.id, -1L)
            if (managerId < 0L) continue
            val snapshot = read(managerId) ?: continue
            when (DownloadStatus.phase(snapshot.status)) {
                DownloadPhase.Done -> list.finish(item.id, MobileDownloadState.DONE)
                DownloadPhase.Pending, DownloadPhase.Running, DownloadPhase.Paused ->
                    list.finish(item.id, MobileDownloadState.RUNNING)
                DownloadPhase.Failed -> Unit
            }
        }
    }

    private fun ensurePolling() {
        if (polling?.isActive == true) return
        polling = scope.launch {
            while (isActive) {
                if (!update()) break
                delay(POLL_MS)
            }
        }
    }

    /** One look at every running download. Returns whether any is still running. */
    private fun update(): Boolean {
        var running = false
        for (item in list.list()) {
            if (item.state != MobileDownloadState.RUNNING) continue
            val managerId = ids.getLong(item.id, -1L)
            val snapshot = if (managerId >= 0L) read(managerId) else null
            if (snapshot == null) {
                // Removed from the system's list by the person: it did not finish.
                list.finish(item.id, MobileDownloadState.CANCELLED)
                continue
            }
            val bytes = snapshot.bytes.coerceAtLeast(0L).toULong()
            val total = DownloadStatus.knownTotal(snapshot.total)?.toULong()
            when (DownloadStatus.phase(snapshot.status)) {
                DownloadPhase.Done -> {
                    list.progress(item.id, bytes, total)
                    list.finish(item.id, MobileDownloadState.DONE)
                }
                DownloadPhase.Failed -> list.finish(item.id, MobileDownloadState.FAILED)
                DownloadPhase.Pending, DownloadPhase.Running, DownloadPhase.Paused -> {
                    list.progress(item.id, bytes, total)
                    running = true
                }
            }
        }
        changed()
        if (running) ensurePollingIfIdle()
        return running
    }

    /** A completion broadcast can find the loop ended; a download that still runs needs it. */
    private fun ensurePollingIfIdle() {
        if (polling?.isActive != true) ensurePolling()
    }

    private companion object {
        const val POLL_MS = 700L
    }
}
