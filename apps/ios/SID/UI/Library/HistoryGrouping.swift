import Foundation

/// A visit with the time to show for it.
struct HistoryItem: Identifiable {
    let id: Int
    let visit: MobileVisit
    /// The time of day ("14:05"), empty when the visit has no time.
    let time: String
}

/// The visits of one day, under the day's name.
struct HistoryDay: Identifiable {
    let id: Int
    let title: String
    var items: [HistoryItem]
}

/// How much history "Clear history" forgets.
enum HistoryClearRange {
    case hour
    case today
    case all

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
        format.doesRelativeDateFormatting = true
        return format
    }()

    private static let timeFormat: DateFormatter = {
        let format = DateFormatter()
        format.dateStyle = .none
        format.timeStyle = .short
        return format
    }()

    /// Puts a heading before the first visit of each day (local time), "Today" and "Yesterday" for those two and the
    /// full date for older days; visits without a time come under `earlier`. `visits` are newest first.
    static func group(_ visits: [MobileVisit], earlier: String, calendar: Calendar = .current) -> [HistoryDay] {
        var days: [HistoryDay] = []
        var lastDay: Date?
        var lastWasUndated = false
        for (index, visit) in visits.enumerated() {
            let title: String
            let time: String
            let day: Date?
            if let seconds = visit.visitedAt {
                let date = Date(timeIntervalSince1970: TimeInterval(seconds))
                day = calendar.startOfDay(for: date)
                title = dayFormat.string(from: date)
                time = timeFormat.string(from: date)
            } else {
                day = nil
                title = earlier
                time = ""
            }
            let sameDay = day != nil ? day == lastDay : lastWasUndated
            if !sameDay || days.isEmpty {
                days.append(HistoryDay(id: index, title: title, items: []))
                lastDay = day
                lastWasUndated = day == nil
            }
            days[days.count - 1].items.append(HistoryItem(id: index, visit: visit, time: time))
        }
        return days
    }
}
