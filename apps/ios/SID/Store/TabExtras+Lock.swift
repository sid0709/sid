import SwiftUI

// The lock of the private tabs. With it on, leaving the app locks them; the next time they are in front (the person comes
// back to them, or turns to the private set) a full-screen cover (`TabLockLayer`) asks for Face ID, Touch ID or the
// passcode before anything of them shows. The regular tabs are never behind it.

extension TabExtras {
    /// Asks, with the system's own sheet, and opens the private tabs when the person gets through. True when they are open.
    @discardableResult
    func unlock() async -> Bool {
        guard privateLocked else { return true }
        // A device that lost its passcode cannot ask: nothing is left to lock with, and the tabs must not stay shut for good.
        guard Biometrics.canAsk else {
            privateLocked = false
            return true
        }
        guard await Biometrics.confirm(reason: t("ios_tx_lock_reason")) else { return false }
        privateLocked = false
        return true
    }

    /// Turns the lock on or off. Either needs the person to prove who they are, so that a phone left open cannot be made to
    /// give up its private tabs: with the lock on, a stranger cannot switch it off.
    func setLock(_ on: Bool) {
        guard on != prefs.lockPrivate else { return }
        guard Biometrics.canAsk else {
            store.toast(t("ios_tx_lock_needs_passcode"))
            return
        }
        Task {
            guard await Biometrics.confirm(reason: t(on ? "ios_tx_lock_reason_on" : "ios_tx_lock_reason_off")) else { return }
            prefs.lockPrivate = on
            if !on { privateLocked = false }
        }
    }
}
