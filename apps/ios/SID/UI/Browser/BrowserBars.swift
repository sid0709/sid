import SwiftUI

/// The thin bar under the address bar that fills while a page loads. It watches the page alone, so a load does
/// not make the whole screen draw again.
struct LoadingBar: View {
    let page: PageController?

    var body: some View {
        ZStack(alignment: .leading) {
            Color.clear
            if let page {
                LoadingFill(page: page)
            }
        }
        .frame(height: 2)
        .accessibilityHidden(true)
    }
}

private struct LoadingFill: View {
    @ObservedObject var page: PageController

    var body: some View {
        GeometryReader { geometry in
            Rectangle()
                .fill(Color.accentColor)
                .frame(width: geometry.size.width * page.progress)
                .opacity(page.progress > 0 ? 1 : 0)
                .animation(.easeOut(duration: 0.2), value: page.progress)
        }
    }
}

/// The bar at the bottom of a phone's screen.
struct BottomBar: View {
    let tab: MobileTab?
    let tabCount: Int
    let onBack: () -> Void
    let onForward: () -> Void
    let onNewTab: () -> Void
    let onTabs: () -> Void
    let onMenu: () -> Void

    var body: some View {
        HStack {
            barButton("chevron.left", t("browser_back"), enabled: tab?.canGoBack == true, action: onBack)
            barButton("chevron.right", t("browser_forward"), enabled: tab?.canGoForward == true, action: onForward)
            barButton("plus", t("common_new_tab"), action: onNewTab)
            TabCountButton(count: tabCount, action: onTabs)
                .frame(maxWidth: .infinity, minHeight: 44)
            barButton("ellipsis", t("browser_menu"), action: onMenu)
        }
        .padding(.horizontal, 8)
        .background(.bar, ignoresSafeAreaEdges: .bottom)
    }

    private func barButton(_ symbol: String, _ label: String, enabled: Bool = true, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.title3)
                .frame(maxWidth: .infinity, minHeight: 44)
        }
        .disabled(!enabled)
        .accessibilityLabel(label)
    }
}

/// The square with the number of open tabs.
struct TabCountButton: View {
    let count: Int
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(count > 99 ? t("browser_many_tabs") : "\(count)")
                .font(.caption.weight(.bold))
                .minimumScaleFactor(0.6)
                .lineLimit(1)
                .frame(width: 26, height: 26)
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(lineWidth: 2))
                .accessibilityHidden(true)
                .frame(minWidth: 44, minHeight: 44)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(tplural("browser_tabs_button", count))
    }
}

/// The row of tabs at the top of a wide screen.
struct TabStrip: View {
    let tabs: [MobileTab]
    let activeID: UInt64?
    let onSelect: (UInt64) -> Void
    let onClose: (UInt64) -> Void
    let onNewTab: () -> Void

    var body: some View {
        HStack(spacing: 4) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(tabs, id: \.id) { tab in
                        HStack(spacing: 6) {
                            Button { onSelect(tab.id) } label: {
                                Text(label(of: tab))
                                    .font(.subheadline)
                                    .lineLimit(1)
                                    .frame(maxWidth: 160, alignment: .leading)
                            }
                            Button { onClose(tab.id) } label: {
                                Image(systemName: "xmark").font(.caption.weight(.semibold))
                            }
                            .accessibilityLabel(t("tabs_close_tab", label(of: tab)))
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 8)
                        .background(tab.id == activeID ? Color.accentColor.opacity(0.18) : Color.secondary.opacity(0.12))
                        .clipShape(.rect(cornerRadius: 8))
                        .accessibilityElement(children: .contain)
                        .accessibilityAddTraits(tab.id == activeID ? .isSelected : [])
                    }
                }
            }
            Button(action: onNewTab) { Image(systemName: "plus").frame(width: 36, height: 36) }
                .accessibilityLabel(t("common_new_tab"))
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 12)
        .padding(.top, 6)
    }

    private func label(of tab: MobileTab) -> String {
        if tab.isStartPage { return t("tabs_new_tab_title") }
        if !tab.title.isEmpty { return tab.title }
        let host = displayHost(address: tab.address)
        return host.isEmpty ? tab.address : host
    }
}

/// Find in page: the words, next and previous match, close.
struct FindBar: View {
    @EnvironmentObject private var store: BrowserStore
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 8) {
            TextField(t("find_hint"), text: $text)
                .textFieldStyle(.roundedBorder)
                .focused($focused)
                .submitLabel(.search)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .onChange(of: text) { _, new in store.findQuery(new) }
                .onSubmit { store.findQuery(text) }
            if let find = store.find, !find.query.isEmpty, !find.matched {
                Text(t("find_none")).font(.footnote).foregroundStyle(.secondary).lineLimit(1)
            }
            Button { store.findQuery(text, backwards: true) } label: { Image(systemName: "chevron.up") }
                .accessibilityLabel(t("find_previous"))
            Button { store.findQuery(text) } label: { Image(systemName: "chevron.down") }
                .accessibilityLabel(t("find_next"))
            Button { store.closeFindBar() } label: { Image(systemName: "xmark.circle.fill") }
                .accessibilityLabel(t("find_close"))
        }
        .buttonStyle(.borderless)
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(.bar)
        .onAppear { focused = true }
    }
}
