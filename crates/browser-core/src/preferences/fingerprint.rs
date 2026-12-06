//! Fingerprint protection: how far Sid's own engine blurs what a page can measure about this
//! computer (the pixels a canvas draws, WebGL and audio read-backs, the number of cores, the fonts
//! and the screen) so that the measurements do not single the profile out.
//!
//! Only Sid's own build of Chromium does anything with it: the browser process puts the identity
//! built here on every renderer it starts for the profile (`sid.identity`, a preference of the
//! profile's storage), and Blink reads it once. On stock CEF nothing reads it. The setting is not
//! Tor Browser, does not touch the IP address and cannot stop every kind of fingerprinting.
//!
//! The levels, as the engine's side reads them (the contract with the C++ patches):
//!
//! | level    | `level` | canvas, audio | `cores`                     | fonts | voices | `screen_bucket` |
//! |----------|---------|---------------|-----------------------------|-------|--------|-----------------|
//! | Off      | none    | none          | none: no identity at all    |       |        |                 |
//! | Standard | 1       | noise         | the real count, at most 8   | no    | no     | no              |
//! | Strong   | 2       | noise         | 4 if there are 4, else real | yes   | yes    | yes             |
//!
//! `timezone` is the profile's own "time zone pages see" (it may be empty) at both levels, and
//! `cores` 0 means the real count. The seed is 64 random bits, kept in the profile, so the same
//! profile gives the same results every run; it is never shared between profiles (not exported,
//! not synced, not copied by a profile transfer) and private windows do not use it.

use serde::{Deserialize, Serialize};

use super::WebPreferences;

/// How much a profile's pages are kept from measuring this computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FingerprintLevel {
    #[default]
    Off,
    Standard,
    Strong,
}

impl FingerprintLevel {
    /// The choices of the setting: the level, its key and its name.
    pub const OPTIONS: [(Self, &'static str, &'static str); 3] = [
        (Self::Off, "off", "Off"),
        (Self::Standard, "standard", "Standard"),
        (Self::Strong, "strong", "Strong"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(level, _, _)| *level == self)
            .map_or("off", |(_, key, _)| *key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .iter()
            .find(|(_, known, _)| *known == key)
            .map(|(level, _, _)| *level)
    }

    /// Whether the engine is asked to protect the profile's pages at all.
    pub fn is_on(self) -> bool {
        self != Self::Off
    }
}

/// The most cores Standard lets a page count.
const STANDARD_CORES: u32 = 8;
/// The cores Strong tells every page it has, when the computer has that many.
const STRONG_CORES: u32 = 4;

/// What the engine reads from `sid.identity`, once base64 and JSON are taken off. The fields and
/// their order are the contract; the engine ignores a field it does not know and takes a missing
/// one as zero.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineIdentity {
    /// The version of this layout.
    pub v: u32,
    /// 16 lowercase hex digits (a `u64`).
    pub seed: String,
    /// 1 for Standard, 2 for Strong.
    pub level: u8,
    /// An IANA name; empty keeps the computer's.
    pub timezone: String,
    /// What `navigator.hardwareConcurrency` says; 0 keeps the real count.
    pub cores: u32,
    pub canvas: bool,
    pub audio: bool,
    pub fonts: bool,
    pub voices: bool,
    pub screen_bucket: bool,
}

impl EngineIdentity {
    /// The identity of a level for a profile with this seed and time zone, on a computer with
    /// `real_cores` cores (0 when that is not known). None for Off, or for a seed that is not
    /// 16 lowercase hex digits: without one the noise would not be the same from run to run.
    pub fn new(
        level: FingerprintLevel,
        seed: &str,
        time_zone: &str,
        real_cores: u32,
    ) -> Option<Self> {
        if !valid_seed(seed) {
            return None;
        }
        let strong = match level {
            FingerprintLevel::Off => return None,
            FingerprintLevel::Standard => false,
            FingerprintLevel::Strong => true,
        };
        let cores = if !strong {
            real_cores.min(STANDARD_CORES)
        } else if real_cores >= STRONG_CORES {
            STRONG_CORES
        } else {
            real_cores
        };
        Some(Self {
            v: 1,
            seed: seed.to_owned(),
            level: if strong { 2 } else { 1 },
            timezone: time_zone.to_owned(),
            cores,
            canvas: true,
            audio: true,
            fonts: strong,
            voices: strong,
            screen_bucket: strong,
        })
    }
}

