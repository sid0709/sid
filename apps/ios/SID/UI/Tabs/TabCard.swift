import SwiftUI

extension MobileTab {
    /// What a tab is called: the page's own title, else its host, else the start page's name.
    var displayTitle: String {
        if isStartPage { return t("tabs_new_tab_title") }
        if !title.isEmpty { return title }
        let host = displayHost(address: address)
        return host.isEmpty ? address : host
    }
}

/// One tab in the switcher: a picture of the page, its name and a close button.
struct TabCard: View {
    let tab: MobileTab
    let selected: Bool
    let preview: UIImage?
    let onSelect: () -> Void
    let onClose: () -> Void
    let onMoveToStart: () -> Void
    let onDuplicate: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                if tab.private {
                    Image(systemName: "eyeglasses").font(.caption).foregroundStyle(.purple)
                        .accessibilityLabel(t("ios_tab_card_private"))
                }
                Text(tab.displayTitle).font(.footnote.weight(.semibold)).lineLimit(1)
                Spacer(minLength: 4)
                Button(action: onClose) {
                    Image(systemName: "xmark.circle.fill").font(.title3).foregroundStyle(.secondary)
                        .frame(minWidth: 32, minHeight: 32)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t("tabs_close_tab", tab.displayTitle))
            }
            .padding(.leading, 10)
            .padding(.trailing, 2)
            Button(action: onSelect) {
                thumbnail
                    .frame(maxWidth: .infinity)
                    .frame(height: 170)
                    .clipped()
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(tab.displayTitle)
            .accessibilityAddTraits(selected ? [.isSelected, .isButton] : .isButton)
            .accessibilityValue(selected ? t("ios_tab_card_selected") : "")
        }
        .background(Color(.secondarySystemBackground))
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(selected ? Color.accentColor : Color.clear, lineWidth: 3)
        )
        .contextMenu {
            Button(action: onMoveToStart) { Label(t("tabs_move_to_start"), systemImage: "arrow.up.to.line") }
            if !tab.isStartPage {
                Button(action: onDuplicate) { Label(t("ios_tabs_duplicate"), systemImage: "plus.square.on.square") }
            }
            Button(role: .destructive, action: onClose) { Label(t("common_close"), systemImage: "xmark") }
        }
    }

    @ViewBuilder
    private var thumbnail: some View {
        if let preview {
            Image(uiImage: preview)
                .resizable()
                .scaledToFill()
                .frame(maxHeight: .infinity, alignment: .top)
        } else {
            ZStack {
                Color(.tertiarySystemBackground)
                Image(systemName: tab.isStartPage ? "plus.square" : "globe")
                    .font(.largeTitle)
                    .foregroundStyle(.tertiary)
            }
        }
    }
}
