import SwiftUI

/// Voice search and the code scanner: which of them is on the screen, and what a spoken search does. The store owns one
/// (`BrowserStore.input`); `InputLayer` draws what it says, and the buttons of the address bar, the new tab page and the page
/// menu start them.
@MainActor
final class InputTools: ObservableObject {
    unowned let store: BrowserStore

    /// The listening card is up while this is not nil.
    @Published private(set) var voice: VoiceSearchModel?
    /// The scanner is up while this is not nil.
    @Published private(set) var scanner: CodeScanModel?

    init(store: BrowserStore) {
        self.store = store
    }

    // MARK: Voice

    /// Opens the listening card. What is said goes to `then`; with none it is searched in the tab in front. In a private tab
    /// the words are recognised on this device or not at all.
    func startVoice(then: ((String) -> Void)? = nil) {
        guard voice == nil else { return }
        closeScan()
        let model = VoiceSearchModel(onDeviceOnly: store.state.privateMode)
        model.onFinish = { [weak self] words in self?.spoken(words, then: then) }
        voice = model
        model.start()
    }

    func cancelVoice() {
        voice?.cancel()
        voice = nil
    }

    private func spoken(_ words: String, then: ((String) -> Void)?) {
        voice = nil
        let clean = words.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { return }
        if let then {
            then(clean)
        } else {
            store.navigate(clean)
        }
    }

    // MARK: Scanner

    func startScan() {
        cancelVoice()
        guard scanner == nil else { return }
        scanner = CodeScanModel()
    }

    func closeScan() {
        scanner?.stop()
        scanner = nil
    }
}