/// The value of the engine's `sid.identity` preference for a profile: the identity as JSON, in
/// standard base64 with padding. None for Off or an invalid seed, which the caller writes as the
/// empty string (nothing is protected).
pub fn engine_identity(
    level: FingerprintLevel,
    seed: &str,
    time_zone: &str,
    real_cores: u32,
) -> Option<String> {
    let identity = EngineIdentity::new(level, seed, time_zone, real_cores)?;
    let json = serde_json::to_vec(&identity).ok()?;
    Some(base64(&json))
}

/// Whether `seed` is what the engine reads: 16 lowercase hex digits.
pub fn valid_seed(seed: &str) -> bool {
    seed.len() == 16
        && seed
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// A seed made of 64 random bits.
pub fn seed_from_bytes(bytes: [u8; 8]) -> String {
    format!("{:016x}", u64::from_be_bytes(bytes))
}

impl WebPreferences {
    /// Gives a profile whose level is on a seed of its own when it has none (or has one that is
    /// not 16 lowercase hex digits), made from the 64 random bits `random` gives. A level can
    /// arrive without its seed (a copy of another profile carries the level and never the
    /// seed), and each profile makes its own. False only when a seed was needed and `random`
    /// could not give one; the preferences are then as they were.
    pub fn ensure_fingerprint_seed(&mut self, random: impl FnOnce() -> Option<[u8; 8]>) -> bool {
        if !self.fingerprint.is_on() || valid_seed(&self.fingerprint_seed) {
            return true;
        }
        let Some(bytes) = random() else {
            return false;
        };
        self.fingerprint_seed = seed_from_bytes(bytes);
        true
    }
}

/// RFC 4648 base64 with the standard alphabet and padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk.iter().enumerate().fold(0u32, |group, (index, byte)| {
            group | (u32::from(*byte) << (16 - 8 * index))
        });
        for index in 0..4 {
            // A chunk of n bytes makes n + 1 letters, and padding makes up the four.
            if index <= chunk.len() {
                let sextet = (group >> (18 - 6 * index)) & 0x3f;
                out.push(char::from(ALPHABET[sextet as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: &str = "0123456789abcdef";

    /// What the engine would read back from a `sid.identity` value.
    fn decoded(value: &str) -> serde_json::Value {
        assert!(
            value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(&byte)),
            "standard base64: {value}"
        );
        assert_eq!(value.len() % 4, 0, "padded: {value}");
        let mut bits = 0u32;
        let mut count = 0;
        let mut bytes = Vec::new();
        for letter in value.bytes().take_while(|letter| *letter != b'=') {
            let index = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
                .iter()
                .position(|known| *known == letter)
                .unwrap();
            bits = (bits << 6) | index as u32;
            count += 6;
            if count >= 8 {
                count -= 8;
                bytes.push(((bits >> count) & 0xff) as u8);
            }
        }
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn base64_matches_the_rfc_4648_vectors() {
        for (plain, encoded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes()), encoded, "{plain:?}");
        }
        // Every byte value, so that the whole alphabet and both ends of the range are used.
        let every: Vec<u8> = (0..=255).collect();
        assert_eq!(
            base64(&every[..6]),
            "AAECAwQF",
            "bytes are taken from the high bits"
        );
        assert_eq!(base64(&[0xfb, 0xff, 0xbf]), "+/+/");
        assert_eq!(base64(&[0xff]), "/w==");
        assert_eq!(base64(&every).len(), 344);
    }

    #[test]
    fn the_levels_are_off_standard_and_strong_with_keys() {
        assert_eq!(FingerprintLevel::default(), FingerprintLevel::Off);
        assert!(!FingerprintLevel::Off.is_on());
        assert!(FingerprintLevel::Standard.is_on() && FingerprintLevel::Strong.is_on());
        for (level, key, name) in FingerprintLevel::OPTIONS {
            assert_eq!(level.key(), key);
            assert_eq!(FingerprintLevel::from_key(key), Some(level));
            assert!(!name.is_empty());
            // The stored form is the key.
            assert_eq!(serde_json::to_string(&level).unwrap(), format!("\"{key}\""));
            assert_eq!(
                serde_json::from_str::<FingerprintLevel>(&format!("\"{key}\"")).unwrap(),
                level
            );
        }
        assert_eq!(FingerprintLevel::from_key("Standard"), None);
        assert_eq!(FingerprintLevel::from_key(""), None);
        assert_eq!(FingerprintLevel::from_key("tor"), None);
        assert!(serde_json::from_str::<FingerprintLevel>("\"extreme\"").is_err());
    }

    #[test]
    fn a_seed_is_sixteen_lowercase_hex_digits() {
        assert!(valid_seed(SEED));
        assert!(valid_seed("0000000000000000"));
        assert!(valid_seed("ffffffffffffffff"));
        for bad in [
            "",
            "0123456789abcde",
            "0123456789abcdef0",
            "0123456789ABCDEF",
            "0123456789abcdeg",
            " 123456789abcdef",
            "0x23456789abcdef",
            "０１２３４５６７８９ａｂｃｄｅｆ",
        ] {
            assert!(!valid_seed(bad), "{bad:?}");
        }
        assert_eq!(seed_from_bytes([0; 8]), "0000000000000000");
        assert_eq!(seed_from_bytes([0xff; 8]), "ffffffffffffffff");
        assert_eq!(
            seed_from_bytes([0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]),
            SEED
        );
        assert!(valid_seed(&seed_from_bytes([
            7, 200, 9, 0, 255, 16, 33, 128
        ])));
    }

    #[test]
    fn standard_blurs_canvas_and_audio_and_caps_the_cores_at_eight() {
        for (real, shown) in [(0, 0), (1, 1), (4, 4), (8, 8), (12, 8), (128, 8)] {
            let identity =
                EngineIdentity::new(FingerprintLevel::Standard, SEED, "Europe/Paris", real)
                    .unwrap();
            assert_eq!(
                identity,
                EngineIdentity {
                    v: 1,
                    seed: SEED.into(),
                    level: 1,
                    timezone: "Europe/Paris".into(),
                    cores: shown,
                    canvas: true,
                    audio: true,
                    fonts: false,
                    voices: false,
                    screen_bucket: false,
                },
                "{real} cores"
            );
        }
    }

    #[test]
    fn strong_also_evens_out_fonts_voices_the_screen_and_the_cores() {
        // Four cores when the computer has four or more, else what it has; 0 stays the real count.
        for (real, shown) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 4), (16, 4)] {
            let identity = EngineIdentity::new(FingerprintLevel::Strong, SEED, "", real).unwrap();
            assert_eq!(
                identity,
                EngineIdentity {
                    v: 1,
                    seed: SEED.into(),
                    level: 2,
                    timezone: String::new(),
                    cores: shown,
                    canvas: true,
                    audio: true,
                    fonts: true,
                    voices: true,
                    screen_bucket: true,
                },
                "{real} cores"
            );
        }
    }

    #[test]
    fn off_and_a_bad_seed_give_no_identity_at_all() {
        assert_eq!(engine_identity(FingerprintLevel::Off, SEED, "", 8), None);
        assert_eq!(
            engine_identity(FingerprintLevel::Off, "", "Asia/Seoul", 8),
            None
        );
        for level in [FingerprintLevel::Standard, FingerprintLevel::Strong] {
            for bad in ["", "short", "0123456789ABCDEF", "0123456789abcdef00"] {
                assert_eq!(
                    engine_identity(level, bad, "", 8),
                    None,
                    "{level:?} {bad:?}"
                );
            }
            assert!(engine_identity(level, SEED, "", 8).is_some());
        }
    }

    #[test]
    fn the_json_has_exactly_the_fields_of_the_contract() {
        let value = engine_identity(FingerprintLevel::Strong, SEED, "Asia/Seoul", 10).unwrap();
        let json = decoded(&value);
        let fields = json.as_object().unwrap();
        let mut names: Vec<_> = fields.keys().map(String::as_str).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "audio",
                "canvas",
                "cores",
                "fonts",
                "level",
                "screen_bucket",
                "seed",
                "timezone",
                "v",
                "voices"
            ]
        );
        assert_eq!(json["v"], 1);
        assert_eq!(json["seed"], SEED);
        assert_eq!(json["level"], 2);
        assert_eq!(json["timezone"], "Asia/Seoul");
        assert_eq!(json["cores"], 4);
        for flag in ["canvas", "audio", "fonts", "voices", "screen_bucket"] {
            assert_eq!(json[flag], true, "{flag}");
        }
        // Standard, with no time zone chosen: the same names, other values, no extra fields.
        let json = decoded(&engine_identity(FingerprintLevel::Standard, SEED, "", 12).unwrap());
        assert_eq!(json.as_object().unwrap().len(), 10);
        assert_eq!(json["level"], 1);
        assert_eq!(json["timezone"], "");
        assert_eq!(json["cores"], 8);
        assert_eq!(json["canvas"], true);
        assert_eq!(json["audio"], true);
        for flag in ["fonts", "voices", "screen_bucket"] {
            assert_eq!(json[flag], false, "{flag}");
        }
        // The text itself, which the engine's tests can be given as it is.
        let text = serde_json::to_string(
            &EngineIdentity::new(FingerprintLevel::Standard, SEED, "", 2).unwrap(),
        )
        .unwrap();
        assert_eq!(
            text,
            r#"{"v":1,"seed":"0123456789abcdef","level":1,"timezone":"","cores":2,"canvas":true,"audio":true,"fonts":false,"voices":false,"screen_bucket":false}"#
        );
        assert_eq!(
            engine_identity(FingerprintLevel::Standard, SEED, "", 2).unwrap(),
            base64(text.as_bytes())
        );
    }

    #[test]
    fn a_private_window_keeps_the_level_and_never_the_profiles_seed() {
        let mut profile = crate::Profile::default();
        profile.preferences.web.fingerprint = FingerprintLevel::Strong;
        profile.preferences.web.fingerprint_seed = SEED.into();
        profile.preferences.web.time_zone = "Asia/Seoul".into();
        let private = profile.incognito();
        let web = &private.preferences.web;
        assert_eq!(web.fingerprint, FingerprintLevel::Strong);
        assert_eq!(web.time_zone, "Asia/Seoul");
        assert!(web.fingerprint_seed.is_empty());
        // The profile itself is not touched.
        assert_eq!(profile.preferences.web.fingerprint_seed, SEED);
        // With no seed the identity is none: the engine supplies a seed of its own for the run.
        assert_eq!(
            engine_identity(web.fingerprint, &web.fingerprint_seed, &web.time_zone, 8),
            None
        );
    }

    #[test]
    fn a_profile_that_has_a_level_and_no_seed_makes_its_own_once() {
        let mut web = WebPreferences::default();
        // Off needs none, and asks for none.
        assert!(web.ensure_fingerprint_seed(|| panic!("no seed is needed")));
        assert!(web.fingerprint_seed.is_empty());
        // A level that arrived with no seed.
        web.fingerprint = FingerprintLevel::Standard;
        assert!(web.ensure_fingerprint_seed(|| Some([1, 35, 69, 103, 137, 171, 205, 239])));
        assert_eq!(web.fingerprint_seed, SEED);
        // Once it has one it keeps it, whatever the source would give now.
        assert!(
            web.ensure_fingerprint_seed(|| None),
            "it has one, so a source with no bits does not matter"
        );
        assert!(web.ensure_fingerprint_seed(|| panic!("it has one")));
        assert_eq!(web.fingerprint_seed, SEED);
        // A seed that is no seed is replaced; with no random bits the preferences stay as they were.
        web.fingerprint_seed = "ABC".into();
        assert!(!web.ensure_fingerprint_seed(|| None));
        assert_eq!(web.fingerprint_seed, "ABC");
        assert!(web.ensure_fingerprint_seed(|| Some([0xff; 8])));
        assert_eq!(web.fingerprint_seed, "ffffffffffffffff");
        // Going Off and back does not need a new one.
        web.fingerprint = FingerprintLevel::Off;
        assert!(web.ensure_fingerprint_seed(|| panic!("off needs none")));
        web.fingerprint = FingerprintLevel::Strong;
        assert!(web.ensure_fingerprint_seed(|| panic!("it has one")));
        assert_eq!(web.fingerprint_seed, "ffffffffffffffff");
    }

    #[test]
    fn the_same_profile_gives_the_same_identity_and_another_seed_another() {
        let one = engine_identity(FingerprintLevel::Standard, SEED, "", 8);
        assert_eq!(
            one,
            engine_identity(FingerprintLevel::Standard, SEED, "", 8)
        );
        assert_ne!(
            one,
            engine_identity(FingerprintLevel::Standard, "fedcba9876543210", "", 8)
        );
        assert_ne!(
            one,
            engine_identity(FingerprintLevel::Standard, SEED, "UTC", 8)
        );
        assert_ne!(one, engine_identity(FingerprintLevel::Strong, SEED, "", 8));
    }
}
