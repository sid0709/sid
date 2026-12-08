package org.sid.browser.ui.library

import androidx.annotation.StringRes
import java.text.DateFormat
import java.util.Calendar
import java.util.Date
import java.util.TimeZone
import org.sid.browser.R
import uniffi.sid_mobile.MobileVisit

private const val DAY_MILLIS = 24L * 60L * 60L * 1000L

/** A row of the history list: a day's heading, or a visit. */
internal sealed interface HistoryRow {
    val key: String

    class Day(override val key: String, val label: String) : HistoryRow

    class Visit(override val key: String, val visit: MobileVisit, val time: String) : HistoryRow
}

/** The names of the days that have one; every other day is headed by its date. */
internal class DayLabels(val today: String, val yesterday: String, val earlier: String)

/** How much history "Clear history" forgets. */
internal enum class ClearRange(@param:StringRes val label: Int) {
    Hour(R.string.library_history_clear_hour),
    Today(R.string.library_history_clear_today),
    All(R.string.library_history_clear_all),
}

/** Seconds since the Unix epoch to forget history since, or null for all of it. */
internal fun sinceSeconds(range: ClearRange): ULong? = when (range) {
    ClearRange.Hour -> (System.currentTimeMillis() / 1000L - 3600L).coerceAtLeast(0L).toULong()
    ClearRange.Today -> {
        val midnight = Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
        }
        (midnight.timeInMillis / 1000L).coerceAtLeast(0L).toULong()
    }
    ClearRange.All -> null
}

/**
 * Puts a heading before the first visit of each day (local time): "Today", "Yesterday", or the date. Visits without a
 * time come under [DayLabels.earlier].
 */
internal fun groupByDay(visits: List<MobileVisit>, labels: DayLabels): List<HistoryRow> {
    val dayFormat = DateFormat.getDateInstance(DateFormat.FULL)
    val timeFormat = DateFormat.getTimeInstance(DateFormat.SHORT)
    val zone = TimeZone.getDefault()
    val now = System.currentTimeMillis()
    val today = (now + zone.getOffset(now)) / DAY_MILLIS
    val rows = ArrayList<HistoryRow>(visits.size + 8)
    var lastDay = Long.MIN_VALUE
    visits.forEachIndexed { index, visit ->
        val seconds = visit.visitedAt
        val day: Long
        val label: String
        val time: String
        if (seconds == null) {
            day = Long.MIN_VALUE + 1L
            label = labels.earlier
            time = ""
        } else {
            val millis = seconds.toLong() * 1000L
            day = (millis + zone.getOffset(millis)) / DAY_MILLIS
            label = when (day) {
                today -> labels.today
                today - 1L -> labels.yesterday
                else -> dayFormat.format(Date(millis))
            }
            time = timeFormat.format(Date(millis))
        }
        if (day != lastDay) {
            rows.add(HistoryRow.Day("d$index", label))
            lastDay = day
        }
        rows.add(HistoryRow.Visit("v$index", visit, time))
    }
    return rows
}
