import SwiftUI

/// A page of the library (the design's `.lib`): the `title` and the close button, the tab bar, a search field when
/// there is a `search`, and the list in `content`. `actions` are extra round buttons before the close button. Sheets,
/// popovers and toasts of `overlays` are drawn over all of it, the toast over the sheet as in the design.
///
/// The page paints the whole screen and keeps its content out of the notch and the gesture bar itself, so it does not
/// matter whether its host leaves the safe area to it. The close button and the tab bar change `store.overlay`: the
/// library is one screen with four lists, and the host keeps it on screen while the list changes.
struct LibraryPage<Actions: View, Content: View>: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    let section: Overlay
    let title: String
    @ObservedObject var overlays: LibraryOverlays
    let search: LibrarySearch?
    let actions: Actions
    let content: Content
    /// Widest a page gets: on a tablet the list stays a readable column in the middle.
    private static var maxWidth: CGFloat { 720 }
    /// How big the page is: when the device turns, the safe area of the window changes with it, and a change here
    /// makes the page read that again.
    @State private var screen = CGSize.zero

    init(
        section: Overlay, title: String, overlays: LibraryOverlays, search: LibrarySearch? = nil,
        @ViewBuilder actions: () -> Actions, @ViewBuilder content: () -> Content
    ) {
        self.section = section
        self.title = title
        self.overlays = overlays
        self.search = search
        self.actions = actions()
        self.content = content()
    }

    var body: some View {
        let insets = windowInsets()
        ZStack(alignment: .top) {
            sid.bg
            VStack(spacing: 0) {
                header
                LibraryTabs(current: section) { store.overlay = $0 }
                if let search {
                    LibrarySearchBar(search: search)
                        .padding(EdgeInsets(top: 4, leading: 16, bottom: 6, trailing: 16))
                }
                content
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }
            .padding(.top, insets.top)
            .padding(.leading, insets.leading)
            .padding(.trailing, insets.trailing)
            .frame(maxWidth: Self.maxWidth)
        }
        .ignoresSafeArea(.container)
        .onGeometryChange(for: CGSize.self, of: { $0.size }) { screen = $0 }
        .accessibilityAction(.escape) { store.overlay = nil }
        .sidSheet(isPresented: overlays.sheetPresented, label: overlays.shownSheet?.label) {
            if let sheet = overlays.shownSheet {
                sheet.content { overlays.closeSheet() }
                    .id(sheet.id)
            }
        }
        .overlay { LibraryPopoverLayer(overlays: overlays) }
        .overlay { LibraryToastHost(overlays: overlays) }
        .environmentObject(overlays)
        .onDisappear { overlays.reset() }
    }

    /// The top of a page (the design's `.ov-head`): the title at 28 pt, `actions`, and the close button.
    private var header: some View {
        HStack(spacing: 10) {
            LibText(title, size: 28, weight: 760, tracking: -0.025)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
            actions
            LibraryHeaderButton(icon: "x", label: t("common_close")) { store.overlay = nil }
        }
        .padding(EdgeInsets(top: 14, leading: 20, bottom: 6, trailing: 14))
    }
}

/// A round 44 pt button of a page's header (the design's `.ic-btn`): an `icon` on the wash colour, named `label` for
/// screen readers.
struct LibraryHeaderButton: View {
    @Environment(\.sid) private var sid
    let icon: String
    let label: String
    var enabled = true
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            SidIcon(icon)
                .frame(width: 44, height: 44)
        }
        .buttonStyle(LibraryPressStyle(rest: sid.wash.unlessLiquid, held: sid.pill.unlessLiquid, shape: Circle()))
        .sidGlass(Circle(), fallback: .clear, interactive: true)
        .opacity(enabled ? 1 : 0.4)
        .disabled(!enabled)
        .accessibilityLabel(label)
    }
}
