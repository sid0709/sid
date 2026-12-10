import SwiftUI

/// What sits behind the new tab page. Before iOS 26 it is the page colour, as it always was. On iOS 26 it is the page colour
/// with a few soft pools of the brand and accent colours that drift very slowly, so that the glass of the search pill, the
/// tiles and the cards has something to bend and tint as it lies over them. With Reduce Motion on, the pools stand still.
struct NewTabBackdrop: View {
    @Environment(\.sid) private var sid
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var drift = false

    var body: some View {
        ZStack {
            sid.bg
            if SidGlassSystem.isLiquid { pools }
        }
        .ignoresSafeArea()
        .onAppear { if SidGlassSystem.isLiquid { drift = true } }
    }

    private var pools: some View {
        GeometryReader { proxy in
            let w = proxy.size.width
            let h = proxy.size.height
            ZStack {
                pool(sid.brand, strength: sid.dark ? 0.34 : 0.22, size: w * 1.15)
                    .position(x: w * 0.12, y: h * 0.08)
                    .offset(x: drift ? 26 : -18, y: drift ? 18 : -10)
                    .animation(drifting(15), value: drift)
                pool(sid.accent, strength: sid.dark ? 0.2 : 0.15, size: w * 0.95)
                    .position(x: w * 0.95, y: h * 0.42)
                    .offset(x: drift ? -22 : 16, y: drift ? -16 : 20)
                    .animation(drifting(19), value: drift)
                pool(sid.brand, strength: sid.dark ? 0.26 : 0.16, size: w * 1.05)
                    .position(x: w * 0.2, y: h * 0.94)
                    .offset(x: drift ? 20 : -24, y: drift ? -22 : 12)
                    .animation(drifting(23), value: drift)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// A slow swing back and forth, or none at all with Reduce Motion.
    private func drifting(_ seconds: Double) -> Animation? {
        reduceMotion ? nil : Animation.easeInOut(duration: seconds).repeatForever(autoreverses: true)
    }

    /// A round pool of one colour that fades to nothing at its edge.
    private func pool(_ color: Color, strength: Double, size: CGFloat) -> some View {
        Circle()
            .fill(RadialGradient(colors: [color.opacity(strength), color.opacity(0)], center: .center, startRadius: 0, endRadius: size / 2))
            .frame(width: size, height: size)
    }
}
