import SwiftUI

/// The pill of glass at the top of the page that goes with translation: it offers to translate a page that is in another
/// language, says that it works, and says what language the page was in, with a button to show the original.
struct TranslateBanner: View {
    @Environment(\.sid) private var sid
    @ObservedObject var translator: PageTranslator
    @ObservedObject var reading: ReadingTools
    let tab: UInt64

    var body: some View {
        let phase = translator.phase(of: tab)
        SidGlassGroup(spacing: 12) {
            ZStack {
                switch phase {
                case .idle:
                    EmptyView()
                case .offer:
                    pill {
                        SidIcon("translate", size: 20, tint: sid.accent)
                        SheetText(t("ios_tr_offer", PageTranslator.name(of: PageTranslator.target)), size: 14, weight: 620, maxLines: 1)
                        action(t("ios_tr_translate_short"), prominent: true) { reading.translatePage() }
                        menu(offer: true)
                    }
                case .working:
                    pill {
                        SheetSpinner(size: 18)
                        SheetText(t("ios_tr_working"), size: 14, weight: 620, maxLines: 1)
                    }
                case let .done(source):
                    pill {
                        SidIcon("translate", size: 20, tint: sid.accent)
                        SheetText(t("ios_tr_done", PageTranslator.name(of: source)), size: 14, weight: 620, maxLines: 1)
                        action(t("ios_tr_original"), prominent: false) { reading.showOriginal() }
                        menu(offer: false)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity)
        .animation(.sidGlass, value: phase)
    }

    private func pill<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        SidGlassPill(height: 46, horizontal: 14) { content() }
            .sidGlassMaterialize()
            .transition(.scale(scale: 0.9, anchor: .top).combined(with: .opacity))
            .accessibilityElement(children: .contain)
    }

    private func action(_ title: String, prominent: Bool, perform: @escaping () -> Void) -> some View {
        Button {
            perform()
            sidHaptic(.light)
        } label: {
            SheetText(title, size: 13.5, color: prominent ? sid.onAccent : sid.accent, weight: 700, maxLines: 1)
                .padding(.horizontal, 12)
                .frame(height: 32)
                .background(prominent ? sid.accent : sid.accent.opacity(0.14), in: Capsule())
                .contentShape(Capsule())
        }
        .sidGlassTouch(scale: 0.92)
    }

    /// Another language to translate into; on the offer, also not now, or never for this site.
    private func menu(offer: Bool) -> some View {
        Menu {
            Button { reading.chooseLanguage() } label: { Label(t("ios_tr_into_more"), systemImage: "globe") }
            if offer {
                Divider()
                Button(t("ios_tr_not_now")) { reading.dismissOffer() }
                Button(t("ios_tr_never_site"), role: .destructive) { reading.dismissOffer(never: true) }
            }
        } label: {
            SidIcon("dots", size: 20, tint: sid.muted)
                .frame(width: 32, height: 32)
                .contentShape(Circle())
        }
        .accessibilityLabel(t("ios_tr_more"))
    }
}
