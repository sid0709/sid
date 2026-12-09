import SwiftUI

extension View {
    /// Draws `shape` behind this view as the system's Liquid Glass where the system has it (iOS 26 and later), and as the
    /// flat `fallback` colour where it does not. `tint` colours the glass (the Sid button's pressed state).
    @ViewBuilder
    func sidGlass<S: Shape>(_ shape: S, fallback: Color, tint: Color? = nil, interactive: Bool = true) -> some View {
        if #available(iOS 26, *) {
            let glass: Glass = interactive ? .regular.interactive() : .regular
            self.glassEffect(tint.map { glass.tint($0) } ?? glass, in: shape)
        } else {
            self.background(shape.fill(fallback))
        }
    }
}
