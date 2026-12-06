//! Sid's side of the fingerprint protection that Sid's own build of CEF carries.
//!
//! The patched engine reads two preferences of a profile's request context and puts the value
//! of `sid.identity` on the command line of every renderer it starts for that profile, as
//! `--sid-identity`; Blink reads it once. Sid registers both preferences itself (stock CEF's own
//! API) and writes `sid.identity`; `sid.lang` is registered and not written yet. On stock CEF
//! nothing reads either, so nothing is written there (see [`crate::sid_engine`]).
//!
//! An empty `sid.identity` means the profile is not protected. What it holds is made by
//! [`browser_core::engine_identity`] from the profile's level, seed and time zone. A private or
//! guest window never uses the profile's seed, which would link its pages to the profile: it
//! gets a seed made at random once per run, kept in memory and never saved.

use std::sync::OnceLock;

use browser_core::{WebPreferences, engine_identity, seed_from_bytes, valid_seed};
use cef::{
    CefString, ImplPreferenceRegistrar, ImplValue, PreferenceRegistrar, PreferencesType,
    RequestContext, value_create,
};

use super::preferences::write_preference;

/// What the engine puts on each renderer: base64 of the identity's JSON; empty, nothing.
const IDENTITY: &str = "sid.identity";
/// Registered for the engine's later use; Sid does not set it.
const LANGUAGE: &str = "sid.lang";

/// The custom preferences, which are strings with an empty default.
const REGISTERED: [&str; 2] = [IDENTITY, LANGUAGE];

/// Registers the preferences of every request context, where CEF asks for them
/// (`BrowserProcessHandler::on_register_custom_preferences`).
pub(super) fn register(kind: PreferencesType, registrar: &PreferenceRegistrar) {
    // The global kind is for the whole process; the identity belongs to a profile's context.
    if kind != PreferencesType::REQUEST_CONTEXT {
        return;
    }
    for name in REGISTERED {
        let Some(mut default) = value_create() else {
            continue;
        };
        default.set_string(Some(&CefString::from("")));
        registrar.add_preference(Some(&CefString::from(name)), Some(&mut default));
    }
}

/// Puts the protection of `next` into a profile's context: when this is the first time (no
/// `previous`) or one of the level, the seed or the time zone changed. `private` is a context
/// that is kept in memory for a private window. True when nothing needed writing or the write
/// took; false when the engine would not take it.
///
/// A renderer that is running keeps the identity it started with: a change reaches the pages
/// that open in renderers started afterwards.
pub(super) fn apply(
    context: &RequestContext,
    previous: Option<&WebPreferences>,
    next: &WebPreferences,
    private: bool,
) -> bool {
    if !crate::sid_engine::supports(crate::sid_engine::FINGERPRINT) || !changed(previous, next) {
        return true;
    }
    let value = identity_value(next, private, run_seed(private), real_cores());
    write_preference(context, IDENTITY, &|preference| {
        preference.set_string(Some(&CefString::from(value.as_str())));
    })
}

/// Whether what `sid.identity` holds may differ from what was written for `previous`. Nothing
/// else in the preferences is part of it, so a change of anything else writes nothing.
fn changed(previous: Option<&WebPreferences>, next: &WebPreferences) -> bool {
    previous.is_none_or(|old| {
        old.fingerprint != next.fingerprint
            || old.fingerprint_seed != next.fingerprint_seed
            || old.time_zone != next.time_zone
    })
}

/// What `sid.identity` holds for a profile's preferences: the empty string when the level is
/// Off. `run_seed` stands in for the profile's seed where it must not or cannot be used: in a
/// private window (`guest`), and for a profile that has none (an archive brought its level and
/// no seed; the setting makes one the next time it is chosen), so that a level that is on always
/// protects something. `cores` is the computer's core count, 0 when it is not known.
fn identity_value(preferences: &WebPreferences, guest: bool, run_seed: &str, cores: u32) -> String {
    let seed = if guest || !valid_seed(&preferences.fingerprint_seed) {
        run_seed
    } else {
        preferences.fingerprint_seed.as_str()
    };
    engine_identity(preferences.fingerprint, seed, &preferences.time_zone, cores)
        .unwrap_or_default()
}

/// A seed made at random once per run, and never saved. Private windows share one (so that the
/// windows of a run look alike to a site, as one private session does) and a profile that has no
/// seed of its own uses the other: the two are never the same, so that the profile's pages and
/// its private windows are not linked.
fn run_seed(guest: bool) -> &'static str {
    static SEEDS: OnceLock<[String; 2]> = OnceLock::new();
    let seeds = SEEDS.get_or_init(|| [fresh_seed(), fresh_seed()]);
    &seeds[usize::from(!guest)]
}

fn fresh_seed() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_err() {
        // The system has no random bits to give, which it does not do. The clock, the process
        // and a counter still make a seed that is not the profile's and not the last run's.
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos() as u64);
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut mixed = nanos ^ (u64::from(std::process::id()) << 32) ^ count;
        // splitmix64's finishing steps.
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bytes = (mixed ^ (mixed >> 31)).to_be_bytes();
    }
    seed_from_bytes(bytes)
}

/// The cores this computer has, as the engine's own `navigator.hardwareConcurrency` counts
/// them; 0 when that cannot be found out.
fn real_cores() -> u32 {
    static CORES: OnceLock<u32> = OnceLock::new();
    *CORES.get_or_init(|| {
        std::thread::available_parallelism()
            .map_or(0, |count| u32::try_from(count.get()).unwrap_or(u32::MAX))
    })
}

