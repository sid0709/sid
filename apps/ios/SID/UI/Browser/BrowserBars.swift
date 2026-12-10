import SwiftUI

// The bar of a wide screen and the line that shows how far a page has loaded. The phone's bars are in PhoneChrome.swift.
// The Android app has the same (`BrowserBars.kt`).

/// What a tab is called in lists: its title, else its host, else its address.
func tabLabel(_ tab: MobileTab) -> String {
    if tab.isStartPage { return t("tabs_new_tab_title") }
    if !tab.title.isEmpty { return tab.title }
    let host = displayHost(address: tab.address)
    return host.isEmpty ? tab.address : host
}

/// The bar of a wide screen: the tabs of the set in front in a row, under it back, forward, the address (`address`), the
/// tab count and the menu, and the load line. It uses the phone's colours, icons and pill; the design has no wide layout of
/// its own.
struct WideBar<Address: View>: View {
    @Environment(\.sid) private var sid
    let tabs: [MobileTab]
    let activeId: UInt64?
    let canGoBack: Bool
    let canGoForward: Bool
    let page: PageController?
    let onSelect: (UInt64) -> Void
    let onClose: (UInt64) -> Void
    let onNewTab: () -> Void
    let onBack: () -> Void
    let onForward: () -> Void
    let onTabs: () -> Void
    let onMenu: () -> Void
    /// Sid's button stands after the address, as on a phone (not in a private tab, and not when it is turned off).
    var showSid = false
    @ViewBuilder let address: () -> Address

    var body: some View {
        VStack(spacing: 0) {
            TabStrip(tabs: tabs, activeId: activeId, onSelect: onSelect, onClose: onClose, onNewTab: onNewTab)
            HStack(spacing: 0) {
                ToolButton(description: t("browser_back"), dimmed: !canGoBack, onClick: onBack) { SidIcon("back") }
                    .frame(width: 52)
                ToolButton(description: t("browser_forward"), dimmed: !canGoForward, onClick: onForward) { SidIcon("fwd") }
                    .frame(width: 52)
                address()
                    .padding(.horizontal, 4)
                    .frame(maxWidth: .infinity)
                if showSid { SidButton().fixedSize().padding(.trailing, 4) }
                TabCountButton(count: tabs.count, onClick: onTabs)
                ToolButton(description: t("browser_menu"), dimmed: false, onClick: onMenu) { SidIcon("dots") }
                    .frame(width: 52)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
            LoadingBar(page: page)
            sid.line.frame(height: 1)
        }
        .background(sid.chromeSolid)
    }
}

/// The tabs of the set in front in a row above the page, for wide screens, and a button for one more.
struct TabStrip: View {
    let tabs: [MobileTab]
    let activeId: UInt64?
    let onSelect: (UInt64) -> Void
    let onClose: (UInt64) -> Void
    let onNewTab: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 4) {
                    ForEach(tabs, id: \.id) { tab in
                        TabChip(
                            tab: tab, selected: tab.id == activeId, onSelect: { onSelect(tab.id) }, onClose: { onClose(tab.id) })
                    }
                }
                .padding(.leading, 8)
            }
            ToolButton(description: t("common_new_tab"), dimmed: false, onClick: onNewTab) { SidIcon("plus") }
                .frame(width: 52)
        }
        .padding(.top, 6)
    }
}

/// One tab of the strip: its picture and name, which select it, and a round button that closes it.
private struct TabChip: View {
    @Environment(\.sid) private var sid
    let tab: MobileTab
    let selected: Bool
    let onSelect: () -> Void
    let onClose: () -> Void

    var body: some View {
        let label = tabLabel(tab)
        let shape = RoundedRectangle(cornerRadius: 12, style: .continuous)
        HStack(spacing: 0) {
            Button(action: onSelect) {
                HStack(spacing: 7) {
                    SiteFav(
                        host: tab.isStartPage ? "" : displayHost(address: tab.address), label: label, size: 18, radius: 6,
                        fontSize: 10)
                    ChromeText(label, 12.5, weight: 650, line: 1.3, maxLines: 1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.leading, 10)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
            }
            .buttonStyle(ChromeFlat())
            .accessibilityLabel(label)
            .accessibilityAddTraits(selected ? .isSelected : [])
            Button(action: onClose) {
                SidIcon("x", size: 16, tint: sid.muted)
                    .frame(width: 36, height: 36)
                    .contentShape(Circle())
            }
            .buttonStyle(ChromeFlat())
            .accessibilityLabel(t("tabs_close_tab", label))
        }
        .frame(width: 220, height: 36)
        .background(shape.fill(selected ? sid.card : sid.pill))
        .overlay { if selected { shape.strokeBorder(sid.line, lineWidth: 1) } }
        .clipShape(shape)
    }
}

/// The tab switcher button of a wide screen: the tab count in a rounded square.
struct TabCountButton: View {
    let count: Int
    let onClick: () -> Void

    var body: some View {
        ToolButton(description: tplural("browser_tabs_button", count), dimmed: false, onClick: onClick) { TabBox(count: count) }
            .frame(width: 52)
    }
}

/// The line that shows how far a page has loaded (`.progress`): 3 pt of the brand colour with a rounded end. It fades out
/// when the load is over, and starts again from nothing on the next one. `fraction` is 0 to 1, and 0 while nothing loads.
struct ProgressLine: View {
    @Environment(\.sid) private var sid
    let fraction: Double
    /// How much of the width the line covers; it stays where it was while the line fades out.
    @State private var reach: Double = 0

    var body: some View {
        GeometryReader { geo in
            UnevenRoundedRectangle(bottomTrailingRadius: 3, topTrailingRadius: 3, style: .continuous)
                .fill(sid.brand)
                .frame(width: geo.size.width * min(max(reach, 0), 1))
        }
        .frame(height: 3)
        .opacity(fraction > 0 ? 1 : 0)
        .animation(.easeInOut(duration: 0.25), value: fraction > 0)
        .onAppear { reach = fraction }
        .onChange(of: fraction) { old, new in
            if new > 0 && old == 0 {
                // A new load starts from nothing, unseen, while the line fades in.
                var now = Transaction()
                now.disablesAnimations = true
                withTransaction(now) { reach = new }
            } else {
                withAnimation(.chromeEase(0.3)) { reach = new > 0 ? new : 1 }
            }
        }
        .accessibilityHidden(true)
    }
}

/// A `ProgressLine` that follows one page. It watches the page alone, so a load does not make the whole screen draw again.
struct PageProgressLine: View {
    @ObservedObject var page: PageController

    var body: some View {
        ProgressLine(fraction: page.progress)
    }
}

/// The load line under the bar of a wide screen; it keeps its room while idle so the page does not jump.
struct LoadingBar: View {
    let page: PageController?

    var body: some View {
        ZStack(alignment: .leading) {
            Color.clear
            if let page {
                PageProgressLine(page: page).id(page.tabID)
            }
        }
        .frame(height: 3)
        .accessibilityHidden(true)
    }
}
