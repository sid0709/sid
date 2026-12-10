import SwiftUI

private struct LibraryTab {
    let section: Overlay
    let icon: String
    let label: String
}

/// The four lists of the library, in the order of the design's `LIB_TABS`.
private let LIBRARY_TABS: [LibraryTab] = [
    LibraryTab(section: .bookmarks, icon: "bm", label: "library_bookmarks_title"),
    LibraryTab(section: .history, icon: "clock", label: "library_history_title"),
    LibraryTab(section: .readingList, icon: "book", label: "library_reading_title"),
    LibraryTab(section: .downloads, icon: "download", label: "library_downloads_title"),
]

/// The bar that switches between the lists of the library (the design's `.lib-tabs`): an icon over a label, the open
/// one on the wash colour.
struct LibraryTabs: View {
    let current: Overlay
    let onSelect: (Overlay) -> Void
    @Namespace private var lens

    var body: some View {
        SidGlassGroup(spacing: 6) {
            HStack(spacing: 4) {
                ForEach(LIBRARY_TABS, id: \.icon) { tab in
                    LibraryTabButton(tab: tab, selected: tab.section == current, lens: lens) { onSelect(tab.section) }
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
    }
}

private struct LibraryTabButton: View {
    @Environment(\.sid) private var sid
    let tab: LibraryTab
    let selected: Bool
    /// The namespace of the lens of glass that marks the open list (iOS 26).
    let lens: Namespace.ID
    let action: () -> Void

    var body: some View {
        let ink = selected ? sid.accent : sid.muted
        Button(action: action) {
            VStack(spacing: 3) {
                SidIcon(tab.icon, size: 22, tint: ink)
                LibText(t(tab.label), size: 11.5, color: ink, weight: 640, align: .center)
                    .padding(.horizontal, 4)
            }
            .frame(maxWidth: .infinity)
            .frame(height: 58)
            .background {
                if SidGlassSystem.isLiquid {
                    // iOS 26: the open list is a lens of glass that flows from one tab to the next
                    if selected {
                        Color.clear
                            .sidGlass(RoundedRectangle(cornerRadius: 16), fallback: .clear, tint: sid.accent.opacity(0.16), interactive: true)
                            .sidGlassID("tab", in: lens)
                    }
                } else {
                    RoundedRectangle(cornerRadius: 16).fill(selected ? sid.wash : sid.wash.opacity(0))
                }
            }
            .contentShape(RoundedRectangle(cornerRadius: 16))
        }
        .buttonStyle(.plain)
        .animation(SidGlassSystem.isLiquid ? Animation.sidGlass : Animation.libCss(0.2), value: selected)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
