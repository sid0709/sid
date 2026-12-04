//! The local user check before a saved card is filled. The card's details are read only after it
//! passes. The platform modules under presence/ ask the user: Touch ID or the Mac password on
//! macOS, and the platforms that follow.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

#[cfg(target_os = "windows")]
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
