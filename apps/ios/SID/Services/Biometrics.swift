import LocalAuthentication

/// Face ID, Touch ID or the device passcode, asked for by what the app keeps back: private tabs that are locked, saved
/// passwords, addresses and cards. The system shows its own sheet; Sid only learns whether the person got through.
enum Biometrics {
    /// Whether the device can ask at all: it has a passcode (and so, maybe, Face ID or Touch ID). Without one nothing can
    /// be locked, and the features that need the check say so instead of leaving the door open.
    static var canAsk: Bool {
        var error: NSError?
        return LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: &error)
    }

    /// True when the person proved who they are. Face ID or Touch ID first; the passcode is the way out when the biometry
    /// fails or is not set up. `reason` says why, in a short sentence, and is shown by the system.
    static func confirm(reason: String) async -> Bool {
        let context = LAContext()
        do {
            return try await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)
        } catch {
            return false
        }
    }
}
