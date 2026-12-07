//! Which popups are made as pages of Sid's, keeping their opener.

use std::sync::OnceLock;

/// The runtime style of the page that asks for a popup. CEF keeps the book-keeping of a popup by
/// the style of its opener, so the window a popup is given has to be of that style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opener {
    /// A page in a view of Sid's own (Linux, `SID_RUNTIME_STYLE=alloy`).
    Alloy,
    /// A page in a Views window: every page in the default style on a Mac, and Chromium's own
    /// pages such as `chrome://extensions`.
    Chrome,
}

impl Opener {
    pub(super) fn of(style: cef::RuntimeStyle) -> Self {
        if style == cef::RuntimeStyle::ALLOY {
            Self::Alloy
        } else {
            Self::Chrome
        }
    }
}

/// Whether popups of pages in Chrome style keep their opener: on, unless `SID_CHROME_POPUPS=0`.
///
/// Without it `window.open` of such a page returns null, which sign-in flows (OAuth, "Continue
/// with Google") and Notion's own check read as "your browser is blocking popups". The path (a
/// popup's own Views window, `host/macos/chrome.rs`) has not been run in the real app yet; the
/// variable turns it off again should a popup go wrong there.
pub(super) fn chrome_popups() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| chrome_popups_from(std::env::var("SID_CHROME_POPUPS").ok().as_deref()))
}

fn chrome_popups_from(value: Option<&str>) -> bool {
    value != Some("0")
}

/// Whether a popup to `address` is made as a page of Sid's: a web page, or a blank one that the
/// opener's script fills in or sends somewhere, as sign-in and payment flows do.
///
/// A page in Chrome style never gets the parked window of a page in Alloy style: CEF files such a
/// popup under the wrong step, finds no record of it when Chromium has made its contents and
/// stops on the empty record (`CefBrowserInfoManager::WebContentsCreated`; seen on 2026-12-07 as
/// a crash in "Open Web Store" of `chrome://extensions`). Its popup opens as a tab instead,
/// without `window.opener`.
pub(super) fn keeps_opener(address: &str, opener: Opener, chrome_popups: bool) -> bool {
    let page = address.is_empty()
        || address == "about:blank"
        || browser_core::web_address(address).is_some();
    page && (opener == Opener::Alloy || chrome_popups)
}

#[cfg(test)]
mod tests {
    use super::{Opener, chrome_popups_from, keeps_opener};

    #[test]
    fn web_and_blank_popups_keep_their_opener() {
        for address in [
            "https://accounts.example/authorize?client=1",
            "http://localhost:3000/callback",
            "",
            "about:blank",
        ] {
            assert!(keeps_opener(address, Opener::Alloy, false), "{address}");
        }
        assert!(!keeps_opener("sid://settings", Opener::Alloy, false));
        assert!(!keeps_opener("javascript:alert(1)", Opener::Alloy, false));
        assert!(!keeps_opener("file:///etc/hosts", Opener::Alloy, false));
    }

    #[test]
    fn a_page_in_chrome_style_opens_its_popups_as_tabs() {
        // The crash of "Open Web Store" in `chrome://extensions`: the popup of a page in Chrome
        // style must never be made as a page of Alloy style.
        for address in ["https://chromewebstore.google.com/", "", "about:blank"] {
            assert!(!keeps_opener(address, Opener::Chrome, false), "{address}");
        }
        // The designed path is taken for web pages only.
        assert!(keeps_opener("https://pay.example/", Opener::Chrome, true));
        assert!(!keeps_opener("sid://settings", Opener::Chrome, true));
    }

    #[test]
    fn popups_of_chrome_pages_keep_their_opener_unless_turned_off() {
        assert!(chrome_popups_from(None));
        assert!(chrome_popups_from(Some("1")));
        assert!(!chrome_popups_from(Some("0")));
    }

    #[test]
    fn the_opener_style_follows_the_runtime_style() {
        assert_eq!(Opener::of(cef::RuntimeStyle::ALLOY), Opener::Alloy);
        assert_eq!(Opener::of(cef::RuntimeStyle::CHROME), Opener::Chrome);
        // Never reported, but anything else is not a page of Alloy style.
        assert_eq!(Opener::of(cef::RuntimeStyle::DEFAULT), Opener::Chrome);
    }
}
