import SwiftUI
import UIKit

// Liquid Glass for the agent mode.
//
// The home keeps its night colours and its layout; what changes is what its surfaces are made of. On iOS 26 and later a card,
// a pill, a button, the dock and a sheet are real Liquid Glass, tinted with the colour the surface used to be, and the dock's
// selection is a lens of glass that slides from one place to the next. Before iOS 26 every surface is drawn exactly as it
// was: the flat colour (or the blur and wash of the dock). Everything that names the iOS 26 SDK stays in SidGlass.swift; the
// helpers here only choose a tint and decide what the older look is.
//
// A pane that sits over a pane of glass (a card inside a sheet) is not glass again: glass over glass turns muddy, so it is a
// frosted plate (`agOnGlass`). Panes also come in with a small spring (`agAppear`), one after the other, and with Reduce
// Motion on they only fade.

// MARK: - the tint of a pane

enum AgGlass {
    /// The tint a surface colour gives the glass that takes its place. A colour that already lets the sky through (the pills,
    /// the washes) is used as it is; an opaque one would turn the glass into a flat plate, so only half of it goes in.
    static func tint(for color: Color) -> Color {
        var alpha: CGFloat = 1
        _ = UIColor(color).getRed(nil, green: nil, blue: nil, alpha: &alpha)
        return alpha > 0.8 ? color.opacity(0.5) : color
    }
}

extension View {
    /// A pane of the home: the flat `fill` before iOS 26 (what it has always been), Liquid Glass tinted with `fill` (or with
    /// `tint`, where the glass should be stronger or weaker than the colour) on iOS 26. `interactive` is for what is tapped.
    func agPane<S: Shape>(_ shape: S, fill: Color, tint: Color? = nil, interactive: Bool = false) -> some View {
        sidGlass(shape, fallback: fill, tint: tint ?? AgGlass.tint(for: fill), interactive: interactive)
    }

    /// Glass that only exists on iOS 26: for a surface whose older look is drawn some other way (a gradient, the blur of the dock).
    func agGlassOnly<S: Shape>(_ shape: S, tint: Color, interactive: Bool = false) -> some View {
        sidGlass(shape, fallback: .clear, tint: tint, interactive: interactive)
    }

    /// A pane that is a gradient before iOS 26 and Liquid Glass tinted with `tint` on iOS 26.
    @ViewBuilder
    func agGradientPane<S: Shape>(_ shape: S, _ gradient: LinearGradient, tint: Color, interactive: Bool = false) -> some View {
        if SidGlassSystem.isLiquid {
            self.agGlassOnly(shape, tint: tint, interactive: interactive)
        } else {
            self.background(shape.fill(gradient))
        }
    }

    /// The pane comes in when it first appears: it rises a little, grows from 96 % and fades in with a spring, `delay` seconds
    /// late (give a row of panes 0.06 s more each so they follow one another). With Reduce Motion on it only fades.
    func agAppear(delay: Double = 0) -> some View {
        modifier(AgAppear(delay: delay))
    }
}

// MARK: - coming in

private struct AgAppear: ViewModifier {
    let delay: Double
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var shown = false

    func body(content: Content) -> some View {
        content
            .opacity(shown ? 1 : 0)
            .scaleEffect(shown || reduceMotion ? 1 : 0.96, anchor: .top)
            .offset(y: shown || reduceMotion ? 0 : 16)
            .onAppear {
                guard !shown else { return }
                let animation: Animation = reduceMotion
                    ? .easeOut(duration: 0.2)
                    : Animation.spring(response: 0.55, dampingFraction: 0.82).delay(delay)
                withAnimation(animation) { shown = true }
            }
    }
}

// MARK: - panes over glass

private struct AgOnGlassKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// True inside a pane of glass (a sheet): the cards in it are frosted plates, not glass again.
    var agOnGlass: Bool {
        get { self[AgOnGlassKey.self] }
        set { self[AgOnGlassKey.self] = newValue }
    }
}

/// A plate (a row, a field) inside a sheet or a popover: the flat `fill` before iOS 26 and anywhere that is not over glass; over
/// the glass of iOS 26 it is let through a little, so the sheet's glass shows in it.
private struct AgPlate<S: Shape>: ViewModifier {
    let shape: S
    let fill: Color
    @Environment(\.agOnGlass) private var onGlass

    func body(content: Content) -> some View {
        content.background(shape.fill(SidGlassSystem.isLiquid && onGlass ? fill.opacity(0.6) : fill))
    }
}

