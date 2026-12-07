import SwiftUI
import UIKit

// Pieces the library screens (bookmarks, history, reading list, downloads) share.

/// A short message over the bottom of a library screen. The screens cover the browser, so its own toast would be
/// hidden; this one is drawn by the screen itself, as Android's snackbar is.
private struct LibraryMessageModifier: ViewModifier {
    @Binding var message: String?

    func body(content: Content) -> some View {
        content
            .overlay(alignment: .bottom) {
                if let text = message {
                    Text(text)
                        .font(.subheadline)
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)
                        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .shadow(color: .black.opacity(0.15), radius: 6, y: 2)
                        .padding(.horizontal, 24)
                        .padding(.bottom, 24)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                        .task(id: text) {
                            UIAccessibility.post(notification: .announcement, argument: text)
                            try? await Task.sleep(for: .seconds(2.5))
                            if !Task.isCancelled, message == text { message = nil }
                        }
                }
            }
            .animation(.easeInOut(duration: 0.2), value: message)
    }
}

extension View {
    /// Shows `message` at the bottom for a moment, then clears it.
    func libraryMessage(_ message: Binding<String?>) -> some View {
        modifier(LibraryMessageModifier(message: message))
    }
}

/// The context menu entries every page row shares: open in a new tab, in a private tab, copy the link, share it.
struct PageMenuItems: View {
    @EnvironmentObject private var store: BrowserStore
    let address: String
    @Binding var message: String?

    var body: some View {
        Button {
            store.openTab(address, inPrivate: false, background: true)
            message = t("browser_opened_new_tab")
        } label: {
            Label(t("common_open_in_new_tab"), systemImage: "plus.square.on.square")
        }
        Button {
            store.openTab(address, inPrivate: true, background: true)
            message = t("browser_opened_private_tab")
        } label: {
            Label(t("common_open_in_private_tab"), systemImage: "eyeglasses")
        }
        Button {
            store.copyLink(address)
            message = t("library_link_copied")
        } label: {
            Label(t("common_copy_link"), systemImage: "doc.on.doc")
        }
        Button {
            store.shareLink(address)
        } label: {
            Label(t("common_share"), systemImage: "square.and.arrow.up")
        }
    }
}

/// A row that shows a page: an icon, the title (the address when it has none) and a line of detail.
struct PageRowLabel: View {
    let title: String
    let address: String
    let detail: String
    var systemImage = "globe"
    var titleLines = 1

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: systemImage)
                .font(.title3)
                .foregroundStyle(.secondary)
                .frame(minWidth: 28)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(title.isEmpty ? address : title)
                    .font(.body)
                    .lineLimit(titleLines)
                    .truncationMode(.tail)
                Text(detail)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// What a list says when it has nothing to show.
struct LibraryEmpty: View {
    let title: String
    var message: String?
    let systemImage: String

    var body: some View {
        if let message {
            ContentUnavailableView(title, systemImage: systemImage, description: Text(message))
        } else {
            ContentUnavailableView(title, systemImage: systemImage)
        }
    }
}

/// The host to show for an address, or the address itself when it has none.
func hostOrAddress(_ address: String) -> String {
    let host = displayHost(address: address)
    return host.isEmpty ? address : host
}

/// A Done button for the top bar of a screen shown over the browser.
struct DoneButton: View {
    let action: () -> Void

    var body: some View {
        Button(t("common_done"), action: action)
            .fontWeight(.semibold)
    }
}
