import SwiftUI

// The top bar of the agent home (the way back, the "Agent" label, the leash) and the popover that opens from the leash.
// They moved here from AgentHome.swift, which had reached the 500-line limit; `TopBar` and `LeashPop` lost `private` so the home
// can use them. The pills and the popover are Liquid Glass on iOS 26 (AgentGlass.swift) and the flat colour before that.

// MARK: - the top bar

struct TopBar: View {
    @ObservedObject var st: AgentState
    let backText: String
    let onBack: () -> Void
    let top: CGFloat
    let backMax: CGFloat
    /// The person's Sid account, shown at the end of the bar while signed in; a tap opens its page in Settings.
    var account: AccountController? = nil
    var onAccount: () -> Void = {}

    var body: some View {
        SidGlassGroup(spacing: 12) { bar }
            .padding(.leading, 12)
            .padding(.trailing, 12)
            .padding(.top, top + 10)
            .padding(.bottom, 6)
    }

    private var bar: some View {
        HStack(spacing: 8) {
            AgCapWidth(max: backMax) {
                HStack(spacing: 6) {
                    AgIcon("back", size: 18, tint: Ag.ink)
                    SidMark(width: 10, tint: Ag.brand)
                        .frame(width: 18, height: 18)
                        .background(RoundedRectangle(cornerRadius: 6).fill(Ag.wash))
                    AgText(backText, size: 13.5, weight: 650, lh: 1.2, maxLines: 1)
                }
                .padding(.leading, 8)
                .padding(.trailing, 14)
            }
            .frame(height: 40)
            .agPane(Capsule(), fill: Ag.pill, interactive: true)
            .agTap(onBack)
            .layoutPriority(1)
            ModeLabel(st: st)
            HStack(spacing: 6) {
                AgIcon("shield", size: 17, tint: Ag.accent)
                AgText(LEASH[st.leash].0, size: 13.5, weight: 720, color: Ag.accent, lh: 1.2, maxLines: 1)
            }
            .padding(.leading, 10)
            .padding(.trailing, 14)
            .frame(height: 40)
            .agPane(Capsule(), fill: Ag.pill, interactive: true)
            .agTap { st.leashPop.toggle() }
            .layoutPriority(1)
            if let account {
                AccountBadge(account: account, onTap: onAccount)
            }
        }
    }
}

/// The signed-in account at the end of the top bar, as Full Agent shows the window's profile on the Mac. The phone knows
/// the account by its email alone, so the badge is the email's first letter, in the accent colour of the bar's pills.
private struct AccountBadge: View {
    @ObservedObject var account: AccountController
    let onTap: () -> Void

    var body: some View {
        if let email = account.view.email, let letter = accountInitial(email) {
            Text(letter)
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(Ag.accent)
                .frame(width: 40, height: 40)
                .background(Circle().fill(Ag.accent.opacity(0.18)))
                .overlay(Circle().strokeBorder(Ag.line, lineWidth: 1))
                .agTap(onTap)
                .accessibilityElement()
                .accessibilityLabel(email)
                .accessibilityAddTraits(.isButton)
        }
    }
}

/// The first letter or digit of an email's name part, in capitals ("robin@example.com" is "R").
func accountInitial(_ email: String) -> String? {
    let name = email.split(separator: "@").first ?? Substring(email)
    return name.first(where: { $0.isLetter || $0.isNumber }).map { String($0).uppercased() }
}

/// The "Agent" label: a tap opens the three modes. (A long press goes back to the index of screens of the demo.)
private struct ModeLabel: View {
    @ObservedObject var st: AgentState
    @Environment(\.agOpenIndex) private var openIndex

    var body: some View {
        HStack(spacing: 8) {
            glow
            AgText(st.amnesia ? "Agent · not remembering" : "Agent", size: 14, weight: 740, lh: 1.2, ls: 0.01, maxLines: 1)
        }
        .frame(maxWidth: .infinity)
        .frame(height: 40)
        .contentShape(Rectangle())
        .gesture(
            LongPressGesture(minimumDuration: 0.6).onEnded { _ in openIndex?() }
                .exclusively(before: TapGesture().onEnded { st.sheet = .modes })
        )
        .accessibilityAddTraits(.isButton)
    }

    @ViewBuilder private var glow: some View {
        if st.amnesia {
            ZStack {
                Circle().fill(rgba(147, 162, 194, 0.2)).frame(width: 15, height: 15)
                Circle().fill(Ag.muted).frame(width: 9, height: 9)
            }
            .frame(width: 9, height: 9)
        } else {
            TimelineView(.animation) { tl in
                let p = 1 - 0.55 * AgLoop.reverse(tl.date.timeIntervalSinceReferenceDate, 1.2)
                ZStack {
                    Circle().fill(RadialGradient(colors: [rgba(83, 210, 240, 0.9 * p), rgba(83, 210, 240, 0)], center: .center, startRadius: 0, endRadius: 14))
                        .frame(width: 28, height: 28)
                    Circle().fill(rgba(83, 210, 240, 0.2)).frame(width: 15, height: 15)
                    Circle().fill(Ag.glow).frame(width: 9, height: 9)
                }
                .frame(width: 9, height: 9)
            }
        }
    }
}

// MARK: - how much to hand over

struct LeashPop: View {
    @ObservedObject var st: AgentState

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 24)
        VStack(alignment: .leading, spacing: 12) {
            AgText("How much should Sid do on its own?", size: 16, weight: 700, lh: 1.3, ls: -0.01)
            Seg3(labels: LEASH.map { $0.0 }, selected: st.leash, icons: LEASH.map { $0.1 }, onSelect: { st.leash = $0 })
            AgText(LEASH[st.leash].2, size: 13, color: Ag.softText, lh: 1.5)
                .frame(minHeight: 20, alignment: .topLeading)
            HStack(alignment: .top, spacing: 9) {
                AgIcon("lock", size: 16, tint: Color(hex: 0xFFA99C)).padding(.top, 2)
                Lead("Things that can't be undone", " like submitting, paying or deleting are always asked first, whichever you pick. Payments and passwords are never used.",
                     size: 12.5, color: Ag.muted, lh: 1.5)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 14).fill(rgba(255, 139, 123, 0.08)))
            .overlay(RoundedRectangle(cornerRadius: 14).strokeBorder(rgba(255, 139, 123, 0.2), lineWidth: 1))
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 0) {
                    AgText("Don't remember this time", size: 14.5, weight: 700, lh: 1.4)
                    AgText("I won't use or save memories", size: 12.5, color: Ag.muted, lh: 1.4)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                AgSwitch(on: st.amnesia) { st.amnesia = $0 }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity)
            .agPlate(RoundedRectangle(cornerRadius: 18), fill: Ag.wash)
            AgText("See the gesture guide", size: 13, weight: 700, color: Ag.accent, lh: 1.2, align: .center)
                .padding(.vertical, 4)
                .padding(.horizontal, 2)
                .agTap(scale: 0.96) { st.leashPop = false; st.sheet = .help }
                .frame(maxWidth: .infinity)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .environment(\.agOnGlass, true)
        .clipShape(shape)
        .overlay(shape.strokeBorder(Ag.line, lineWidth: 1))
        .agPane(shape, fill: Ag.sheet, tint: Ag.sheet.opacity(0.6))
        .modifier(AgElev(24, Color.black.opacity(0.6), corner: 24))
    }
}
