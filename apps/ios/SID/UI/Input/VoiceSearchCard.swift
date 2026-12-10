import SwiftUI

/// The card that comes up from the bottom while the app listens: a pane of glass with bars that move with the voice, the
/// words as they are heard, and two buttons. When listening is not possible it says why, and where to change it.
struct VoiceSearchCard: View {
    @Environment(\.sid) private var sid
    @ObservedObject var model: VoiceSearchModel
    let onCancel: () -> Void
    let onSearch: () -> Void

    var body: some View {
        VStack(spacing: 18) {
            heading
            switch model.phase {
            case .asking, .listening:
                VoiceBars(level: model.level, live: model.phase == .listening)
                transcript
                buttons
            case .denied:
                notice(t("ios_in_voice_denied"), settings: true)
            case .unavailable:
                notice(t("ios_in_voice_unavailable"), settings: false)
            case .needsDevice:
                notice(t("ios_in_voice_device_only"), settings: false)
            case .failed:
                notice(t("ios_in_voice_failed"), settings: false)
            }
        }
        .padding(EdgeInsets(top: 22, leading: 22, bottom: 18, trailing: 22))
        .frame(maxWidth: 520)
        .sidPane(
            RoundedRectangle(cornerRadius: 36, style: .continuous),
            fallback: SidGlassFallback(wash: sid.chrome, line: sid.line)
        )
        .shadow(color: .black.opacity(sid.dark ? 0.4 : 0.18), radius: 30, x: 0, y: 14)
        .padding(.horizontal, 12)
        .padding(.bottom, 8)
        .animation(.sidGlassQuick, value: model.phase)
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, onCancel)
    }

    private var heading: some View {
        HStack(spacing: 8) {
            SidIcon("mic", size: 20, tint: sid.accent)
            SheetText(
                model.phase == .listening ? t("ios_in_voice_listening") : t("ios_in_voice_title"), size: 14.5, color: sid.muted,
                weight: 650, maxLines: 1)
        }
        .frame(maxWidth: .infinity)
    }

    /// What was heard, big; before the first word, a hint of what to say.
    private var transcript: some View {
        ZStack {
            if model.text.isEmpty {
                SheetText(t("ios_in_voice_hint"), size: 20, color: sid.muted.opacity(0.8), weight: 600, align: .center)
                    .transition(.opacity)
            } else {
                SheetText(model.text, size: 24, weight: 700, spacing: -0.02, align: .center)
                    .transition(.opacity)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 64)
        .animation(.sidGlassQuick, value: model.text.isEmpty)
        .accessibilityLabel(model.text.isEmpty ? t("ios_in_voice_hint") : model.text)
    }

    private var buttons: some View {
        HStack(spacing: 10) {
            Button(action: onCancel) {
                SheetText(t("common_cancel"), size: 15.5, weight: 700, maxLines: 1)
                    .frame(maxWidth: .infinity)
                    .frame(height: 50)
                    .sidPane(Capsule(), interactive: true, fallback: SidGlassFallback(wash: sid.wash, line: sid.line))
                    .contentShape(Capsule())
            }
            .sidGlassTouch()
            Button(action: onSearch) {
                SheetText(t("ios_in_voice_search"), size: 15.5, color: sid.onAccent, weight: 700, maxLines: 1)
                    .frame(maxWidth: .infinity)
                    .frame(height: 50)
                    .sidPane(Capsule(), tint: sid.accent, interactive: true, fallback: SidGlassFallback(wash: sid.accent))
                    .contentShape(Capsule())
            }
            .sidGlassTouch()
            .disabled(model.text.isEmpty)
            .opacity(model.text.isEmpty ? 0.45 : 1)
        }
    }

    private func notice(_ message: String, settings: Bool) -> some View {
        VStack(spacing: 14) {
            SheetText(message, size: 15, color: sid.muted, lineHeight: 1.5, align: .center)
            HStack(spacing: 10) {
                Button(action: onCancel) {
                    SheetText(t("common_cancel"), size: 15.5, weight: 700, maxLines: 1)
                        .frame(maxWidth: .infinity)
                        .frame(height: 50)
                        .sidPane(Capsule(), interactive: true, fallback: SidGlassFallback(wash: sid.wash, line: sid.line))
                        .contentShape(Capsule())
                }
                .sidGlassTouch()
                if settings {
                    Button {
                        if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
                    } label: {
                        SheetText(t("ios_in_open_settings"), size: 15.5, color: sid.onAccent, weight: 700, maxLines: 1)
                            .frame(maxWidth: .infinity)
                            .frame(height: 50)
                            .sidPane(Capsule(), tint: sid.accent, interactive: true, fallback: SidGlassFallback(wash: sid.accent))
                            .contentShape(Capsule())
                    }
                    .sidGlassTouch()
                }
            }
        }
    }
}

/// Bars that rise and fall with the voice: the middle ones are the tallest, and each moves a little out of step with its
/// neighbours. They are still when the person has asked the system for less motion.
private struct VoiceBars: View {
    @Environment(\.sid) private var sid
    @Environment(\.accessibilityReduceMotion) private var calm
    let level: Float
    let live: Bool
    private let count = 13

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: !live || calm)) { timeline in
            let time = timeline.date.timeIntervalSinceReferenceDate
            HStack(spacing: 5) {
                ForEach(0 ..< count, id: \.self) { index in
                    Capsule()
                        .fill(LinearGradient(colors: [sid.accent, sid.brand], startPoint: .top, endPoint: .bottom))
                        .frame(width: 5, height: height(of: index, at: time))
                }
            }
            .frame(height: 64)
        }
        .accessibilityHidden(true)
    }

    private func height(of index: Int, at time: Double) -> CGFloat {
        let middle = Double(count - 1) / 2
        let shape = 0.3 + 0.7 * (1 - abs(Double(index) - middle) / (middle + 1))
        let wave = calm ? 0.7 : 0.5 + 0.5 * sin(time * 7 + Double(index) * 0.65)
        let loudness = min(1, Double(level) * 1.7 + 0.06)
        return CGFloat(8 + 54 * loudness * wave * shape)
    }
}
