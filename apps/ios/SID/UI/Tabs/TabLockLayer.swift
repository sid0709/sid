import SwiftUI

// What stands between the private tabs and anyone else: a layer over the whole browser, drawn by `BrowserView` last of all.
// While the private tabs are locked and in front it shows a panel of glass that asks for Face ID (or Touch ID, or the
// passcode); while the app is out of focus with the lock on and private tabs in front, it shows a plain shade, so that the
// picture the app switcher keeps of the app shows nothing of them.

struct TabLockLayer: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        TabLockContent(extras: store.tabExtras)
    }
}

private struct TabLockContent: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.scenePhase) private var phase
    @ObservedObject var extras: TabExtras
    @ObservedObject private var prefs = TabExtrasPrefs.shared

    var body: some View {
        let front = store.state.privateMode
        let locked = front && extras.privateLocked
        let hidden = front && prefs.lockPrivate && phase != .active
        ZStack {
            if locked {
                TabLockPanel(extras: extras).transition(.opacity)
            } else if hidden {
                TabLockShade()
            }
        }
        .animation(.sidGlassQuick, value: locked)
    }
}

/// Nothing at all of the page: the ground colour and the mask, drawn at once (the picture of the app is taken as it leaves).
private struct TabLockShade: View {
    @Environment(\.sid) private var sid

    var body: some View {
        ZStack {
            sid.bg
            SidIcon("mask", size: 54, tint: sid.muted)
        }
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }
}

/// The panel: two soft lights that drift behind a card of glass with the mask, a few words, and the two buttons.
private struct TabLockPanel: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var calm
    @ObservedObject var extras: TabExtras
    @State private var asking = false
    @State private var drift = false

    var body: some View {
        ZStack {
            backdrop
            card
        }
        .ignoresSafeArea()
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        // The system's own sheet comes up with the panel when the app is in front; when the panel was made as the app left,
        // it comes up as the app returns (and not again when that sheet itself takes the focus for a moment).
        .task { if phase == .active { await ask() } }
        .onChange(of: phase) { old, now in
            if old == .background && now == .active { Task { await ask() } }
        }
    }

    private func ask() async {
        guard !asking, extras.privateLocked else { return }
        asking = true
        _ = await extras.unlock()
        asking = false
    }

    /// The ground, and two blurred lights for the glass to bend.
    private var backdrop: some View {
        ZStack {
            sid.bg
            Circle()
                .fill(sid.brand.opacity(0.55))
                .frame(width: 320, height: 320)
                .blur(radius: 70)
                .offset(x: drift ? -90 : 80, y: drift ? -190 : -130)
            Circle()
                .fill(Color(hex: 0x8B5CF6).opacity(0.42))
                .frame(width: 280, height: 280)
                .blur(radius: 70)
                .offset(x: drift ? 110 : -70, y: drift ? 160 : 220)
        }
        .animation(calm ? nil : .easeInOut(duration: 7).repeatForever(autoreverses: true), value: drift)
        .onAppear { drift = true }
        .accessibilityHidden(true)
    }

    private var card: some View {
        VStack(spacing: 22) {
            SidIcon("mask", size: 34, tint: sid.ink)
                .frame(width: 78, height: 78)
                .sidPane(Circle(), fallback: SidGlassFallback(wash: sid.card.opacity(0.7), line: sid.line))
            VStack(spacing: 6) {
                SheetText(t("ios_tx_lock_title"), size: 22, weight: 700, spacing: -0.02, align: .center)
                SheetText(t("ios_tx_lock_message"), size: 14.5, color: sid.muted, lineHeight: 1.5, align: .center)
            }
            VStack(spacing: 8) {
                Button { Task { await ask() } } label: {
                    HStack(spacing: 8) {
                        SidIcon("face", size: 22, tint: sid.onAccent)
                        SheetText(t("ios_tx_lock_unlock"), size: 15.5, color: sid.onAccent, weight: 700, maxLines: 1)
                    }
                    .frame(maxWidth: .infinity)
                    .frame(height: 52)
                    .sidPane(
                        Capsule(), tint: sid.accent, interactive: true,
                        fallback: SidGlassFallback(wash: sid.accent))
                    .contentShape(Capsule())
                }
                .sidGlassTouch()
                Button { store.setPrivateMode(false) } label: {
                    SheetText(t("ios_tx_lock_leave"), size: 15, color: sid.accent, weight: 650, maxLines: 1)
                        .frame(maxWidth: .infinity)
                        .frame(height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(EdgeInsets(top: 30, leading: 24, bottom: 18, trailing: 24))
        .frame(maxWidth: 360)
        .sidPane(
            RoundedRectangle(cornerRadius: 36, style: .continuous),
            fallback: SidGlassFallback(wash: sid.chrome, line: sid.line)
        )
        .shadow(color: .black.opacity(sid.dark ? 0.4 : 0.16), radius: 28, x: 0, y: 14)
        .padding(24)
    }
}
