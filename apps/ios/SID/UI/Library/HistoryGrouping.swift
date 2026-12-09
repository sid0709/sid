import Foundation

/// A row of the history list: a day's heading, or a visit with the time to show for it.
enum HistoryRow: Identifiable {
    case day(key: String, label: String)
    /// `time` is the time of day ("14:05"), empty when the visit has no time.
    case visit(key: String, visit: MobileVisit, time: String)

    var id: String {
        switch self {
        case .day(let key, _), .visit(let key, _, _): return key
        }
    }
}

/// The names of the days that have one; every other day is headed by its date.
struct DayLabels {
    let today: String
    let yesterday: String
    let earlier: String
}

/// How much history "Clear history" forgets.
enum HistoryClearRange: CaseIterable {
    case hour
    case today
    case all

    var label: String {
        switch self {
        case .hour: return t("library_history_clear_hour")
        case .today: return t("library_history_clear_today")
        case .all: return t("library_history_clear_all")
        }
    }

    /// Seconds since the Unix epoch to forget history since, or nil for all of it.
    func since(now: Date = Date(), calendar: Calendar = .current) -> UInt64? {
        switch self {
        case .hour:
            return UInt64(max(0, now.timeIntervalSince1970 - 3600))
        case .today:
            return UInt64(max(0, calendar.startOfDay(for: now).timeIntervalSince1970))
        case .all:
            return nil
        }
    }
}

enum HistoryGrouping {
    private static let dayFormat: DateFormatter = {
        let format = DateFormatter()
        format.dateStyle = .full
        format.timeStyle = .none
        return format
    }()

    private static let timeFormat: DateFormatter = {
        let format = DateFormatter()
        format.dateStyle = .none
        format.timeStyle = .short
        return format
    }()

    private enum Day: Equatable {
        case dated(Date)
        case undated
    }

    /// Puts a heading before the first visit of each day (local time): "Today", "Yesterday", or the full date. Visits
    /// without a time come under `labels.earlier`. `visits` are newest first.
    static func group(
        _ visits: [MobileVisit], labels: DayLabels, now: Date = Date(), calendar: Calendar = .current
    ) -> [HistoryRow] {
        let today = calendar.startOfDay(for: now)
        let yesterday = calendar.date(byAdding: .day, value: -1, to: today)
        var rows: [HistoryRow] = []
        rows.reserveCapacity(visits.count + 8)
        var last: Day?
        for (index, visit) in visits.enumerated() {
            let day: Day
            let label: String
            let time: String
            if let seconds = visit.visitedAt {
                let date = Date(timeIntervalSince1970: TimeInterval(seconds))
                let start = calendar.startOfDay(for: date)
                day = .dated(start)
                label = start == today ? labels.today : (start == yesterday ? labels.yesterday : dayFormat.string(from: date))
                time = timeFormat.string(from: date)
            } else {
                day = .undated
                label = labels.earlier
                time = ""
            }
            if day != last {
                rows.append(.day(key: "d\(index)", label: label))
                last = day
            }
            rows.append(.visit(key: "v\(index)", visit: visit, time: time))
        }
        return rows
    }
}
