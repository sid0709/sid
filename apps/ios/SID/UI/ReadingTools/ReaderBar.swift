import SwiftUI

/// The bar that floats over a page in reader view: the looks of the text, read aloud, and the way out. One pill of glass.
struct ReaderBar: View {
    @ObservedObject var reading: ReadingTools
    @ObservedObject var speaker: ReadAloud
    let speaking: Bool

    var body: some View {
        SidGlassGroup(spacing: 12) {
            SidGlassPill(height: 54, horizontal: 8) {
                SidBarButton(icon: "text", description: t("ios_rd_looks"), active: reading.readerPanelOpen) {
                    withAnimation(.sidGlass) { reading.readerPanelOpen.toggle() }
                    sidHaptic(.light)
                }
                SidBarButton(
                    icon: speaking ? "stop" : "volume", description: t(speaking ? "ios_ra_stop" : "ios_ra_start"), active: speaking
                ) {
                    if speaking { speaker.stop() } else { reading.startReadAloud() }
                }
                SidBarButton(icon: "x", description: t("ios_rd_close")) {
                    if let page = reading.store.activePage { reading.exitReader(page) }
                }
            }
            .sidGlassMaterialize()
        }
        .transition(.scale(scale: 0.88, anchor: .bottom).combined(with: .opacity))
    }
}

/// The panel over the bar: the colours of the page, the letters, the size. Each choice is made on the page at once.
struct ReaderPanel: View {
    @Environment(\.sid) private var sid
    @ObservedObject var reading: ReadingTools
    @ObservedObject var prefs: ReaderPrefs

    var body: some View {
        VStack(spacing: 16) {
            HStack(spacing: 14) {
                ForEach(ReaderTheme.allCases, id: \.self) { theme in swatch(theme) }
            }
            HStack(spacing: 8) {
                fontChip(.sans, label: t("ios_rd_font_sans"))
                fontChip(.serif, label: t("ios_rd_font_serif"))
            }
            sizeRow
        }
        .padding(18)
        .frame(maxWidth: 340)
        .sidPane(
            RoundedRectangle(cornerRadius: 30, style: .continuous),
            fallback: SidGlassFallback(wash: sid.chrome, line: sid.line))
        .shadow(color: .black.opacity(sid.dark ? 0.4 : 0.16), radius: 22, x: 0, y: 10)
        .transition(.scale(scale: 0.9, anchor: .bottom).combined(with: .opacity))
    }

