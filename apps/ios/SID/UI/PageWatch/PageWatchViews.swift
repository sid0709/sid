import SwiftUI
import UserNotifications

/// The rows the page menu gets for watching: watch the page, or the words selected on it; or stop watching it. Never in a
/// private tab.
struct PageWatchMenuGroup: View {
    let onPage: Bool
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        if onPage, !store.state.privateMode, let tab = store.state.active, !tab.private {
            WatchMenuRows(watch: store.watch, address: tab.address)
        }
    }
}

private struct WatchMenuRows: View {
    @ObservedObject var watch: PageWatch
    let address: String
    @Environment(\.sheetDismiss) private var dismiss

    var body: some View {
        SheetList {
            if let watched = watch.watching(address) {
                SheetRow(t("ios_watch_stop"), icon: "bell") {
                    watch.remove(watched.id)
                    dismiss(then: { watch.store.toast(t("ios_watch_stopped_toast")) })
                }
            } else {
                SheetRow(t("ios_watch_page"), icon: "bell", enabled: !watch.starting) {
                    dismiss(then: { watch.watchActivePage(part: false) })
                }
                SheetRow(t("ios_watch_part"), icon: "bell", enabled: !watch.starting) {
                    dismiss(then: { watch.watchActivePage(part: true) })
                }
            }
        }
        .padding(.top, 12)
    }
}

/// The group of Settings that lists the watched pages: a tap opens one, Stop ends it. It says plainly that iOS decides when
/// the checks in the background run. Not shown in private mode.
struct PageWatchSettingsGroup: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        if !store.state.privateMode {
            WatchSettingsList(watch: store.watch)
        }
    }
}

private struct WatchSettingsList: View {
    @ObservedObject var watch: PageWatch
    @Environment(\.sid) private var sid
    @State private var notificationsOff = false

    var body: some View {
        SettingsGroup(title: t("ios_watch_heading")) {
            SettingsCard {
                if watch.pages.isEmpty {
                    SettingsRow(title: t("ios_watch_none"), summary: t("ios_watch_none_hint"))
                } else {
                    ForEach(watch.pages) { page in
                        SettingsRow(title: page.name, summary: summary(page), onClick: { watch.open(page.id) }) {
                            SettingsChip(
                                t(page.stopped ? "ios_watch_remove" : "ios_watch_stop_short"),
                                description: t(page.stopped ? "ios_watch_remove" : "ios_watch_stop_short") + ", " + page.name
                            ) { watch.remove(page.id) }
                        }
                    }
                }
            }
            SettingsNote(t("ios_watch_note"))
            if notificationsOff && !watch.pages.isEmpty {
                SettingsNote(t("ios_watch_notifications_off"), color: sid.warn)
            }
        }
        .task(id: watch.pages.count) {
            let status = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
            notificationsOff = status == .denied
        }
    }

    /// The part watched, then the state: a new change, the last check, or why it stopped.
    private func summary(_ page: WatchedPage) -> String {
        let state: String
        if page.stopped {
            state = t("ios_watch_stopped")
        } else if page.unseenChange {
            state = t("ios_watch_changed", ago(page.lastChange))
        } else if let checked = page.lastChecked {
            state = t("ios_watch_checked", ago(checked))
        } else {
            state = t("ios_watch_not_checked")
        }
        guard let part = page.part else { return state }
        return t("ios_watch_part_summary", part.label, state)
    }

    private func ago(_ date: Date) -> String {
        let formatter = RelativeDateTimeFormatter()
        formatter.unitsStyle = .full
        return formatter.localizedString(for: date, relativeTo: .now)
    }
}
