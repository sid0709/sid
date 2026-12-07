package org.sid.browser

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DownloadStatusTest {
    @Test
    fun the_copied_constants_are_the_ones_download_manager_documents() {
        assertEquals(1, DownloadStatus.PENDING)
        assertEquals(2, DownloadStatus.RUNNING)
        assertEquals(4, DownloadStatus.PAUSED)
        assertEquals(8, DownloadStatus.SUCCESSFUL)
        assertEquals(16, DownloadStatus.FAILED)
    }

    @Test
    fun every_status_has_a_phase() {
        assertEquals(DownloadPhase.Pending, DownloadStatus.phase(DownloadStatus.PENDING))
        assertEquals(DownloadPhase.Running, DownloadStatus.phase(DownloadStatus.RUNNING))
        assertEquals(DownloadPhase.Paused, DownloadStatus.phase(DownloadStatus.PAUSED))
        assertEquals(DownloadPhase.Done, DownloadStatus.phase(DownloadStatus.SUCCESSFUL))
        assertEquals(DownloadPhase.Failed, DownloadStatus.phase(DownloadStatus.FAILED))
    }

    @Test
    fun a_status_nobody_knows_counts_as_failed() {
        for (status in listOf(0, 3, 5, 12, 32, -1, Int.MAX_VALUE)) {
            assertEquals("status $status", DownloadPhase.Failed, DownloadStatus.phase(status))
        }
    }

    @Test
    fun only_waiting_running_and_paused_downloads_are_active() {
        assertTrue(DownloadStatus.isActive(DownloadPhase.Pending))
        assertTrue(DownloadStatus.isActive(DownloadPhase.Running))
        assertTrue(DownloadStatus.isActive(DownloadPhase.Paused))
        assertFalse(DownloadStatus.isActive(DownloadPhase.Done))
        assertFalse(DownloadStatus.isActive(DownloadPhase.Failed))
    }

    @Test
    fun percent_rounds_down() {
        assertEquals(0, DownloadStatus.percent(0L, 100L))
        assertEquals(33, DownloadStatus.percent(1L, 3L))
        assertEquals(66, DownloadStatus.percent(2L, 3L))
        assertEquals(99, DownloadStatus.percent(99L, 100L))
        assertEquals(100, DownloadStatus.percent(100L, 100L))
        assertEquals(0, DownloadStatus.percent(1L, 1_000_000L))
    }

    @Test
    fun percent_never_goes_over_one_hundred() {
        assertEquals(100, DownloadStatus.percent(150L, 100L))
        assertEquals(100, DownloadStatus.percent(Int.MAX_VALUE.toLong() + 1L, 10L))
    }

    @Test
    fun percent_is_unknown_without_a_usable_total_or_count() {
        assertNull(DownloadStatus.percent(0L, 0L))
        assertNull(DownloadStatus.percent(10L, 0L))
        assertNull(DownloadStatus.percent(10L, -1L))
        assertNull(DownloadStatus.percent(-1L, 100L))
    }

    @Test
    fun percent_works_for_files_over_four_gigabytes() {
        assertEquals(50, DownloadStatus.percent(5_000_000_000L, 10_000_000_000L))
        assertEquals(25, DownloadStatus.percent(2_500_000_000L, 10_000_000_000L))
    }

    @Test
    fun an_unknown_size_is_dropped_and_a_known_one_kept() {
        assertNull(DownloadStatus.knownTotal(-1L))
        assertNull(DownloadStatus.knownTotal(0L))
        assertEquals(1L, DownloadStatus.knownTotal(1L))
        assertEquals(123_456_789_012L, DownloadStatus.knownTotal(123_456_789_012L))
    }
}
