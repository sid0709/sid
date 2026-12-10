import SwiftUI

// Small pieces of glass that several screens share: a pill with a short message, a round button, a ring that fills. Each is
// built on `sidPane`, so on iOS 26 and later it is Liquid Glass and before that the blur and wash the app has always used.

/// A ring that fills as `progress` (0...1) grows, for the work a pill reports.
struct SidProgressRing: View {
    @Environment(\.sid) private var sid
    let progress: Double
    var size: CGFloat = 18
    var width: CGFloat = 2.4

    var body: some View {
        ZStack {
            Circle().stroke(sid.line, lineWidth: width)
            Circle()
                .trim(from: 0, to: max(0.03, min(1, progress)))
                .stroke(sid.accent, style: StrokeStyle(lineWidth: width, lineCap: .round))
                .rotationEffect(.degrees(-90))
        }
        .frame(width: size, height: size)
        .animation(.sidGlassQuick, value: progress)
        .accessibilityHidden(true)
    }
}

/// A capsule of glass around a short line: what a tool in progress or a short notice is drawn on.
struct SidGlassPill<Content: View>: View {
    @Environment(\.sid) private var sid
    var height: CGFloat = 44
    var horizontal: CGFloat = 16
    @ViewBuilder let content: Content

    var body: some View {
        HStack(spacing: 10) { content }
            .padding(.horizontal, horizontal)
            .frame(height: height)
            .sidPane(Capsule(), fallback: SidGlassFallback(wash: sid.chrome, line: sid.line))
            .shadow(color: .black.opacity(sid.dark ? 0.32 : 0.12), radius: 14, x: 0, y: 6)
    }
}

/// A round button of glass with an icon (`SidIcon`) in it: it gives under the finger and, on iOS 26, shimmers.
struct SidGlassIconButton: View {
    @Environment(\.sid) private var sid
    let icon: String
    let description: String
    var size: CGFloat = 44
    var iconSize: CGFloat = 22
    var tint: Color?
    var prominent = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            SidIcon(icon, size: iconSize, tint: prominent ? sid.onAccent : (tint ?? sid.ink))
                .frame(width: size, height: size)
                .contentShape(Circle())
        }
        .sidGlassTouch()
        .sidPane(
            Circle(), tint: prominent ? sid.accent : nil, interactive: true,
            fallback: SidGlassFallback(wash: prominent ? sid.accent : sid.chrome, line: prominent ? nil : sid.line))
        .accessibilityLabel(description)
    }
}

/// A round icon button that sits inside a pill of glass (a bar's buttons): 44 pt to touch, a wash of the accent colour while
/// it is `active`, and the press of glass.
struct SidBarButton: View {
    @Environment(\.sid) private var sid
    let icon: String
    let description: String
    var active = false
    var tint: Color?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            SidIcon(icon, size: 22, tint: active ? sid.accent : (tint ?? sid.ink))
                .frame(width: 44, height: 44)
                .background(active ? sid.accent.opacity(0.16) : Color.clear, in: Circle())
                .contentShape(Circle())
        }
        .sidGlassTouch()
        .accessibilityLabel(description)
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}
