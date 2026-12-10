import SwiftUI
import UIKit

// The design's bottom sheet, made of the system's own sheet: a rounded panel that rises over the page with a grab
// handle, the size of its content up to 88 % of the screen and then scrolling. The system draws it, so on iOS 26 and
// later it is Liquid Glass, and it keeps the system's drag, dismissal, keyboard and VoiceOver behaviour. Every screen
// that raises a panel from the bottom uses it; the Android app has the same (`SidSheet.kt`). Two ways to use one:
//
//   .sidSheet(isPresented: $open) { ... }      the sheet is up while `open` is true
//   if open { SidSheet(onDismiss: { open = false }) { ... } }      the sheet is up while it is in the view tree
//
// Build the content from `SheetButton` and the parts in SheetParts.swift and SheetControls.swift. A sheet made with
// `dismissible: false` cannot be pulled down: only its own buttons close it.

extension Animation {
    /// A CSS `transition` with no timing function: the default `ease`, cubic-bezier(.25,.1,.25,1).
    static func cssEase(_ seconds: Double) -> Animation { .timingCurve(0.25, 0.1, 0.25, 1, duration: seconds) }
}

extension View {
    /// Raises `content` as the design's bottom sheet over this view while `isPresented` is true. A pull on the sheet
    /// closes it and sets `isPresented` to false; setting it to false from outside slides the sheet away. With
    /// `dismissible` false only a button inside (`sheetDismiss`) or the owner setting `isPresented` closes it. `label` is
    /// what VoiceOver says of the panel.
    func sidSheet<Content: View>(
        isPresented: Binding<Bool>, dismissible: Bool = true, label: String? = nil, @ViewBuilder content: @escaping () -> Content
    ) -> some View {
        modifier(
            NativeSheet(
                wanted: isPresented.wrappedValue, owner: { isPresented.wrappedValue = $0 }, closed: nil,
                panel: { box in SheetPanel(box: box, dismissible: dismissible, label: label, content: content) }))
    }
}

/// A sheet that is up for as long as it is in the view tree: it rises when it appears and, once the person has closed it
/// (pull, or `sheetDismiss()` from inside), calls `onDismiss` so the owner takes it out. A closure given to
/// `sheetDismiss(then:)` runs after the sheet has gone, and `onDismiss` is still called.
struct SidSheet<Content: View>: View {
    let onDismiss: () -> Void
    var dismissible: Bool
    var label: String?
    @ViewBuilder let content: () -> Content

    init(onDismiss: @escaping () -> Void, dismissible: Bool = true, label: String? = nil, @ViewBuilder content: @escaping () -> Content) {
        self.onDismiss = onDismiss
        self.dismissible = dismissible
        self.label = label
        self.content = content
    }

    var body: some View {
        // The sheet is presented from a view of no size: it covers the screen by itself, whatever its parent is.
        Color.clear
            .frame(width: 0, height: 0)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .modifier(
                NativeSheet(
                    wanted: true, owner: { _ in }, closed: onDismiss,
                    panel: { box in SheetPanel(box: box, dismissible: dismissible, label: label, content: content) }))
    }
}

// MARK: - closing from inside

/// What a part of a sheet calls to close it: the sheet goes down, then `then` runs. Outside a sheet it only runs `then`.
struct SheetDismiss {
    fileprivate let action: (_ then: (() -> Void)?) -> Void

    func callAsFunction(then: (() -> Void)? = nil) { action(then) }
}

private struct SheetDismissKey: EnvironmentKey {
    static let defaultValue = SheetDismiss { then in then?() }
}

extension EnvironmentValues {
    /// `@Environment(\.sheetDismiss) var dismiss`, then `dismiss()` or `dismiss(then: { ... })`: closes the sheet this
    /// view is in. Whatever is done right after `dismiss()` waits for the sheet to be gone when it raises another sheet.
    var sheetDismiss: SheetDismiss {
        get { self[SheetDismissKey.self] }
        set { self[SheetDismissKey.self] = newValue }
    }
}

extension View {
    /// Kept for the headers that used to pull the sheet down: the system's sheet is pulled by its own handle.
    func sheetDraggable() -> some View { self }
}

// MARK: - presenting

/// Holds what runs once a sheet is gone.
private final class SheetAfter {
    var then: (() -> Void)?
    func take() -> (() -> Void)? {
        defer { then = nil }
        return then
    }
}

/// The system shows one sheet at a time from a screen. A sheet asked for while another is still going away waits for it.
@MainActor
private enum SheetQueue {
    static var busy = 0

    static func waitUntilFree() async {
        var turns = 0
        while busy > 0 && turns < 60 {
            try? await Task.sleep(for: .milliseconds(40))
            turns += 1
        }
    }
}

