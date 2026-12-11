import SwiftUI

/// The bar for find in page (`.findbar`): a field, previous, next and Done, on the chrome colour over a blur with a hairline
/// above it; on iOS 26 there is no ground and no hairline, and the field and the buttons are Liquid Glass over the page. It
/// slides up as the design's bar does (.32 s on the `--ease` curve) and takes the keyboard. Where the design shows "2/7" the
/// field shows where the person is among the matches ("3/12", "1000+" when the page has more), and says so when nothing
/// matched. It stands in the bottom slot, inside the safe area, where the toolbar stands while it is not there.
struct FindBar: View {
    @Environment(\.sid) private var sid
    let state: FindState
    let onQuery: (String) -> Void
    let onStep: (_ forward: Bool) -> Void
    let onClose: () -> Void
    @FocusState private var focused: Bool
    @State private var height: CGFloat = 0
    @State private var arrived = false

    init(state: FindState, onQuery: @escaping (String) -> Void, onStep: @escaping (Bool) -> Void, onClose: @escaping () -> Void) {
        self.state = state
        self.onQuery = onQuery
        self.onStep = onStep
        self.onClose = onClose
    }

    var body: some View {
        let hasMatches = !state.query.isEmpty && state.matched
        VStack(spacing: 0) {
            if !SidGlassSystem.isLiquid { sid.line.frame(height: 1) }
            SidGlassGroup(spacing: 8) {
                HStack(spacing: 4) {
                    field
                    stepButton("chev-u", t("find_previous"), enabled: hasMatches) { onStep(false) }
                    stepButton("chev-d", t("find_next"), enabled: hasMatches) { onStep(true) }
                    done
                }
            }
            // `calc(var(--sb) + 4px)` under the row: the bar below counts, but at least 8.
            .padding(EdgeInsets(top: 10, leading: 10, bottom: 4 + max(0, 8 - sheetBottomInset()), trailing: 10))
        }
        .background {
            if !SidGlassSystem.isLiquid {
                ZStack {
                    Rectangle().fill(.ultraThinMaterial)
                    sid.chrome
                }
                .ignoresSafeArea(edges: .bottom)
            }
        }
        .background(GeometryReader { Color.clear.preference(key: FindBarHeightKey.self, value: $0.size.height) })
        .onPreferenceChange(FindBarHeightKey.self) { measured in
            height = measured
            // The bar comes up from below once it has been measured (`translateY(110%)` to none).
            if !arrived && measured > 0 { withAnimation(.agEase(0.32)) { arrived = true } }
        }
        .offset(y: arrived ? 0 : height * 1.1)
        .opacity(height > 0 ? 1 : 0)
        .task {
            // The design waits 80 ms before it asks for the keyboard.
            try? await Task.sleep(nanoseconds: 80_000_000)
            focused = true
        }
    }

    /// The pill with the search icon, the words and the note (`.fi`): 44 pt tall.
    private var field: some View {
        HStack(spacing: 8) {
            SidIcon("search", size: 18, tint: sid.muted)
            TextField("", text: Binding(get: { state.query }, set: onQuery), prompt: Text(t("find_hint")).foregroundColor(sid.muted))
                .font(agFont(16))
                .foregroundStyle(sid.ink)
                .tint(sid.ink)
                .focused($focused)
                .submitLabel(.search)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
                .onSubmit { onStep(true) }
                .accessibilityLabel(t("find_hint"))
            if !state.query.isEmpty && !state.matched {
                SheetText(t("find_none"), size: 12.5, color: sid.muted, maxLines: 1, tabular: true)
                    .padding(.trailing, 6)
            } else if state.total > 0 {
                // "3/12": where the person is among the matches (the page counts up to 1000).
                SheetText(
                    "\(state.index)/\(state.total)\(state.capped ? "+" : "")", size: 12.5, color: sid.muted, weight: 600, maxLines: 1,
                    tabular: true
                )
                .padding(.trailing, 6)
                .contentTransition(.numericText())
                .animation(.sidGlassQuick, value: state.index)
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 8)
        .frame(height: 44)
        .sidGlass(Capsule(), fallback: sid.pill, interactive: false)
    }

    /// A round 44 pt button with an icon (`.fb`); without matches it stays, faded to .32.
    private func stepButton(_ icon: String, _ description: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            SidIcon(icon).frame(width: 44, height: 44)
        }
        .buttonStyle(SheetTapStyle(shape: Circle()))
        .sidGlass(Circle(), fallback: .clear, interactive: true)
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.32)
        .accessibilityLabel(description)
    }

    /// The word at the end of the bar (`.fb.txt`): it closes the bar.
    private var done: some View {
        Button(action: onClose) {
            SheetText(t("common_done"), size: 14, color: sid.accent, weight: 650, maxLines: 1)
                .padding(.horizontal, 12)
                .frame(height: 44)
        }
        .buttonStyle(SheetTapStyle(shape: Capsule()))
        .sidGlass(Capsule(), fallback: .clear, interactive: true)
        .accessibilityLabel(t("find_close"))
    }
}

private struct FindBarHeightKey: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}
