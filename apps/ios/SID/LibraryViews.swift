import SwiftUI

struct BookmarksView: View {
    @ObservedObject var browser: BrowserStore
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                ForEach(browser.bookmarks, id: \.address) { bookmark in
                    Button {
                        browser.navigate(bookmark.address)
                        dismiss()
                    } label: {
                        LibraryRow(title: bookmark.title, address: bookmark.address, detail: bookmark.folder)
                    }
                    .swipeActions {
                        Button("Remove", systemImage: "trash", role: .destructive) {
                            browser.removeBookmark(bookmark)
                        }
                    }
                }
            }
            .overlay {
                if browser.bookmarks.isEmpty {
                    ContentUnavailableView(
                        "No Bookmarks", systemImage: "star",
                        description: Text("Tap the star in the address bar to save a page.")
                    )
                }
            }
            .navigationTitle("Bookmarks")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
    }
}

struct HistoryView: View {
    @ObservedObject var browser: BrowserStore
    @Environment(\.dismiss) private var dismiss
    @State private var confirmingClear = false

    var body: some View {
        NavigationStack {
            List {
                ForEach(browser.history, id: \.address) { visit in
                    Button {
                        browser.navigate(visit.address)
                        dismiss()
                    } label: {
                        LibraryRow(title: visit.title, address: visit.address, detail: visit.visitedAt.map(Self.timeText))
                    }
                    .swipeActions {
                        Button("Remove", systemImage: "trash", role: .destructive) {
                            browser.removeVisit(visit)
                        }
                    }
                }
            }
            .overlay {
                if browser.history.isEmpty {
                    ContentUnavailableView(
                        "No History", systemImage: "clock",
                        description: Text("Pages you finish loading appear here.")
                    )
                }
            }
            .navigationTitle("History")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button("Clear", role: .destructive) { confirmingClear = true }
                        .disabled(browser.history.isEmpty)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .confirmationDialog("Clear all history?", isPresented: $confirmingClear, titleVisibility: .visible) {
                Button("Clear History", role: .destructive) { browser.clearHistory() }
            }
        }
    }

    private static func timeText(_ seconds: UInt64) -> String {
        Date(timeIntervalSince1970: TimeInterval(seconds)).formatted(date: .abbreviated, time: .shortened)
    }
}

private struct LibraryRow: View {
    let title: String
    let address: String
    let detail: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title.isEmpty ? address : title)
                .lineLimit(1)
            Text(detail.map { "\($0) · \(address)" } ?? address)
                .font(.caption)
                .foregroundStyle(.secondary)
                .lineLimit(1)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect)
    }
}
