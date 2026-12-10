import SwiftUI

/// What the tabs remember besides Rust's model (which owns their order, selection and session): groups, when each tab was
/// last in front, archived tabs, and the Face ID lock of the private set. The store owns one (`BrowserStore.tabExtras`).
@MainActor
final class TabExtras: ObservableObject {
    unowned let store: BrowserStore

    init(store: BrowserStore) {
        self.store = store
    }
}

/// The groups of Settings the tabs add (the lock of private tabs, closing old tabs).
struct TabsSettingsGroup: View {
    var body: some View {
        EmptyView()
    }
}

/// What covers the whole screen while the private tabs are locked.
struct TabLockLayer: View {
    var body: some View {
        EmptyView()
    }
}