/// Presents the panel as a system sheet while it is wanted. `owner` is told (false) when the sheet was pulled down;
/// `closed` runs once it has gone.
private struct NativeSheet<Panel: View>: ViewModifier {
    let wanted: Bool
    let owner: (Bool) -> Void
    let closed: (() -> Void)?
    let panel: (SheetAfter) -> Panel
    @State private var presented = false
    @State private var after = SheetAfter()
    @State private var turn = 0

    func body(content: Content) -> some View {
        content
            .sheet(
                isPresented: $presented,
                onDismiss: {
                    SheetQueue.busy = max(0, SheetQueue.busy - 1)
                    let run = after.take()
                    closed?()
                    run?()
                }
            ) { panel(after) }
            .onChange(of: wanted, initial: true) { _, now in
                turn += 1
                let mine = turn
                if now {
                    guard !presented else { return }
                    Task { @MainActor in
                        await SheetQueue.waitUntilFree()
                        guard mine == turn, !presented else { return }
                        SheetQueue.busy += 1
                        presented = true
                    }
                } else {
                    presented = false
                }
            }
            .onChange(of: presented) { _, now in
                if !now { owner(false) }
            }
    }
}

private struct SheetHeightKey: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

/// The inside of the system sheet: the content in a scroll view that is as tall as it needs, and the sheet's height.
private struct SheetPanel<Content: View>: View {
    @Environment(\.dismiss) private var dismiss
    let box: SheetAfter
    let dismissible: Bool
    let label: String?
    @ViewBuilder let content: () -> Content
    @State private var measured: CGFloat = 0

    var body: some View {
        let cap = windowHeight() * 0.88
        let total = measured + windowInsets().bottom
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: 0) { content() }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16)
                .padding(.top, 26)
                .padding(.bottom, 20)
                .background(GeometryReader { Color.clear.preference(key: SheetHeightKey.self, value: $0.size.height) })
        }
        .scrollBounceBehavior(.basedOnSize)
        .onPreferenceChange(SheetHeightKey.self) { measured = $0 }
        .environment(\.sheetDismiss, SheetDismiss { then in
            box.then = then
            dismiss()
        })
        .presentationDetents(detents(total: total, cap: cap))
        .presentationDragIndicator(.visible)
        .interactiveDismissDisabled(!dismissible)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label ?? "")
        .accessibilityAddTraits(.isModal)
    }

    private func detents(total: CGFloat, cap: CGFloat) -> Set<PresentationDetent> {
        if measured <= 0 { return [.height(min(380, cap))] }
        return total > cap ? [.height(cap), .large] : [.height(total)]
    }
}

// MARK: - the button

/// What a pressed button does in the design: `filter: brightness(.94)`, the whole button 6 % darker.
struct SheetPress: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.colorMultiply(configuration.isPressed ? Color(white: 0.94) : .white)
    }
}

/// A full-width button of a sheet (`.btn`, `.btn.pri`, `.btn.dng`): 50 pt tall, 15 pt corners, bold text, and an optional
/// icon before it. Plain is the wash colour, primary the accent colour, danger is plain with the danger colour as ink.
/// A button under `.disabled(true)` is dimmed to 40 %.
struct SheetButton: View {
    enum Kind { case plain, primary, danger }

    @Environment(\.sid) private var sid
    @Environment(\.isEnabled) private var enabled
    private let title: String
    private let kind: Kind
    private let icon: String?
    private let action: () -> Void

    init(_ title: String, kind: Kind = .plain, icon: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.kind = kind
        self.icon = icon
        self.action = action
    }

    private var ink: Color {
        switch kind {
        case .primary: return sid.onAccent
        case .danger: return sid.danger
        case .plain: return sid.ink
        }
    }

    private var face: some View {
        HStack(spacing: 8) {
            if let icon { SidIcon(icon, tint: ink) }
            Text(title)
                .font(agFont(14, 700))
                .foregroundStyle(ink)
                .lineLimit(1)
        }
        .frame(maxWidth: .infinity)
        .frame(height: 50)
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 15)
        if SidGlassSystem.isLiquid {
            // iOS 26: a button of glass that gives under the finger, in the accent colour for the main one
            Button(action: action) { face.contentShape(shape) }
                .buttonStyle(ChromeFlat())
                .sidGlass(shape, fallback: .clear, tint: kind == .primary ? sid.accent.opacity(0.9) : sid.wash.opacity(0.5), interactive: true)
                .opacity(enabled ? 1 : 0.4)
        } else {
            Button(action: action) {
                face
                    .background(kind == .primary ? sid.accent : sid.wash, in: shape)
                    .contentShape(shape)
            }
            .buttonStyle(SheetPress())
            .opacity(enabled ? 1 : 0.4)
        }
    }
}
