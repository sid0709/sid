import SwiftUI

/// What stays of the bars while they are away (`.mini`): a small pill with the site that brings them back. It comes in
/// from the side of the bar it stands for, a little smaller, and leaves the same way. It lies over the page, so the page
/// shows through it (blurred). `maxWidth` is the 72 % of the screen the design allows it. Place it over the whole page area.
struct MiniPill: View {
    @Environment(\.sid) private var sid
    @Environment(\.chromeRoom) private var room
    let visible: Bool
    let label: String
    let icon: String
    let onTop: Bool
    let maxWidth: CGFloat
    let onClick: () -> Void

    var body: some View {
        let shape = Capsule(style: .continuous)
        Button(action: onClick) {
            HStack(spacing: 7) {
                SidIcon(icon, size: 15, tint: sid.muted)
                ChromeText(label, 13.5, weight: 620, maxLines: 1)
            }
            .padding(.leading, 11)
            .padding(.trailing, 14)
            .frame(height: 34)
            .frame(maxWidth: maxWidth)
            .background {
                ZStack {
                    shape.fill(.ultraThinMaterial)
                    shape.fill(sid.chrome)
                }
            }
            .chromeShadow(shape)
            .contentShape(shape)
        }
        .buttonStyle(ChromeFlat())
        .accessibilityLabel(label)
        .accessibilityHint(t("ios_chrome_show_bars"))
        .scaleEffect(visible ? 1 : 0.9)
        .offset(y: visible ? 0 : (onTop ? -16 : 16))
        .animation(.chromeEase(0.34), value: visible)
        .opacity(visible ? 1 : 0)
        .animation(.easeInOut(duration: 0.25), value: visible)
        .allowsHitTesting(visible)
        .accessibilityHidden(!visible)
        .padding(.top, onTop ? 8 : 0)
        .padding(.bottom, onTop ? 0 : 8 + room)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: onTop ? .top : .bottom)
    }
}
