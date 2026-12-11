import SwiftUI
import UIKit

// What the browser screen puts in its bars: the address pill with the menu of its long press, the row that holds it, and
// the bar at the foot of a phone. The Android app has the same (`BrowserScreen.kt`).

/// What the pill says of the page of `tab`: its host, or its address when it has none; nothing on the new tab page.
func pageHost(of tab: MobileTab?) -> String {
    guard let tab, !tab.isStartPage else { return "" }
    let host = displayHost(address: tab.address)
    return host.isEmpty ? tab.address : host
}

/// The closed address pill with the menu of its long press. On a phone it takes the swipes (the page follows the finger to
/// the next or previous tab, up opens the tab switcher); on a wide screen it only takes a tap.
struct ClosedPill: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject private var prefs = ChromePrefs.shared
    @ObservedObject var swipe: SwipeState
    let wide: Bool
    let onStartEditing: () -> Void
    let onSubmit: (String) -> Void
    let onTabs: () -> Void
    @State private var menuOpen = false

    var body: some View {
        let tab = store.state.active
        AddressBar(
            host: pageHost(of: tab), security: store.security(of: tab), shielded: store.isShielded(tab),
            loading: tab?.loading == true, isPrivate: store.state.privateMode, page: wide ? nil : store.activePage,
            gestures: wide ? nil : handlers, slide: wide ? nil : slide, onStartEditing: onStartEditing,
            onReloadOrStop: { store.reloadOrStop() }
        )
        .chromePopover(isPresented: $menuOpen, below: prefs.barOnTop) {
            PillMenu(
                hasPage: tab != nil && tab?.isStartPage == false, onDismiss: { menuOpen = false },
                onCopy: { if let tab { store.copyLink(tab.address) } },
                onShare: { if let tab { store.shareLink(tab.address) } },
                onPaste: paste)
        }
    }

    private var handlers: PillGestureHandlers {
        PillGestureHandlers(
            onTap: onStartEditing,
            onLongPress: { menuOpen = true },
            onSideways: { swipe.dragTabs($0, hasPrevious: store.previousTab != nil) },
            onSidewaysEnd: { dx, velocity, cancelled in
                swipe.endTabs(dx: dx, velocity: velocity, cancelled: cancelled, hasPrevious: store.previousTab != nil, go: moveToNeighbour)
            },
            onUp: onTabs)
    }

    /// The pill while the page is dragged: the name of the tab coming in is drawn beside the host.
    private var slide: PillSlide? {
        guard swipe.kind == .tabs, swipe.x != 0 else { return nil }
        let ahead = swipe.x < 0
        let neighbour = ahead ? store.nextTab : store.previousTab
        let ghost = neighbour.map(tabLabel) ?? (ahead ? t("chrome_swipe_new_tab") : "")
        return PillSlide(x: swipe.x, ghost: ghost, ghostIsNew: ahead && neighbour == nil)
    }

    /// The swipe was let go past the middle: the next tab comes in (a new one past the last), or the previous one.
    private func moveToNeighbour(_ toNext: Bool) {
        if toNext {
            if let next = store.nextTab { store.selectTab(next.id) } else { store.openTab() }
        } else if let previous = store.previousTab {
            store.selectTab(previous.id)
        }
    }

    /// Goes to what was copied: an address, or a search for the words.
    private func paste() {
        guard let text = UIPasteboard.general.string, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        onSubmit(text)
    }
}

/// The row of a phone: the pill and Sid's button beside it (a private tab is not seen by Sid), or the input row while an
/// address is typed.
struct PhoneRow: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject private var prefs = ChromePrefs.shared
    let editing: Bool
    @Binding var field: String
    let swipe: SwipeState
    let onStartEditing: () -> Void
    let onSubmit: (String) -> Void
    let onStopEditing: () -> Void
    let onTabs: () -> Void

    var body: some View {
        Group {
            if editing {
                AddressEditRow(field: $field, onSubmit: onSubmit, onStopEditing: onStopEditing)
            } else {
                HStack(spacing: 8) {
                    ClosedPill(swipe: swipe, wide: false, onStartEditing: onStartEditing, onSubmit: onSubmit, onTabs: onTabs)
                    // Its own size always: the pill gives way, never the button.
                    if !store.state.privateMode && prefs.sidOn && prefs.sidButton { SidButton().fixedSize().layoutPriority(1) }
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}

/// What stands under the page of a phone: with the address at the bottom, the pill row and the toolbar on one bar; with it
/// on top (where `address` is drawn instead), the toolbar alone. While an address is typed the toolbar steps aside.
struct PhoneBottomBar<Address: View>: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    let chrome: ChromeState
    let visible: Bool
    let onTop: Bool
    let editing: Bool
    let onTabs: () -> Void
    let onMenu: () -> Void
    @ViewBuilder let address: () -> Address

    var body: some View {
        if onTop {
            SlideBar(visible: visible && !editing, onTop: false) { toolbar }
        } else {
            SlideBar(visible: visible, onTop: false, container: editing ? sid.bg : nil, line: !editing) {
                VStack(spacing: 0) {
                    address()
                    if !editing { toolbar }
                }
            }
        }
    }

    private var toolbar: some View {
        let tab = store.state.active
        return PhoneToolbar(
            canGoBack: tab?.canGoBack == true,
            canGoForward: tab?.canGoForward == true,
            tabCount: store.state.tabs.count,
            canReopen: { store.hasClosedTab },
            history: { store.backStops() },
            onBack: { if tab?.canGoBack == true { store.goBack() } else { chrome.showToast(t("chrome_no_earlier")) } },
            onForward: { if tab?.canGoForward == true { store.goForward() } else { chrome.showToast(t("chrome_no_later")) } },
            onNewTab: {
                sidHaptic(.light)
                store.openTab()
            },
            onTabs: onTabs,
            onMenu: onMenu,
            onGoTo: { store.goBy($0) },
            onNoHistory: { chrome.showToast(t("chrome_no_earlier")) },
            onNewPrivateTab: {
                sidHaptic(.light)
                store.openTab("", inPrivate: true)
            },
            onCloseTab: { if let tab { closeTab(tab) } },
            onReopenTab: { store.reopenLastClosedTab() })
    }

    /// Closes the tab and offers to bring it back.
    private func closeTab(_ tab: MobileTab) {
        sidHaptic(.light)
        store.closeTab(tab.id)
        // The private set can be empty after this: the screen never shows nothing.
        if store.state.active == nil { store.openTab("", inPrivate: store.state.privateMode) }
        chrome.showToast(t("chrome_tab_closed"), actionLabel: t("chrome_undo")) { store.reopenLastClosedTab() }
    }
}