#[cfg(test)]
mod tests {
    use browser_core::FingerprintLevel;

    use super::*;

    const SEED: &str = "0123456789abcdef";
    const RUN: &str = "aaaaaaaaaaaaaaaa";

    fn preferences(level: FingerprintLevel, seed: &str, zone: &str) -> WebPreferences {
        WebPreferences {
            fingerprint: level,
            fingerprint_seed: seed.into(),
            time_zone: zone.into(),
            ..WebPreferences::default()
        }
    }

    #[test]
    fn the_two_preferences_are_the_ones_the_engine_reads() {
        assert_eq!(IDENTITY, "sid.identity");
        assert_eq!(LANGUAGE, "sid.lang");
        assert_eq!(REGISTERED, ["sid.identity", "sid.lang"]);
    }

    #[test]
    fn a_profile_that_is_off_is_not_protected_whatever_it_holds() {
        let off = preferences(FingerprintLevel::Off, SEED, "Asia/Seoul");
        for guest in [false, true] {
            assert_eq!(identity_value(&off, guest, RUN, 8), "");
        }
        assert_eq!(
            identity_value(&WebPreferences::default(), false, RUN, 8),
            ""
        );
    }

    #[test]
    fn a_profile_is_protected_with_its_own_seed_level_time_zone_and_cores() {
        for level in [FingerprintLevel::Standard, FingerprintLevel::Strong] {
            let on = preferences(level, SEED, "Asia/Seoul");
            let value = identity_value(&on, false, RUN, 12);
            assert_eq!(
                value,
                engine_identity(level, SEED, "Asia/Seoul", 12).unwrap()
            );
            assert!(!value.is_empty());
        }
        // Another seed is another identity; the same seed is the same one every run.
        let standard = |seed| {
            identity_value(
                &preferences(FingerprintLevel::Standard, seed, ""),
                false,
                RUN,
                8,
            )
        };
        assert_eq!(standard(SEED), standard(SEED));
        assert_ne!(standard(SEED), standard("fedcba9876543210"));
    }

    #[test]
    fn a_private_window_never_uses_the_profiles_seed_and_keeps_its_level() {
        for level in [FingerprintLevel::Standard, FingerprintLevel::Strong] {
            let profile = preferences(level, SEED, "Europe/Paris");
            let private = identity_value(&profile, true, RUN, 8);
            assert_eq!(
                private,
                engine_identity(level, RUN, "Europe/Paris", 8).unwrap()
            );
            assert_ne!(private, identity_value(&profile, false, RUN, 8));
            // Not even a profile whose seed is the run's own is told apart by it.
            let same = preferences(level, RUN, "Europe/Paris");
            assert_eq!(identity_value(&same, true, RUN, 8), private);
        }
        // The profile's seed does not matter in a private window, only the level does.
        let other = preferences(FingerprintLevel::Standard, "fedcba9876543210", "");
        let first = preferences(FingerprintLevel::Standard, SEED, "");
        assert_eq!(
            identity_value(&other, true, RUN, 8),
            identity_value(&first, true, RUN, 8)
        );
    }

    #[test]
    fn a_level_that_is_on_with_no_usable_seed_still_protects_with_the_runs() {
        for bad in ["", "short", "0123456789ABCDEF"] {
            let profile = preferences(FingerprintLevel::Strong, bad, "");
            assert_eq!(
                identity_value(&profile, false, RUN, 8),
                engine_identity(FingerprintLevel::Strong, RUN, "", 8).unwrap(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn the_runs_seeds_are_made_once_valid_and_different() {
        let (guest, profile) = (run_seed(true), run_seed(false));
        assert!(valid_seed(guest) && valid_seed(profile));
        assert_ne!(guest, profile);
        assert_eq!(guest, run_seed(true));
        assert_eq!(profile, run_seed(false));
        assert_ne!(fresh_seed(), fresh_seed());
    }

    #[test]
    fn the_cores_are_counted_once() {
        assert_eq!(real_cores(), real_cores());
    }

    #[test]
    fn only_the_level_the_seed_and_the_time_zone_make_it_write_again() {
        let before = preferences(FingerprintLevel::Standard, SEED, "Asia/Seoul");
        // The first time, always: a stale value from an earlier run is replaced.
        assert!(changed(None, &before));
        assert!(changed(None, &WebPreferences::default()));
        assert!(!changed(Some(&before), &before.clone()));
        assert!(changed(
            Some(&before),
            &preferences(FingerprintLevel::Strong, SEED, "Asia/Seoul")
        ));
        assert!(changed(
            Some(&before),
            &preferences(FingerprintLevel::Off, SEED, "Asia/Seoul")
        ));
        assert!(changed(
            Some(&before),
            &preferences(FingerprintLevel::Standard, "fedcba9876543210", "Asia/Seoul")
        ));
        assert!(changed(
            Some(&before),
            &preferences(FingerprintLevel::Standard, SEED, "")
        ));
        // Nothing else is part of the identity.
        let other = WebPreferences {
            zoom: 150,
            user_agent: "Mozilla/5.0".into(),
            force_dark: true,
            ..before.clone()
        };
        assert!(!changed(Some(&before), &other));
    }
}
