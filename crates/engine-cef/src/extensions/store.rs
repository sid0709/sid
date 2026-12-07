//! The Chrome Web Store, where extensions are found and installed: which addresses are the Store's
//! and the script that makes its install button say Sid.

use url::Url;

/// The script that swaps the Store's "Chrome" in its install button for Sid's name.
const WORDS: &str = include_str!("store_words.js");

/// Whether `address` is a page of the Chrome Web Store, old or new.
pub(crate) fn is_store_address(address: &str) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    if url.scheme() != "https" {
        return false;
    }
    match url.host_str() {
        Some("chromewebstore.google.com") => true,
        Some("chrome.google.com") => {
            url.path() == "/webstore" || url.path().starts_with("/webstore/")
        }
        _ => false,
    }
}

/// The script for a page at `address`: the Store's words in Sid's name, or none for any other page.
pub(crate) fn store_words_script(address: &str) -> Option<&'static str> {
    is_store_address(address).then_some(WORDS)
}

/// The script that gives the Store's own words back, for a page an agent works on.
pub(crate) const RESTORE_WORDS: &str =
    "if (typeof window.__sidStoreWords === 'function') { window.__sidStoreWords(); }";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_stores_own_addresses_get_the_script() {
        for address in [
            "https://chromewebstore.google.com/",
            "https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh",
            "https://chrome.google.com/webstore",
            "https://chrome.google.com/webstore/detail/bitwarden/nngceckbapebfimnlniiiahkandclblb?hl=ko",
        ] {
            assert!(is_store_address(address), "{address}");
            assert!(store_words_script(address).is_some(), "{address}");
        }
        for address in [
            "http://chromewebstore.google.com/",
            "https://chromewebstore.google.com.evil.example/",
            "https://evil.example/chromewebstore.google.com/",
            "https://chrome.google.com/",
            "https://chrome.google.com/webstorefront",
            "https://www.google.com/webstore",
            "chrome://extensions",
            "sid://settings/extensions",
            "not an address",
            "",
        ] {
            assert!(!is_store_address(address), "{address}");
            assert!(store_words_script(address).is_none(), "{address}");
        }
    }

    /// The script is run under Node with a made-up page (`store_words_check.js`) when Node is
    /// installed: what it swaps, where (also in shadow roots) and what stopping gives back.
    #[test]
    fn the_store_script_swaps_the_words() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/extensions");
        let output = match std::process::Command::new("node")
            .arg(folder.join("store_words_check.js"))
            .arg(folder.join("store_words.js"))
            .output()
        {
            Ok(output) => output,
            Err(error) => {
                eprintln!("Node is not installed ({error}): the script was not run");
                return;
            }
        };
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
