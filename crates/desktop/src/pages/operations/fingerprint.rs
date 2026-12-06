//! The fingerprint protection choice of Settings > Privacy.

use browser_core::{FingerprintLevel, WebPreferences, seed_from_bytes, valid_seed};

use crate::pages::PageSnapshot;

impl PageSnapshot {
    /// Sets the level of fingerprint protection: `off`, `standard` or `strong`. The first time it
    /// leaves Off the profile gets a seed of its own (64 random bits), which it keeps when the
    /// level goes Off and back, so that the same profile gives the same results every run.
    /// Nothing changes for a value that is not a level, for a private or guest window (its page
    /// has no such setting, and its seed is made for the run by the engine) or when the computer
    /// has no random bits to give.
    pub(super) fn change_fingerprint(&mut self, value: &str) -> bool {
        !self.guest && set_level(&mut self.preferences.web, value, random_seed)
    }
}

/// Puts the level `key` names into `web`, with a seed from `make_seed` when it is on and the
/// profile has none yet. False, and `web` as it was, when `key` is no level or no seed can be
/// made.
fn set_level(
    web: &mut WebPreferences,
    key: &str,
    make_seed: impl FnOnce() -> Option<String>,
) -> bool {
    let Some(level) = FingerprintLevel::from_key(key) else {
        return false;
    };
    if level.is_on() && !valid_seed(&web.fingerprint_seed) {
        let Some(seed) = make_seed().filter(|seed| valid_seed(seed)) else {
            return false;
        };
        web.fingerprint_seed = seed;
    }
    web.fingerprint = level;
    true
}

fn random_seed() -> Option<String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).ok()?;
    Some(seed_from_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use browser_core::{FingerprintLevel, Profile, WebPreferences, valid_seed};

    use super::{random_seed, set_level};
    use crate::pages::snapshot::snapshot;

    const SEED: &str = "0123456789abcdef";

    fn window() -> crate::pages::PageSnapshot {
        snapshot(&Profile::default(), false, "", "", false, true)
    }

    #[test]
    fn each_level_is_taken_by_its_key_and_nothing_else_is() {
        let mut snap = window();
        assert_eq!(snap.preferences.web.fingerprint, FingerprintLevel::Off);
        assert!(snap.change_web("fingerprint", "standard"));
        assert_eq!(snap.preferences.web.fingerprint, FingerprintLevel::Standard);
        assert!(snap.change_web("fingerprint", "strong"));
        assert_eq!(snap.preferences.web.fingerprint, FingerprintLevel::Strong);
        assert!(snap.change_web("fingerprint", "off"));
        assert_eq!(snap.preferences.web.fingerprint, FingerprintLevel::Off);
        // A value that is no level is refused and changes nothing, seed included.
        assert!(snap.change_web("fingerprint", "strong"));
        let before = snap.preferences.web.clone();
        for bad in [
            "",
            "Strong",
            "STANDARD",
            " standard",
            "on",
            "1",
            "2",
            "tor",
            "strong\n",
        ] {
            assert!(!snap.change_web("fingerprint", bad), "{bad:?}");
            assert_eq!(snap.preferences.web, before, "{bad:?}");
        }
    }

    #[test]
    fn the_seed_is_made_once_when_the_level_first_leaves_off_and_then_kept() {
        let mut snap = window();
        assert!(snap.preferences.web.fingerprint_seed.is_empty());
        // Off first: nothing to protect with, so nothing is made.
        assert!(snap.change_web("fingerprint", "off"));
        assert!(snap.preferences.web.fingerprint_seed.is_empty());
        assert!(snap.change_web("fingerprint", "standard"));
        let seed = snap.preferences.web.fingerprint_seed.clone();
        assert!(valid_seed(&seed), "{seed:?}");
        // Another level, Off and back on: the same seed every time.
        for key in [
            "strong", "off", "off", "standard", "strong", "off", "strong",
        ] {
            assert!(snap.change_web("fingerprint", key));
            assert_eq!(snap.preferences.web.fingerprint_seed, seed, "{key}");
        }
        // Another profile makes another one.
        let mut other = window();
        assert!(other.change_web("fingerprint", "strong"));
        assert_ne!(other.preferences.web.fingerprint_seed, seed);
    }

    #[test]
    fn a_seed_the_profile_has_is_kept_and_one_that_is_not_a_seed_is_replaced() {
        let mut web = WebPreferences {
            fingerprint_seed: SEED.into(),
            ..WebPreferences::default()
        };
        let made = Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some("fedcba9876543210".to_owned())
        };
        assert!(set_level(&mut web, "standard", make));
        assert_eq!((web.fingerprint_seed.as_str(), made.get()), (SEED, 0));
        // A hand-edited profile: what is not 16 lowercase hex digits is no seed.
        for bad in ["", "abc", "0123456789ABCDEF", "not a seed at all"] {
            web.fingerprint_seed = bad.into();
            assert!(set_level(&mut web, "strong", make), "{bad:?}");
            assert_eq!(web.fingerprint_seed, "fedcba9876543210", "{bad:?}");
        }
        assert_eq!(made.get(), 4);
        // Off needs none: a bad seed stays as it is and nothing is made.
        web.fingerprint_seed = "abc".into();
        assert!(set_level(&mut web, "off", make));
        assert_eq!((web.fingerprint_seed.as_str(), made.get()), ("abc", 4));
    }

    #[test]
    fn with_no_random_bits_the_level_stays_where_it_was() {
        let mut web = WebPreferences::default();
        assert!(!set_level(&mut web, "standard", || None));
        assert_eq!(web, WebPreferences::default());
        // A source that gives something that is no seed is no better.
        assert!(!set_level(&mut web, "strong", || Some("short".into())));
        assert_eq!(web, WebPreferences::default());
        // Turning it off needs none.
        web.fingerprint = FingerprintLevel::Strong;
        assert!(set_level(&mut web, "off", || panic!("no seed is needed")));
        assert_eq!(web.fingerprint, FingerprintLevel::Off);
    }

    #[test]
    fn the_random_seeds_are_seeds_and_differ() {
        let (one, two) = (random_seed().unwrap(), random_seed().unwrap());
        assert!(valid_seed(&one) && valid_seed(&two));
        assert_ne!(one, two);
    }

    #[test]
    fn a_private_or_guest_window_cannot_set_it() {
        let mut private = snapshot(&Profile::default(), false, "", "", true, true);
        let before = private.preferences.web.clone();
        for key in ["off", "standard", "strong"] {
            assert!(!private.change_web("fingerprint", key), "{key}");
        }
        assert_eq!(private.preferences.web, before);
    }
}
