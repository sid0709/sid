import AuthenticationServices
import SwiftUI
import UIKit

/// Sign in with Apple (`sid-server/docs/federated-sign-in.md` 4.9): Apple's own sheet, asking for the email only, which
/// the person may hide behind a relay address. The nonce is the account server's, given to Apple as it is; Apple puts it
/// in the ID token. The answer is the ID token and the authorization code, as text.
@MainActor
final class AppleIDSignIn: NSObject, ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding {
    struct Answer: Sendable {
        let identityToken: String
        let authorizationCode: String
    }

    enum Failure: Error {
        case cancelled
        case unavailable
    }

    private var continuation: CheckedContinuation<Answer, Error>?
    private var controller: ASAuthorizationController?

    func run(nonce: String) async throws -> Answer {
        let request = ASAuthorizationAppleIDProvider().createRequest()
        request.requestedScopes = [.email]
        request.nonce = nonce
        let controller = ASAuthorizationController(authorizationRequests: [request])
        controller.delegate = self
        controller.presentationContextProvider = self
        return try await withCheckedThrowingContinuation { continuation in
            self.continuation?.resume(throwing: Failure.cancelled)
            self.continuation = continuation
            self.controller = controller
            controller.performRequests()
        }
    }

    nonisolated func authorizationController(
        controller: ASAuthorizationController, didCompleteWithAuthorization authorization: ASAuthorization
    ) {
        let credential = authorization.credential as? ASAuthorizationAppleIDCredential
        let token = credential?.identityToken.flatMap { String(data: $0, encoding: .utf8) }
        let code = credential?.authorizationCode.flatMap { String(data: $0, encoding: .utf8) } ?? ""
        let result: Result<Answer, Error> = token.map { .success(Answer(identityToken: $0, authorizationCode: code)) }
            ?? .failure(Failure.unavailable)
        Task { @MainActor in self.finish(result) }
    }

    nonisolated func authorizationController(controller: ASAuthorizationController, didCompleteWithError error: Error) {
        let cancelled = (error as? ASAuthorizationError)?.code == .canceled
        Task { @MainActor in self.finish(.failure(cancelled ? Failure.cancelled : Failure.unavailable)) }
    }

    nonisolated func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor {
        MainActor.assumeIsolated {
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            let active = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
            return active?.windows.first { $0.isKeyWindow } ?? active?.windows.first ?? ASPresentationAnchor()
        }
    }

    private func finish(_ result: Result<Answer, Error>) {
        continuation?.resume(with: result)
        continuation = nil
        controller = nil
    }
}

/// Apple's own "Continue with Apple" button (its look is Apple's to set: black on light, white on dark), with a tap that
/// runs Sid's flow: the server's nonce first, then Apple's sheet.
struct AppleIDButton: View {
    @Environment(\.colorScheme) private var scheme
    let enabled: Bool
    let action: () -> Void

    var body: some View {
        AppleIDButtonView(dark: scheme == .dark, action: action)
            .id(scheme)
            .frame(height: 48)
            .frame(maxWidth: .infinity)
            .disabled(!enabled)
            .opacity(enabled ? 1 : 0.5)
            .accessibilityAddTraits(.isButton)
    }
}

private struct AppleIDButtonView: UIViewRepresentable {
    let dark: Bool
    let action: () -> Void

    func makeUIView(context: Context) -> ASAuthorizationAppleIDButton {
        let button = ASAuthorizationAppleIDButton(
            authorizationButtonType: .continue, authorizationButtonStyle: dark ? .white : .black
        )
        button.cornerRadius = 12
        button.addTarget(context.coordinator, action: #selector(Coordinator.tap), for: .touchUpInside)
        return button
    }

    func updateUIView(_ button: ASAuthorizationAppleIDButton, context: Context) {
        context.coordinator.action = action
    }

    func makeCoordinator() -> Coordinator { Coordinator(action: action) }

    final class Coordinator: NSObject {
        var action: () -> Void

        init(action: @escaping () -> Void) { self.action = action }

        @objc func tap() { action() }
    }
}
