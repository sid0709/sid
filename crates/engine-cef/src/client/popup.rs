//! Which popups are made as pages of Sid's, keeping their opener.

/// Whether a popup to `address` is made as a page of Sid's: a web page, or a blank one that the
/// opener's script fills in or sends somewhere, as sign-in and payment flows do.
pub(super) fn keeps_opener(address: &str) -> bool {
    address.is_empty() || address == "about:blank" || browser_core::web_address(address).is_some()
}

#[cfg(test)]
mod tests {
    use super::keeps_opener;

    #[test]
    fn web_and_blank_popups_keep_their_opener() {
        assert!(keeps_opener("https://accounts.example/authorize?client=1"));
        assert!(keeps_opener("http://localhost:3000/callback"));
        assert!(keeps_opener(""));
        assert!(keeps_opener("about:blank"));
        assert!(!keeps_opener("sid://settings"));
        assert!(!keeps_opener("javascript:alert(1)"));
        assert!(!keeps_opener("file:///etc/hosts"));
    }
}
