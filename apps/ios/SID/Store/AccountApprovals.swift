import Foundation

/// What this iPhone answers for the account (`sid-server/docs/federated-sign-in.md` 4.3, 4.6): another device's request
/// for the key, and a deletion asked for on the website. The key goes to the other device only after the person saw the
/// same six digits on both and passed Face ID, Touch ID or the passcode; a deletion is confirmed only after the person's
/// yes and the same check. Checked when the app comes forward, on the account's events, and on a notification's tap.
@MainActor
final class AccountApprovals: ObservableObject {
    struct Request: Equatable, Identifiable {
        let id: String
        let deviceName: String
        let platform: String
        var step: Step
    }

    enum Step: Equatable {
        /// "A device asks to join": show the code, refuse, or later.
        case asked
        /// Opened: waiting for the other device to show its code.
        case opening
        /// Both devices show `code`: the person says whether they match.
        case compare(code: String)
    }

    struct Deletion: Equatable, Identifiable {
        let requestedAt: UInt64
        var id: UInt64 { requestedAt }
    }

    @Published private(set) var request: Request?
    @Published private(set) var deletion: Deletion?
    @Published private(set) var busy = false
    @Published var failure: String?
    /// The account was deleted from here: the controller signs this device out of its views.
    var onDeleted: (@MainActor () async -> Void)?

    private let account: MobileAccount
    /// Requests and deletions the person put off: asked about once each.
    private var putOff = Set<String>()
    private var deletionPutOff: UInt64?
    private var waiter: Task<Void, Never>?

    init(account: MobileAccount) {
        self.account = account
    }

    /// Looks for a request to answer and a deletion to confirm.
    func check() async {
        let account = self.account
        if request == nil,
           let requests = try? await Task.detached(operation: { try account.joinRequests() }).value,
           let next = requests.first(where: { !$0.taken && !putOff.contains($0.id) }) {
            request = Request(id: next.id, deviceName: next.deviceName, platform: next.platform, step: .asked)
        }
        do {
            let waiting = try await Task.detached { try account.deletion() }.value
            if let waiting, waiting.status == "confirm", waiting.requestedAt != deletionPutOff {
                deletion = Deletion(requestedAt: waiting.requestedAt)
            } else if waiting == nil {
                deletion = nil
            }
        } catch {
            // Offline or signed out: what is shown stays until the next check.
        }
    }

    /// The person wants to compare codes: this device opens the request and waits for the other to show its code.
    func open() async {
        guard var current = request, current.step == .asked, !busy else { return }
        busy = true
        defer { busy = false }
        failure = nil
        let account = self.account
        let id = current.id
        do {
            try await Task.detached { try account.approvalOpen(requestId: id) }.value
        } catch {
            failure = AccountGoogle.message(error)
            request = nil
            return
        }
        current.step = .opening
        request = current
        waiter?.cancel()
        waiter = Task { [weak self] in
            while !Task.isCancelled {
                guard let progress = try? await Task.detached(operation: {
                    try account.approvalWait(requestId: id, waitSeconds: 20)
                }).value else {
                    self?.close(id)
                    return
                }
                guard let self, !Task.isCancelled, self.request?.id == id else { return }
                switch progress {
                case .waiting:
                    continue
                case let .code(code):
                    self.request?.step = .compare(code: code)
                    return
                case .closed:
                    self.close(id)
                    return
                }
            }
        }
    }

    /// The codes match: after Face ID, Touch ID or the passcode, the key goes to the other device.
    func grant() async {
        guard let current = request, case .compare = current.step, !busy else { return }
        guard await Biometrics.confirm(reason: t("ios_join_biometric_reason")) else { return }
        busy = true
        defer { busy = false }
        let account = self.account
        let id = current.id
        do {
            try await Task.detached { try account.approvalGrant(requestId: id) }.value
            close(id)
        } catch {
            failure = AccountGoogle.message(error)
        }
    }

    /// Refuses the request (the codes differ, or the person does not know the device).
    func deny() async {
        guard let current = request else { return }
        let account = self.account
        let id = current.id
        close(id)
        _ = try? await Task.detached { try account.approvalDeny(requestId: id) }.value
    }

    /// Not now: the request stays for another device of the account to answer.
    func later() {
        guard let current = request else { return }
        putOff.insert(current.id)
        close(current.id)
    }

    func keepAccount() async {
        guard deletion != nil, !busy else { return }
        busy = true
        defer { busy = false }
        let account = self.account
        do {
            try await Task.detached { try account.cancelDeletion() }.value
            deletion = nil
        } catch {
            failure = AccountGoogle.message(error)
        }
    }

    func deleteAccount() async {
        guard deletion != nil, !busy else { return }
        guard await Biometrics.confirm(reason: t("ios_delete_biometric_reason")) else { return }
        busy = true
        defer { busy = false }
        let account = self.account
        do {
            try await Task.detached { try account.confirmDeletion() }.value
            deletion = nil
            await onDeleted?()
        } catch {
            failure = AccountGoogle.message(error)
        }
    }

    func deletionLater() {
        deletionPutOff = deletion?.requestedAt
        deletion = nil
    }

    /// Forgets everything shown (the device signed out).
    func reset() {
        waiter?.cancel()
        waiter = nil
        request = nil
        deletion = nil
        putOff = []
        deletionPutOff = nil
    }

    private func close(_ id: String) {
        guard request?.id == id else { return }
        waiter?.cancel()
        waiter = nil
        request = nil
    }
}
