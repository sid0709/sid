//! Chromium's extension manager (`chrome://extensions`), which Sid opens in a tab and shows as
//! `sid://extensions`: its toolbar wears Sid's mark instead of Chromium's logo.

use std::sync::OnceLock;

use url::Url;

/// Sid's mark, the one the window's own toolbar draws.
const MARK: &str = include_str!("../../../desktop/assets/sid-mark.svg");
const SCRIPT: &str = include_str!("manager_logo.js");

/// Whether `address` is a page of Chromium's extension manager (its list, an extension's details,
/// its shortcuts).
fn is_manager_address(address: &str) -> bool {
    Url::parse(address)
        .is_ok_and(|url| url.scheme() == "chrome" && url.host_str() == Some("extensions"))
}

/// The script for a page at `address`: the manager's logo made Sid's, or none for any other page.
pub(crate) fn manager_logo_script(address: &str) -> Option<&'static str> {
    static FILLED: OnceLock<String> = OnceLock::new();
    is_manager_address(address).then(|| {
        FILLED
            .get_or_init(|| {
                let mark = serde_json::to_string(MARK).unwrap_or_else(|_| "''".into());
                SCRIPT.replace("__SID_MARK__", &mark)
            })
            .as_str()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_managers_pages_get_the_script() {
        for address in [
            "chrome://extensions/",
            "chrome://extensions",
            "chrome://extensions/shortcuts",
            "chrome://extensions/?id=nngceckbapebfimnlniiiahkandclblb",
        ] {
            assert!(manager_logo_script(address).is_some(), "{address}");
        }
        for address in [
            "sid://settings/extensions",
            "chrome://settings/",
            "https://extensions.example/",
            "chrome-extension://nngceckbapebfimnlniiiahkandclblb/popup.html",
            "",
        ] {
            assert!(manager_logo_script(address).is_none(), "{address}");
        }
    }

    #[test]
    fn the_script_carries_sids_mark_as_a_string() {
        let script = manager_logo_script("chrome://extensions/").unwrap();
        assert!(!script.contains("__SID_MARK__"));
        assert!(script.contains(r#"encodeURIComponent("<svg"#));
        assert!(script.contains("#3d6cf5"), "the mark keeps its own colour");
    }
}
