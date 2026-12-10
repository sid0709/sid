import SwiftUI

/// How long a message stays over the page.
private let toastSeconds = 3.2

/// The toast's colours (`--inv`, `--inv-ink`, `--inv-acc`): dark on a light page, light on a dark one, lilac when private.
private struct ToastColors {
    let ground: Color
    let ink: Color
    let accent: Color

    init(_ sid: SidPalette) {
        if SidGlassSystem.isLiquid {
            // on iOS 26 the toast is glass: it wears the colours of the look, not their opposite
            ground = .clear
            ink = sid.ink
            accent = sid.accent
        } else if sid.isPrivate {
            ground = Color(hex: 0xE7DEFF)
            ink = Color(hex: 0x1B1433)
            accent = Color(hex: 0x4B2FBF)
        } else if sid.dark {
            ground = Color(hex: 0xE9EDF5)
            ink = Color(hex: 0x101521)
            accent = Color(hex: 0x2750D6)
        } else {
            ground = Color(hex: 0x1D2433)
            ink = Color(hex: 0xF2F5FB)
            accent = Color(hex: 0x9DB8FF)
        }
    }
}

/// The message over the page (the design's `.toast`): it goes by itself after a few seconds, or when its action was taken.
/// `bottom` is how far above the foot of the screen it rests. It stays drawn while it fades out.
struct ChromeToastHost: View {
    @Environment(\.sid) private var sid
    @ObservedObject var chrome: ChromeState
    let bottom: CGFloat
    @State private var held: ChromeToast?
    @State private var shown = false

    var body: some View {
        let current = chrome.toast
        ZStack {
            if let toast = current ?? held {
                card(toast)
                    .offset(y: shown ? 0 : 14)
                    .animation(.chromeEase(0.32), value: shown)
                    .opacity(shown ? 1 : 0)
                    .animation(.easeInOut(duration: 0.22), value: shown)
            }
        }
        .padding(.horizontal, 14)
        .padding(.bottom, bottom)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .allowsHitTesting(current != nil)
        .onChange(of: current?.id) { _, id in
            if id != nil {
                held = current
                DispatchQueue.main.async { shown = true }
            } else {
                withAnimation(.chromeEase(0.32), completionCriteria: .removed) {
                    shown = false
                } completion: {
                    if !shown { held = nil }
                }
            }
        }
        .task(id: current?.id) {
            guard let current else { return }
            try? await Task.sleep(for: .seconds(toastSeconds))
            chrome.dismissToast(current)
        }
    }

    private func card(_ toast: ChromeToast) -> some View {
        let colors = ToastColors(sid)
        return HStack(spacing: 12) {
            ChromeText(toast.text, 14, color: colors.ink, line: 1.35)
            if let label = toast.actionLabel, let action = toast.action {
                Button {
                    chrome.dismissToast(toast)
                    action()
                } label: {
                    ChromeText(label, 14, weight: 750, color: colors.accent, line: 1.35, maxLines: 1)
                        .padding(.horizontal, 4)
                        .padding(.vertical, 6)
                        .contentShape(Rectangle())
                }
                .buttonStyle(ChromeFlat())
            }
        }
        .padding(.init(top: 12, leading: 16, bottom: 12, trailing: 14))
        .sidGlass(RoundedRectangle(cornerRadius: 16, style: .continuous), fallback: colors.ground, tint: sid.chrome.opacity(0.5), interactive: false)
        // `box-shadow: 0 14px 34px rgba(0,0,0,.3)` (the glass of iOS 26 has a shadow of its own, so a lighter one)
        .shadow(color: .black.opacity(SidGlassSystem.isLiquid ? 0.16 : 0.3), radius: 17, x: 0, y: 14)
        .accessibilityElement(children: .contain)
    }
}
