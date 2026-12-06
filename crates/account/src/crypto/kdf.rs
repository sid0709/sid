//! Password to master key: `Argon2id(NFKC(password), SHA-256("sid.v1:" || email), m, t, p)` (protocol 3.1).

use argon2::{Algorithm, Argon2, Params, Version};
use icu_normalizer::ComposingNormalizerBorrowed;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// The smallest memory cost (KiB) accepted: OWASP's minimum for Argon2id.
pub const MEMORY_MIN: u32 = 19_456;
/// The largest memory cost (KiB) accepted: 1 GiB. A hostile server must not be able to ask a phone for more.
pub const MEMORY_MAX: u32 = 1_048_576;
/// Time cost bounds.
pub const TIME_MIN: u32 = 2;
pub const TIME_MAX: u32 = 12;
/// Lane bounds.
pub const LANES_MIN: u32 = 1;
pub const LANES_MAX: u32 = 4;

/// The Argon2 parameters of an account, as the server keeps and sends them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    /// Always `"argon2id"`.
    pub alg: String,
    /// Memory in KiB.
    pub m: u32,
    /// Iterations.
    pub t: u32,
    /// Lanes.
    pub p: u32,
}

impl KdfParams {
    /// What a new account uses: 64 MiB, 3 passes, 1 lane.
    pub fn standard() -> Self {
        Self {
            alg: "argon2id".into(),
            m: 65_536,
            t: 3,
            p: 1,
        }
    }

    /// Refuses parameters outside the range the protocol allows.
    pub fn validate(&self) -> Result<()> {
        if self.alg != "argon2id" {
            return Err(Error::Invalid("unknown key derivation"));
        }
        if !(MEMORY_MIN..=MEMORY_MAX).contains(&self.m)
            || !(TIME_MIN..=TIME_MAX).contains(&self.t)
            || !(LANES_MIN..=LANES_MAX).contains(&self.p)
        {
            return Err(Error::Invalid("key derivation parameters out of range"));
        }
        Ok(())
    }
}

/// An email as the protocol writes it: trimmed and lower-cased.
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// The Argon2 salt of an account: `SHA-256("sid.v1:" || normalized email)`.
pub fn email_salt(email: &str) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"sid.v1:");
    hash.update(normalize_email(email).as_bytes());
    hash.finalize().into()
}

/// The master key of a password. Takes a second or so on a phone: call it off the interface's thread.
pub fn derive_master(
    password: &str,
    email: &str,
    params: &KdfParams,
) -> Result<Zeroizing<[u8; 32]>> {
    params.validate()?;
    if password.is_empty() {
        return Err(Error::Invalid("empty password"));
    }
    let normalized: Zeroizing<String> = Zeroizing::new(
        ComposingNormalizerBorrowed::new_nfkc()
            .normalize(password)
            .into_owned(),
    );
    argon2id(
        normalized.as_bytes(),
        &email_salt(email),
        params.m,
        params.t,
        params.p,
    )
}

/// Argon2id version 0x13 with a 32-byte output. No range checks: [`derive_master`] makes them.
pub(crate) fn argon2id(
    password: &[u8],
    salt: &[u8],
    m: u32,
    t: u32,
    p: u32,
) -> Result<Zeroizing<[u8; 32]>> {
    let params = Params::new(m, t, p, Some(32)).map_err(|_| Error::Crypto("Argon2 parameters"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(password, salt, &mut *out)
        .map_err(|_| Error::Crypto("Argon2 failed"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_matches_the_reference_implementations_vector() {
        // phc-winner-argon2 test suite: argon2id, version 0x13, t = 2, m = 2^16 KiB, p = 1.
        let out = argon2id(b"password", b"somesalt", 65_536, 2, 1).unwrap();
        assert_eq!(
            hex(&*out),
            "09316115d5cf24ed5a15a31a3ba326e5cf32edc24702987c02b6566f61913cf7"
        );
    }

    #[test]
    fn the_salt_is_sha256_of_the_domain_and_the_lowercase_email() {
        // sha256("sid.v1:user@example.com"), computed with Python's hashlib.
        assert_eq!(
            hex(&email_salt("user@example.com")),
            "f0518ddcc9fefb7730e568496387b40a1726429453a89387bddd05770b69d21d"
        );
        assert_eq!(
            email_salt("  User@Example.COM "),
            email_salt("user@example.com")
        );
        assert_ne!(
            email_salt("user@example.org"),
            email_salt("user@example.com")
        );
    }

    #[test]
    fn parameters_are_checked_in_both_directions() {
        assert!(KdfParams::standard().validate().is_ok());
        let weak = KdfParams {
            m: MEMORY_MIN - 1,
            ..KdfParams::standard()
        };
        assert!(weak.validate().is_err());
        let heavy = KdfParams {
            m: MEMORY_MAX + 1,
            ..KdfParams::standard()
        };
        assert!(heavy.validate().is_err());
        for bad in [
            KdfParams {
                t: 1,
                ..KdfParams::standard()
            },
            KdfParams {
                t: 13,
                ..KdfParams::standard()
            },
            KdfParams {
                p: 0,
                ..KdfParams::standard()
            },
            KdfParams {
                p: 5,
                ..KdfParams::standard()
            },
            KdfParams {
                alg: "argon2i".into(),
                ..KdfParams::standard()
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
        assert!(derive_master("pw", "a@b.c", &weak).is_err());
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn composed_and_decomposed_hangul_make_the_same_master() {
        // "한국어" typed as syllables (NFC) and as conjoining jamo (NFD), as macOS and Windows keyboards differ.
        let composed = "\u{d55c}\u{ad6d}\u{c5b4}";
        let decomposed = "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}\u{110b}\u{1165}";
        assert_ne!(composed, decomposed);
        let fast = KdfParams {
            alg: "argon2id".into(),
            m: MEMORY_MIN,
            t: TIME_MIN,
            p: 1,
        };
        let a = derive_master(composed, "kim@example.com", &fast).unwrap();
        let b = derive_master(decomposed, "kim@example.com", &fast).unwrap();
        assert_eq!(*a, *b);
        let c = derive_master("another", "kim@example.com", &fast).unwrap();
        assert_ne!(*a, *c);
    }
}
