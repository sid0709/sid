import Security
import SwiftUI

/// What the button at the left of the address opens (the lock, the shield or the warning): whether the connection to the
/// site is secure, what that means for what is typed there, and the certificate the site showed. It says nothing of the
/// blocker: that is the page menu's site page (`SiteInfoSheetBody`).
struct ConnectionSheet: View {
    let onDismiss: () -> Void

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: t("ios_conn_title")) {
            VStack(alignment: .leading, spacing: 0) { ConnectionSheetBody() }
        }
    }
}

private struct ConnectionSheetBody: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid

    var body: some View {
        if let tab = store.state.active {
            let address = tab.address
            let host = displayHost(address: address).isEmpty ? address : displayHost(address: address)
            let refused = store.certificateErrors.contains(tab.id)
            let secure = !refused && addressSecurity(address: address) == .secure
            SheetHeader(title: host, subtitle: t(secure ? "address_secure" : "address_not_secure")) {
                SheetIconTile(secure ? "lock" : "warn", tint: secure ? sid.brand : sid.warn)
            }
            SheetHint(t(secure ? "ios_conn_secure_detail" : (refused ? "ios_conn_refused_detail" : "ios_conn_insecure_detail")))
            if secure, let certificate = SiteCertificate(trust: store.pages[tab.id]?.webView.serverTrust) {
                SheetList {
                    SheetRow(t("ios_conn_issued_to"), small: certificate.subject)
                    if let issuer = certificate.issuer { SheetRow(t("ios_conn_issued_by"), small: issuer) }
                    if let expiry = certificate.expiry {
                        SheetRow(t("ios_conn_valid_until"), small: expiry.formatted(date: .long, time: .omitted))
                    }
                }
                .padding(.top, 12)
            }
        }
    }
}

/// The certificate a site showed, as much of it as the person is told: whom it was issued to, by whom, and until when (the
/// date from iOS 18).
private struct SiteCertificate {
    let subject: String
    let issuer: String?
    let expiry: Date?

    init?(trust: SecTrust?) {
        guard let trust, let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate], let leaf = chain.first,
              let subject = SecCertificateCopySubjectSummary(leaf) as String? else { return nil }
        self.subject = subject
        issuer = chain.count > 1 ? SecCertificateCopySubjectSummary(chain[1]) as String? : nil
        if #available(iOS 18, *) {
            expiry = SecCertificateCopyNotValidAfterDate(leaf) as Date?
        } else {
            expiry = nil
        }
    }
}

private struct ConnectionInfoActionKey: EnvironmentKey {
    static let defaultValue: (() -> Void)? = nil
}

extension EnvironmentValues {
    /// Opens the connection security of the page in front: what the button at the left of the address does on a web page.
    /// Nil where there is none to open; the button then starts typing an address, as the rest of the pill does.
    var openConnectionInfo: (() -> Void)? {
        get { self[ConnectionInfoActionKey.self] }
        set { self[ConnectionInfoActionKey.self] = newValue }
    }
}
