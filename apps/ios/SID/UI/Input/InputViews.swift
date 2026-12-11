import SwiftUI

/// What the voice search and the scanner draw over the whole browser: the listening card rises from the bottom over a dimmed
/// page, and the scanner takes the screen.
struct InputLayer: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        InputLayerContent(input: store.input)
    }
}

private struct InputLayerContent: View {
    @ObservedObject var input: InputTools

    var body: some View {
        ZStack {
            if let scanner = input.scanner {
                CodeScannerScreen(model: scanner, onClose: { input.closeScan() })
                    .transition(.opacity.combined(with: .scale(scale: 1.04)))
                    .zIndex(1)
            }
            if let voice = input.voice {
                Color.black.opacity(0.3)
                    .ignoresSafeArea()
                    .contentShape(Rectangle())
                    .onTapGesture { input.cancelVoice() }
                    .transition(.opacity)
                    .zIndex(2)
                VStack(spacing: 0) {
                    Spacer(minLength: 0)
                    SidGlassGroup {
                        VoiceSearchCard(model: voice, onCancel: { input.cancelVoice() }, onSearch: { voice.finish() })
                            .sidGlassMaterialize()
                    }
                }
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .zIndex(3)
            }
        }
        .animation(.sidGlass, value: input.scanner != nil)
        .animation(.sidGlass, value: input.voice != nil)
    }
}

/// The two small buttons at the end of a search field: speak, and scan a code. `onSpoken` gets the words; without it they are
/// searched in the tab in front.
struct InputFieldButtons: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    var onSpoken: ((String) -> Void)?

    var body: some View {
        HStack(spacing: 0) {
            button("mic", label: t("ios_in_voice_button")) { store.input.startVoice(then: onSpoken) }
            button("qr", label: t("ios_in_scan_button")) { store.input.startScan() }
        }
    }

    private func button(_ icon: String, label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            SidIcon(icon, size: 20, tint: sid.muted)
                .frame(width: 40, height: 40)
                .contentShape(Circle())
        }
        .buttonStyle(ChromeFlat())
        .accessibilityLabel(label)
    }
}

/// The row the page menu gets for the scanner.
struct InputMenuGroup: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sheetDismiss) private var dismiss

    var body: some View {
        SheetList {
            SheetRow(t("ios_in_scan_menu"), icon: "qr") { dismiss(then: { store.input.startScan() }) }
        }
        .padding(.top, 12)
    }
}
