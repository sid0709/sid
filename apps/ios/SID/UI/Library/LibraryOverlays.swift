import SwiftUI

/// A message over the list (the design's `toast(msg)`).
struct LibraryToast: Identifiable {
    let id = UUID()
    let text: String
}

/// A popover that is open: where it grows from (in the window) and the lines it holds, stacked.
struct LibraryPopoverRequest: Identifiable {
    let id = UUID()
    let anchor: CGRect
    let content: AnyView
}

/// What a library page draws over its list: one sheet at a time (the design's `openSheet`), one popover and a toast.
/// The page keeps them in its sheet, popover and toast layers, so each can slide away after the screen that opened
/// it has moved on.
@MainActor
final class LibraryOverlays: ObservableObject {
    @Published private(set) var sheet: LibrarySheet?
    @Published private(set) var toast: LibraryToast?
    @Published private(set) var popover: LibraryPopoverRequest?
    /// The sheet that was open last: it stays drawn while it slides away.
    private(set) var shownSheet: LibrarySheet?

    func open(_ sheet: LibrarySheet) {
        shownSheet = sheet
        self.sheet = sheet
    }

    func closeSheet() {
        sheet = nil
    }

    /// The sheet layer's switch: the layer sets it to false when the scrim is tapped or the sheet is dragged away.
    var sheetPresented: Binding<Bool> {
        Binding(
            get: { self.sheet != nil },
            set: { if !$0 { self.closeSheet() } }
        )
    }

    func showToast(_ text: String) {
        toast = LibraryToast(text: text)
    }

    func dismissToast(_ shown: LibraryToast) {
        if toast?.id == shown.id { toast = nil }
    }

    /// Opens a popover with `items` (its lines) that grows out of the view at `anchor`.
    func showPopover<Items: View>(anchor: CGRect, @ViewBuilder items: () -> Items) {
        popover = LibraryPopoverRequest(anchor: anchor, content: AnyView(VStack(spacing: 0) { items() }))
    }

    func closePopover() {
        popover = nil
    }

    /// Lets go of everything. What a sheet or a popover holds refers back to the screen that owns these, so the page
    /// calls this when it goes away.
    func reset() {
        sheet = nil
        shownSheet = nil
        toast = nil
        popover = nil
    }
}
