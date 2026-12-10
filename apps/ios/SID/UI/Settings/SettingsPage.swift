import SwiftUI
import UIKit

// The frame of a Settings page, drawn as the design's `.ov-head`, `.set-body`, `.empty` and `.toast`.

/// `.ov-head`: the title at 28 pt and the round buttons (`actions`) at its end, under the status bar. A page with a
/// `leading` button (the way back from a section) starts with it and the title follows.
struct SettingsHeader<Leading: View, Actions: View>: View {
    private let title: String
    private let leadingInset: CGFloat
    private let leading: Leading
    private let actions: Actions

    private init(title: String, leadingInset: CGFloat, leading: Leading, actions: Actions) {
        self.title = title
        self.leadingInset = leadingInset
        self.leading = leading
        self.actions = actions
    }

    init(title: String, @ViewBuilder leading: () -> Leading, @ViewBuilder actions: () -> Actions) {
        self.init(title: title, leadingInset: 14, leading: leading(), actions: actions())
    }

    var body: some View {
        HStack(spacing: 10) {
            leading
            SettingsText(title, size: 28, weight: 760, spacing: -0.025, maxLines: 2)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
            actions
        }
        .padding(.leading, leadingInset)
        .padding(.top, 14)
        .padding(.trailing, 14)
        .padding(.bottom, 6)
    }
}

extension SettingsHeader where Leading == EmptyView {
    init(title: String, @ViewBuilder actions: () -> Actions) {
        self.init(title: title, leadingInset: 20, leading: EmptyView(), actions: actions())
    }
}

extension SettingsHeader where Actions == EmptyView {
    init(title: String, @ViewBuilder leading: () -> Leading) {
        self.init(title: title, leadingInset: 14, leading: leading(), actions: EmptyView())
    }
}

/// `.set-body`: what scrolls under the header, 16 pt from the sides (never wider than 720 pt) and with room under the
/// last row for the home indicator (`--sb` and 30 pt).
struct SettingsBody<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) { content }
                .padding(.leading, 16)
                .padding(.top, 6)
                .padding(.trailing, 16)
                .padding(.bottom, 30 + safeBottom())
                .frame(maxWidth: 720, alignment: .leading)
                .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
        .scrollDismissesKeyboard(.interactively)
    }
}

/// `.empty`: a big accent icon over a bold line, in the middle of a page that has nothing to list.
struct SettingsEmpty: View {
    @Environment(\.sid) private var sid
    let icon: String
    let title: String

    var body: some View {
        VStack(spacing: 8) {
            SidIcon(icon, size: 42, tint: sid.accent)
            SettingsText(title, size: 16.5, weight: 700, lineHeight: 1.6, align: .center)
        }
        .frame(maxWidth: .infinity)
        .padding(.horizontal, 30)
        .padding(.vertical, 56)
    }
}

/// What a page tells the person once: a new object each time, so the same words twice still show twice.
struct SettingsMessage: Identifiable {
    let id = UUID()
    let text: String
}

/// `.toast`: a rounded message over the bottom of the page for 3.2 s, dark on a light page and light on a dark one (the
/// design's `--inv` colours), fading in as it rises 14 pt. VoiceOver is told the words instead of reading the toast.
struct SettingsToast: View {
    @Environment(\.sid) private var sid
    let message: SettingsMessage?
    let onGone: () -> Void
    @State private var text = ""
    @State private var visible = false

    private var back: Color {
        if sid.isPrivate { return Color(hex: 0xE7DEFF) }
        return sid.dark ? Color(hex: 0xE9EDF5) : Color(hex: 0x1D2433)
    }

    private var ink: Color {
        if sid.isPrivate { return Color(hex: 0x1B1433) }
        return sid.dark ? Color(hex: 0x101521) : Color(hex: 0xF2F5FB)
    }

    var body: some View {
        SettingsText(text, size: 14, color: ink, lineHeight: 1.35)
            .padding(.leading, 16)
            .padding(.top, 12)
            .padding(.trailing, 14)
            .padding(.bottom, 12)
            .background(back, in: RoundedRectangle(cornerRadius: 16))
            .shadow(color: .black.opacity(0.3), radius: 17, x: 0, y: 14)
            .opacity(visible ? 1 : 0)
            .animation(.timingCurve(0.25, 0.1, 0.25, 1, duration: 0.22), value: visible)
            .offset(y: visible ? 0 : 14)
            .animation(.agEase(0.32), value: visible)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .task(id: message?.id) { await show(message) }
    }

    @MainActor
    private func show(_ message: SettingsMessage?) async {
        guard let message else { return }
        text = message.text
        visible = true
        AccessibilityNotification.Announcement(message.text).post()
        try? await Task.sleep(for: .milliseconds(3200))
        guard !Task.isCancelled else { return }
        visible = false
        onGone()
    }
}