extension View {
    func agPlate<S: Shape>(_ shape: S, fill: Color) -> some View {
        modifier(AgPlate(shape: shape, fill: fill))
    }
}

// MARK: - the surfaces

/// The card surface of the home (`agCard`): the card colour with a faint sheen and a 1 pt line before iOS 26; Liquid Glass tinted
/// with the card colour on iOS 26, or, over a sheet, a frosted plate of the card colour.
struct AgCardSurface: ViewModifier {
    let radius: CGFloat
    let bg: Color
    let line: Color
    let lineWidth: CGFloat
    @Environment(\.agOnGlass) private var onGlass

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius)
        if SidGlassSystem.isLiquid && !onGlass {
            content
                .clipShape(shape)
                .overlay(shape.strokeBorder(line, lineWidth: lineWidth))
                .agGlassOnly(shape, tint: AgGlass.tint(for: bg))
        } else if SidGlassSystem.isLiquid {
            content
                .background { shape.fill(bg.opacity(0.55)) }
                .clipShape(shape)
                .overlay(shape.strokeBorder(line, lineWidth: lineWidth))
        } else {
            content
                .background {
                    ZStack {
                        shape.fill(bg)
                        shape.fill(LinearGradient(stops: [.init(color: .white.opacity(0.04), location: 0), .init(color: .white.opacity(0), location: 0.5), .init(color: .white.opacity(0), location: 1)], startPoint: .top, endPoint: .bottom))
                    }
                }
                .clipShape(shape)
                .overlay(shape.strokeBorder(line, lineWidth: lineWidth))
        }
    }
}

/// What the dock is drawn on: a blur under the dock colour with a line round it before iOS 26, one pane of Liquid Glass after.
struct AgDockSurface: ViewModifier {
    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: 34)
        if SidGlassSystem.isLiquid {
            content.agGlassOnly(shape, tint: Ag.dockBg.opacity(0.4))
        } else {
            content
                .background {
                    ZStack {
                        Rectangle().fill(.ultraThinMaterial)
                        Ag.dockBg
                    }
                }
                .clipShape(shape)
                .overlay(shape.strokeBorder(Ag.lineStrong, lineWidth: 1))
        }
    }
}

/// What a sheet is drawn on: the sheet colour with a bright line along its top edge and a shadow before iOS 26; Liquid Glass tinted
/// with the sheet colour on iOS 26 (the glass has its own edge and shadow).
struct AgSheetSurface: ViewModifier {
    let shape: UnevenRoundedRectangle

    func body(content: Content) -> some View {
        if SidGlassSystem.isLiquid {
            content.agGlassOnly(shape, tint: Ag.sheet.opacity(0.62))
        } else {
            content.background {
                ZStack(alignment: .top) {
                    shape.fill(Ag.sheet)
                    Rectangle().fill(rgba(150, 180, 255, 0.22)).frame(height: 1).padding(.horizontal, 24)
                }
                .agShadow(Color.black.opacity(0.55), blur: 44, y: -12)
            }
        }
    }
}

// MARK: - the dock's lens

/// The selection of the dock on iOS 26: a lens of glass behind the place you are in. It slides to the next place with a spring
/// as the dock opens and closes. (Before iOS 26 the selected item has its flat wash, as it had.) It sits at the top left of the
/// dock's own space: the items start 6 pt in, are 56 pt wide while closed and 6 pt apart, and the open one is `activeW` wide.
struct AgDockLens: View {
    let pane: Int
    let wide: Bool
    let activeW: CGFloat
    let total: CGFloat

    var body: some View {
        if SidGlassSystem.isLiquid {
            Color.clear
                .frame(width: wide ? total : activeW, height: 56)
                .agGlassOnly(RoundedRectangle(cornerRadius: 28), tint: Ag.accent.opacity(0.26))
                .offset(x: wide ? 6 : 6 + 62 * CGFloat(pane), y: 6)
                .animation(.agSpring(0.5), value: pane)
                .allowsHitTesting(false)
        }
    }
}

// MARK: - the switch's knob

/// The knob of `AgSwitch`: a white disc before iOS 26, a bead of glass on iOS 26 that gives under the finger.
struct AgKnob: View {
    var body: some View {
        if SidGlassSystem.isLiquid {
            Color.clear
                .frame(width: 27, height: 27)
                .agGlassOnly(Circle(), tint: Color.white.opacity(0.35), interactive: true)
        } else {
            Circle().fill(.white).frame(width: 27, height: 27)
                .shadow(color: .black.opacity(0.3), radius: 2.5, y: 2)
        }
    }
}
