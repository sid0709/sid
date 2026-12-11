import SwiftUI

// Liquid Glass, in one place. Every glass surface of the app is drawn through the helpers of this file, so that what
// belongs to the iOS 26 SDK (`glassEffect`, `GlassEffectContainer`, `glassEffectID`, `scrollEdgeEffectStyle`) is named here
// and nowhere else, and so that iOS 17 to 25 keep the look the app had before: a blur of what is behind, a wash of the
// chrome colour over it and a hairline.
//
// How to use it:
//  - a pane (a card, a bar, a pill, a sheet, a button): `.sidPane(shape, fallback: SidGlassFallback(wash: ...))`;
//  - panes that stand close, or that replace one another (the buttons of a toolbar, the segments of a dock): put them in
//    a `SidGlassGroup`, give each `.sidGlassID(id, in: namespace)` and change the state inside `withAnimation`, and the
//    glass morphs from one to the other on iOS 26;
//  - touch: `.sidGlassTouch()` on the button's label, or `interactive: true` on the pane.

/// Whether the system draws Liquid Glass (iOS 26 and later).
enum SidGlassSystem {
    static var isLiquid: Bool {
        if #available(iOS 26, *) { return true }
        return false
    }
}

/// What a pane of glass is drawn as where the system has no Liquid Glass: `material` (a blur) with `wash` over it and,
/// when there is one, a `line` around it.
struct SidGlassFallback {
    var wash: Color
    var line: Color?
    var material: Material

    init(wash: Color, line: Color? = nil, material: Material = .ultraThinMaterial) {
        self.wash = wash
        self.line = line
        self.material = material
    }
}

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

    /// A pane of glass in the shape of `shape` behind this view. On iOS 26 it is Liquid Glass (`.regular`, or `.clear` for a
    /// pane over a picture, `tint`ed when wanted, answering a touch when `interactive`); before that it is `fallback`.
    @ViewBuilder
    func sidPane<S: InsettableShape>(
        _ shape: S, tint: Color? = nil, interactive: Bool = false, clear: Bool = false, fallback: SidGlassFallback
    ) -> some View {
        if #available(iOS 26, *) {
            let base: Glass = clear ? .clear : .regular
            let glass: Glass = interactive ? base.interactive() : base
            self.glassEffect(tint.map { glass.tint($0) } ?? glass, in: shape)
        } else {
            self
                .background {
                    ZStack {
                        shape.fill(fallback.material)
                        shape.fill(fallback.wash)
                    }
                }
                .overlay {
                    if let line = fallback.line { shape.strokeBorder(line, lineWidth: 1) }
                }
        }
    }

    /// Names this pane inside a `SidGlassGroup`: when one pane of the group goes and another comes in the same animation,
    /// the glass flows from the one to the other instead of one fading and one appearing (iOS 26).
    @ViewBuilder
    func sidGlassID<ID: Hashable & Sendable>(_ id: ID, in namespace: Namespace.ID) -> some View {
        if #available(iOS 26, *) {
            self.glassEffectID(id, in: namespace)
        } else {
            self
        }
    }

    /// Panes of one union are drawn as a single piece of glass (the buttons of one toolbar, for example).
    @ViewBuilder
    func sidGlassUnion<ID: Hashable & Sendable>(_ id: ID, in namespace: Namespace.ID) -> some View {
        if #available(iOS 26, *) {
            self.glassEffectUnion(id: id, namespace: namespace)
        } else {
            self
        }
    }

    /// How a pane comes and goes: the glass materialises out of nothing and dissolves back (iOS 26); before that it fades.
    @ViewBuilder
    func sidGlassMaterialize() -> some View {
        if #available(iOS 26, *) {
            self.glassEffectTransition(.materialize)
        } else {
            self
        }
    }

    /// Lets what scrolls under glass bars fade out softly at the edge the bar is on (iOS 26).
    @ViewBuilder
    func sidSoftEdges(_ edges: Edge.Set = .vertical) -> some View {
        if #available(iOS 26, *) {
            self.scrollEdgeEffectStyle(.soft, for: edges)
        } else {
            self
        }
    }

    /// The press of a glass control: it gives a little under the finger and springs back. The glass of iOS 26 shimmers on
    /// its own when it is `interactive`; this is what the older looks have, and the two go well together.
    func sidGlassTouch(scale: CGFloat = 0.94) -> some View {
        buttonStyle(SidGlassPress(scale: scale))
    }
}

/// Panes of glass that stand near each other: they blend as they come close and morph as one replaces another
/// (`GlassEffectContainer` on iOS 26; the plain content before). `spacing` is how near they must come to blend.
struct SidGlassGroup<Content: View>: View {
    let spacing: CGFloat
    let content: Content

    init(spacing: CGFloat = 20, @ViewBuilder content: () -> Content) {
        self.spacing = spacing
        self.content = content()
    }

    var body: some View {
        if #available(iOS 26, *) {
            GlassEffectContainer(spacing: spacing) { content }
        } else {
            content
        }
    }
}

/// The press-in of a glass button: a spring to `scale` while it is held.
struct SidGlassPress: ButtonStyle {
    var scale: CGFloat = 0.94

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? scale : 1)
            .animation(.spring(response: 0.28, dampingFraction: 0.62), value: configuration.isPressed)
    }
}

/// The motion of glass: a springy move for panes that change shape or place (`withAnimation(.sidGlass)`), and a quicker
/// one for what only appears or goes.
extension Animation {
    static var sidGlass: Animation { .spring(response: 0.46, dampingFraction: 0.78) }
    static var sidGlassQuick: Animation { .spring(response: 0.3, dampingFraction: 0.82) }
}
