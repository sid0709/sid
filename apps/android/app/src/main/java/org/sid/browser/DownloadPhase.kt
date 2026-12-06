package org.sid.browser

/** Where a download is, as far as the screens care. */
internal enum class DownloadPhase { Pending, Running, Paused, Done, Failed }

/** Reads `DownloadManager` values without Android classes (the constants are copied). */
internal object DownloadStatus {
    const val PENDING = 1
    const val RUNNING = 2
    const val PAUSED = 4
    const val SUCCESSFUL = 8
    const val FAILED = 16

    fun phase(status: Int): DownloadPhase = when (status) {
        PENDING -> DownloadPhase.Pending
        RUNNING -> DownloadPhase.Running
        PAUSED -> DownloadPhase.Paused
        SUCCESSFUL -> DownloadPhase.Done
        else -> DownloadPhase.Failed
    }

    /** Whether the download still moves (or waits to). */
    fun isActive(phase: DownloadPhase): Boolean =
        phase == DownloadPhase.Pending || phase == DownloadPhase.Running || phase == DownloadPhase.Paused

    /** Whole percent done, or null when the total is not known. */
    fun percent(bytes: Long, total: Long): Int? {
        if (total <= 0L || bytes < 0L) return null
        return ((bytes.coerceAtMost(total) * 100L) / total).toInt()
    }

    /** `DownloadManager` reports -1 for an unknown size; the bridge wants none. */
    fun knownTotal(total: Long): Long? = if (total > 0L) total else null
}
