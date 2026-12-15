import AuthenticationServices
import UIKit

/// Google's sign-in page in `ASWebAuthenticationSession` (`sid-server/docs/federated-sign-in.md` 4.1): the system shows
/// it over the app, shares the person's Google session with Safari, and hands back the address Google sends the person
/// to. The Rust side made the address (PKCE, the account server's nonce) and checks the answer.
@MainActor
final class GoogleWebSignIn: NSObject, ASWebAuthenticationPresentationContextProviding {
    enum Failure: Error {
        case cancelled
        case unavailable
    }

    private var session: ASWebAuthenticationSession?

    /// The address the sign-in ended on, or `Failure.cancelled` when the person closed it.
    func run(_ start: MobileGoogleStart) async throws -> String {
        guard let url = URL(string: start.url) else { throw Failure.unavailable }
        return try await withCheckedThrowingContinuation { continuation in
            let session = ASWebAuthenticationSession(url: url, callbackURLScheme: start.callbackScheme) { [weak self] back, error in
                Task { @MainActor in self?.session = nil }
                if let back {
                    continuation.resume(returning: back.absoluteString)
                } else if let error = error as? ASWebAuthenticationSessionError, error.code == .canceledLogin {
                    continuation.resume(throwing: Failure.cancelled)
                } else {
                    continuation.resume(throwing: Failure.unavailable)
                }
            }
            session.presentationContextProvider = self
            // The person's Google session in Safari is used, so an account already signed in there is one tap.
            session.prefersEphemeralWebBrowserSession = false
            self.session = session
            if !session.start() {
                self.session = nil
                continuation.resume(throwing: Failure.unavailable)
            }
        }
    }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        MainActor.assumeIsolated {
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            let active = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
            return active?.windows.first { $0.isKeyWindow } ?? active?.windows.first ?? ASPresentationAnchor()
        }
    }
}