    /// A round sample of a theme: its page colour with "Aa" in its ink; the chosen one has a ring.
    private func swatch(_ theme: ReaderTheme) -> some View {
        let colors = Self.colors(of: theme)
        let chosen = prefs.theme == theme
        return Button {
            withAnimation(.sidGlassQuick) { reading.setReaderTheme(theme) }
            sidHaptic(.light)
        } label: {
            ZStack {
                if theme == .auto {
                    Circle().fill(
                        LinearGradient(
                            stops: [.init(color: Color(hex: 0xFFFFFF), location: 0.5), .init(color: Color(hex: 0x141416), location: 0.5)],
                            startPoint: .topLeading, endPoint: .bottomTrailing))
                } else {
                    Circle().fill(colors.page)
                }
                SheetText("Aa", size: 15, color: theme == .auto ? Color(hex: 0x888890) : colors.ink, weight: 700)
            }
            .frame(width: 50, height: 50)
            .overlay { Circle().strokeBorder(sid.line, lineWidth: 1) }
            .padding(3)
            .overlay { Circle().strokeBorder(chosen ? sid.accent : Color.clear, lineWidth: 2.5) }
            .scaleEffect(chosen ? 1.04 : 1)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Self.name(of: theme))
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    private func fontChip(_ font: ReaderFont, label: String) -> some View {
        let chosen = prefs.font == font
        let shape = Capsule()
        return Button {
            withAnimation(.sidGlassQuick) { reading.setReaderFont(font) }
            sidHaptic(.light)
        } label: {
            Text(label)
                .font(font == .serif ? .system(size: 16, weight: .semibold, design: .serif) : .system(size: 16, weight: .semibold))
                .foregroundStyle(chosen ? sid.onAccent : sid.ink)
                .frame(maxWidth: .infinity)
                .frame(height: 40)
                .background(chosen ? sid.accent : sid.pill, in: shape)
                .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    private var sizeRow: some View {
        HStack(spacing: 12) {
            stepButton("A", small: true, enabled: prefs.canShrink, description: t("settings_ui_text_smaller")) { reading.stepReaderSize(-1) }
            HStack(spacing: 6) {
                ForEach(0 ..< ReaderPrefs.sizes.count, id: \.self) { step in
                    Circle()
                        .fill(step <= prefs.sizeStep ? sid.accent : sid.pill)
                        .frame(width: 8, height: 8)
                }
            }
            .frame(maxWidth: .infinity)
            .animation(.sidGlassQuick, value: prefs.sizeStep)
            stepButton("A", small: false, enabled: prefs.canGrow, description: t("settings_ui_text_larger")) { reading.stepReaderSize(1) }
        }
    }

    private func stepButton(_ letter: String, small: Bool, enabled: Bool, description: String, action: @escaping () -> Void) -> some View {
        Button {
            action()
            sidHaptic(.light)
        } label: {
            Text(letter)
                .font(.system(size: small ? 15 : 22, weight: .semibold))
                .foregroundStyle(sid.ink)
                .frame(width: 52, height: 40)
                .background(sid.pill, in: Capsule())
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.35)
        .accessibilityLabel(description)
    }

    private static func colors(of theme: ReaderTheme) -> (page: Color, ink: Color) {
        switch theme {
        case .auto, .light: return (Color(hex: 0xFFFFFF), Color(hex: 0x1C1C1E))
        case .sepia: return (Color(hex: 0xF4ECD8), Color(hex: 0x3B3128))
        case .dark: return (Color(hex: 0x141416), Color(hex: 0xE7E7EA))
        }
    }

    private static func name(of theme: ReaderTheme) -> String {
        switch theme {
        case .auto: return t("ios_rd_theme_auto")
        case .light: return t("ios_rd_theme_light")
        case .sepia: return t("ios_rd_theme_sepia")
        case .dark: return t("ios_rd_theme_dark")
        }
    }
}

/// The player of read aloud: back a paragraph, play or pause, on a paragraph, the pace, and stop.
struct ReadAloudPlayer: View {
    @Environment(\.sid) private var sid
    @ObservedObject var speaker: ReadAloud

    var body: some View {
        SidGlassGroup(spacing: 12) {
            SidGlassPill(height: 54, horizontal: 8) {
                SidBarButton(icon: "rewind", description: t("ios_ra_previous")) { speaker.skip(-1) }
                SidBarButton(
                    icon: speaker.state == .playing ? "pause" : "play",
                    description: t(speaker.state == .playing ? "ios_ra_pause" : "ios_ra_play"), active: true
                ) { speaker.togglePause() }
                SidBarButton(icon: "forward", description: t("ios_ra_next")) { speaker.skip(1) }
                Button {
                    let all = ReadAloud.speeds
                    let next = (all.firstIndex(of: speaker.speed) ?? 1) + 1
                    speaker.setSpeed(all[next % all.count])
                    sidHaptic(.light)
                } label: {
                    SheetText(Self.speedText(speaker.speed), size: 14, color: sid.ink, weight: 700, maxLines: 1, tabular: true)
                        .frame(minWidth: 44, minHeight: 44)
                        .contentShape(Capsule())
                }
                .sidGlassTouch()
                .accessibilityLabel(t("ios_ra_speed", Self.speedText(speaker.speed)))
                SidBarButton(icon: "x", description: t("ios_ra_stop")) { speaker.stop() }
            }
            .sidGlassMaterialize()
        }
        .transition(.scale(scale: 0.88, anchor: .bottom).combined(with: .opacity))
    }

    private static func speedText(_ speed: Double) -> String {
        let text = speed == speed.rounded() ? String(Int(speed)) : String(format: "%g", speed)
        return "\(text)×"
    }
}
