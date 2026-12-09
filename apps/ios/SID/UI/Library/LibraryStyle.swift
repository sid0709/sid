import SwiftUI
import UIKit

// What the library pages share: the design's motion curves, its text, how a pressed area looks, and the safe area of
// the window. Every number is taken from the design prototype (CSS px = pt) and from the Android library, so the two
// look alike.

extension Animation {
    /// The design's `--ease`: what slides in and out uses it.
    static func libEase(_ duration: Double) -> Animation { .timingCurve(0.2, 0.8, 0.2, 1, duration: duration) }

    /// The design's `--spring`: it runs a little past the end and comes back, for what pops in.
    static func libSpring(_ duration: Double) -> Animation { .timingCurve(0.34, 1.4, 0.5, 1, duration: duration) }

    /// CSS `ease`, the curve of a `transition` that names none.
    static func libCss(_ duration: Double) -> Animation { .timingCurve(0.25, 0.1, 0.25, 1, duration: duration) }
}

/// The design's text. `size` is in pt, `height` is the line height as a multiple of it (the CSS `line-height`) and
/// `tracking` is the CSS `letter-spacing` in em. `weight` is a CSS weight (100 to 900); nothing comes from the system
/// type styles.
struct LibText: View {
    @Environment(\.sid) private var sid
    let text: String
    var size: CGFloat
    var color: Color?
    var weight: Int
    var tracking: CGFloat
    var height: CGFloat
    var maxLines: Int?
    var align: TextAlignment

    init(
        _ text: String, size: CGFloat, color: Color? = nil, weight: Int = 400, tracking: CGFloat = 0,
        height: CGFloat = 1.45, maxLines: Int? = 1, align: TextAlignment = .leading
    ) {
        self.text = text
        self.size = size
        self.color = color
        self.weight = weight
        self.tracking = tracking
        self.height = height
        self.maxLines = maxLines
        self.align = align
    }

    var body: some View {
        AgText(text, size: size, weight: weight, color: color ?? sid.ink, lh: height, ls: tracking, align: align, maxLines: maxLines)
    }
}

/// An area that is `rest` coloured and turns `held` coloured while a finger is on it (the design's `:active`).
struct LibraryPressStyle<S: Shape>: ButtonStyle {
    let rest: Color
    let held: Color
    let shape: S

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? held : rest, in: shape)
            .contentShape(shape)
    }
}

extension LibraryPressStyle where S == Rectangle {
    init(rest: Color, held: Color) {
        self.init(rest: rest, held: held, shape: Rectangle())
    }
}

/// A place the screen can be asked about: a popover grows out of the view that has one.
final class LibraryAnchorBox {
    fileprivate weak var view: UIView?

    /// Where the view is in the window, or zero while it is not on the screen.
    var frame: CGRect {
        guard let view, view.window != nil else { return .zero }
        return view.convert(view.bounds, to: nil)
    }
}

private struct LibraryAnchorView: UIViewRepresentable {
    let box: LibraryAnchorBox

    func makeUIView(context: Context) -> UIView {
        let view = UIView()
        view.isUserInteractionEnabled = false
        box.view = view
        return view
    }

    func updateUIView(_ view: UIView, context: Context) {
        box.view = view
    }
}

extension View {
    /// Lets `box` tell where this view is, when asked.
    func libraryAnchor(_ box: LibraryAnchorBox) -> some View {
        background(LibraryAnchorView(box: box))
    }
}
