import SwiftUI

// What the panes that float over the page (a menu, a message) are drawn on: the colour of the look with the design's shadow and
// hairline before iOS 26, Liquid Glass on iOS 26, which draws its own edge and its own shadow. The iOS 26 SDK itself is named
// only in SidGlass.swift; these two helpers decide what the older look is.

extension View {
    /// `shape` behind this view as a pane that floats: the flat `fill` with the design's shadow (`chromeShadow`, `lift` is
    /// the CSS offset down) before iOS 26, Liquid Glass tinted with `tint` on iOS 26 (by default `fill`, let through by half).
    @ViewBuilder
    func sidSurface<S: InsettableShape>(_ shape: S, fill: Color, tint: Color? = nil, lift: CGFloat = 10) -> some View {
        if SidGlassSystem.isLiquid {
            self.sidGlass(shape, fallback: .clear, tint: tint ?? fill.opacity(0.5), interactive: false)
        } else {
            self.background(shape.fill(fill)).chromeShadow(shape, lift: lift)
        }
    }

    /// The design's shadow and ring around `shape` where there is no Liquid Glass; the glass of iOS 26 draws its own.
    @ViewBuilder
    func sidShadowUnlessLiquid<S: InsettableShape>(_ shape: S, lift: CGFloat = 10) -> some View {
        if SidGlassSystem.isLiquid {
            self
        } else {
            self.chromeShadow(shape, lift: lift)
        }
    }
}

extension Color {
    /// This colour, or nothing on iOS 26, where a piece of Liquid Glass is drawn in its place (a button's wash and its pressed
    /// wash, which the glass answers with its own touch).
    var unlessLiquid: Color { SidGlassSystem.isLiquid ? Color.clear : self }
}
