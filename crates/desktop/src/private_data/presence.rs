//! The local user check before a saved card is filled, or saved passwords are shown, copied or
//! exported. The details are read only after it passes. The platform modules under presence/
//! ask the user: Touch ID or the Mac password on macOS, Windows Hello or a PIN on Windows. Linux
//! has no desktop-wide way to ask, so cards fill as before and passwords stay hidden there.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

// Tests build this on every host: it only calls `platform_windows`, which exists everywhere.
#[cfg(any(target_os = "windows", test))]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod other;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use other as os;

/// Asks the user to confirm that they are filling a saved card.
pub(crate) async fn confirm_card_use() -> Result<(), String> {
    os::confirm_card_use().await
}

/// Asks the user to unlock a private window that was locked while Sid was in the background.
pub(crate) async fn confirm_unlock() -> Result<(), String> {
    os::confirm_unlock().await
}

/// Asks the user to confirm that they are the one letting another device into their Sid account: the last step of
/// a join, after the codes matched (`sid-server/docs/federated-sign-in.md` 4.3).
pub(crate) async fn confirm_device_approval() -> Result<(), String> {
    os::confirm_device_approval().await
}

/// Asks the user to confirm that they are the one deleting their Sid account, when a deletion asked for on the
/// website waits for this device (`sid-server/docs/federated-sign-in.md` 4.6).
pub(crate) async fn confirm_account_deletion() -> Result<(), String> {
    os::confirm_account_deletion().await
}

/// Asks the user to confirm that they are the one seeing, copying or exporting saved
/// passwords; `reason` finishes the system's "Sid is trying to …" line.
pub(crate) async fn confirm_password_access(reason: &str) -> Result<(), String> {
    os::confirm_password_access(reason).await
}
