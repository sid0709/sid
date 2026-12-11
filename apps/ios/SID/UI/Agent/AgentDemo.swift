import SwiftUI

/*
 * The agent home as a design demo: every screen of the prototype with sample data, no logic behind it. It opens from
 * the "Agent" segment of the tab switcher (straight into the home) and, with `-sidAgentDemo <key>` on the command
 * line, on any single screen: `xcrun simctl launch booted org.sid.browser -sidAgentDemo ms-choose`.
 * A long press on the "Agent" label at the top of the home opens the index of screens.
 */

private struct AgOpenIndexKey: EnvironmentKey {
    static let defaultValue: (() -> Void)? = nil
}

extension EnvironmentValues {
    /// Opens the index of screens of the demo (set by `AgentDemoView`; the "Agent" label of the home calls it on a long press).
    var agOpenIndex: (() -> Void)? {
        get { self[AgOpenIndexKey.self] }
        set { self[AgOpenIndexKey.self] = newValue }
    }
}

/// The demo: one screen when [scene] is given, otherwise the index of screens. The home's back button closes the demo
/// when the screen was asked for directly, and goes back to the index when it was picked from there.
struct AgentDemoView: View {
    private let direct: AgScene?
    private let onClose: () -> Void
    @State private var current: AgScene?
    @State private var fromIndex = false

    init(scene: AgScene? = nil, onClose: @escaping () -> Void) {
        direct = scene
        self.onClose = onClose
        _current = State(initialValue: scene)
    }

    var body: some View {
        ZStack {
            Ag.bg.ignoresSafeArea()
            if let s = current {
                SceneHome(scene: s) {
                    if direct != nil && !fromIndex { onClose() } else { current = nil }
                }
                .id(s)
            } else {
                SceneIndex(onPick: { current = $0; fromIndex = true }, onClose: onClose)
            }
        }
        .environment(\.agOpenIndex, { fromIndex = true; current = nil })
        .preferredColorScheme(.dark)
    }
}

/// One screen: the state of the home is made once for it (and again when another screen is picked).
private struct SceneHome: View {
    @StateObject private var st: AgentState
    let onExit: () -> Void

    init(scene: AgScene, onExit: @escaping () -> Void) {
        _st = StateObject(wrappedValue: AgentState(scene: scene))
        self.onExit = onExit
    }

    var body: some View {
        AgentHome(st: st, onExit: onExit)
    }
}

/// The review index: each screen of the design can be opened on its own.
private struct SceneIndex: View {
    let onPick: (AgScene) -> Void
    let onClose: () -> Void

    /// The scenes by group, in the order the groups first appear.
    private var groups: [(String, [AgScene])] {
        var out: [(String, [AgScene])] = []
        for s in AgScene.allCases {
            if let i = out.firstIndex(where: { $0.0 == s.group }) { out[i].1.append(s) } else { out.append((s.group, [s])) }
        }
        return out
    }

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .topLeading) {
                Ag.bg
                AgSky(shift: 0)
                ScrollView(.vertical, showsIndicators: false) {
                    VStack(alignment: .leading, spacing: 10) {
                        header
                        ForEach(groups, id: \.0) { group, list in
                            AgText(group, size: 12.5, weight: 700, color: Ag.muted, lh: 1.3, ls: 0.06)
                                .padding(.leading, 4)
                                .padding(.top, 10)
                            ForEach(list, id: \.key) { s in row(s) }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 16)
                    .padding(.top, geo.safeAreaInsets.top + 18)
                    .padding(.bottom, geo.safeAreaInsets.bottom + 24)
                }
            }
            .frame(width: geo.size.width, height: geo.size.height)
        }
        .ignoresSafeArea()
    }

    private var header: some View {
        HStack(spacing: 14) {
            AgOrb(size: 48)
            VStack(alignment: .leading, spacing: 0) {
                AgText("Sid Agent", size: 26, weight: 790, lh: 1.2, ls: -0.03)
                AgText("Design demo · sample data, nothing is connected", size: 13, color: Ag.muted, lh: 1.4)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            // there is no Back key on an iPhone: this closes the demo
            AgIcon("x", size: 18, tint: Ag.ink)
                .frame(width: 40, height: 40)
                .agPane(Circle(), fill: Ag.pill, interactive: true)
                .agTap(onClose)
        }
    }

    private func row(_ s: AgScene) -> some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 0) {
                AgText(s.label, size: 15, weight: 650, lh: 1.35)
                AgText("demo=\(s.key)", size: 11.5, color: Ag.muted, lh: 1.3)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            AgIcon("chev", size: 16, tint: Ag.muted)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity)
        .agCard(radius: 18)
        .agTap(scale: 0.98) { onPick(s) }
    }
}
