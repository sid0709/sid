import Foundation
import Network

/// Whether the device has a network that reaches the internet (read from any thread).
final class NetworkMonitor: @unchecked Sendable {
    private let monitor = NWPathMonitor()
    private let lock = NSLock()
    private var satisfied = true

    init() {
        monitor.pathUpdateHandler = { [weak self] path in
            guard let self else { return }
            lock.lock()
            satisfied = path.status == .satisfied
            lock.unlock()
        }
        monitor.start(queue: DispatchQueue(label: "org.sid.network", qos: .utility))
    }

    var isOnline: Bool {
        lock.lock()
        defer { lock.unlock() }
        return satisfied
    }

    deinit { monitor.cancel() }
}
