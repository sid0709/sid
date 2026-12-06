//! Which style Sid's pages are made in. Chrome style runs extensions (`docs/chrome-runtime.md`);
//! Alloy style is what Sid used before them, and the only one Linux can host.
//!
//! The style is chosen once, at launch, from the saved preference and the environment's
//! `SID_RUNTIME_STYLE` (which wins). A page keeps the style it was made with.

use std::sync::atomic::{AtomicBool, Ordering};

use browser_core::RuntimeStyle;

static CHROME: AtomicBool = AtomicBool::new(false);

/// Sets the style for the pages made from now on. Called once, as the runtime starts.
pub(crate) fn init(chosen: RuntimeStyle) {
    let style = chosen.effective(
        RuntimeStyle::environment().as_deref(),
        RuntimeStyle::HOSTS_CHROME,
    );
    CHROME.store(style == RuntimeStyle::Chrome, Ordering::Release);
}

/// Chrome style could not be made on this system (a page's window kept its frame): the pages made
/// from now on are Alloy.
#[cfg(target_os = "macos")]
pub(crate) fn refuse_chrome() {
    CHROME.store(false, Ordering::Release);
}

/// Whether the pages made now are of Chrome style.
pub(crate) fn chrome() -> bool {
    CHROME.load(Ordering::Acquire)
}

/// The style a native page asks CEF for.
#[cfg(target_os = "windows")]
pub(crate) fn cef_style() -> cef::RuntimeStyle {
    if chrome() {
        cef::RuntimeStyle::CHROME
    } else {
        cef::RuntimeStyle::ALLOY
    }
}

/// Whether pages are made in Chrome style, which Chromium's extensions need. `false` on Linux,
/// with `SID_RUNTIME_STYLE=alloy`, and when the person turned the setting off.
pub fn chrome_style_active() -> bool {
    chrome()
}
