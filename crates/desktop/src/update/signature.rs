//! Who made a release. `SHA256SUMS` is downloaded from the same release as the archive, so it
//! only shows that the download arrived whole. A release is also signed: `SHA256SUMS.sig` holds
//! the Ed25519 signature of the exact bytes of `SHA256SUMS`, as 64 raw bytes (not text). The
//! matching public key, 32 raw bytes in base64, is built into the app when it is made
//! (`SID_UPDATE_PUBLIC_KEY`); the private key stays with whoever publishes releases
//! (`packaging/sign_release.py`, `docs/release.md`).
//!
//! A build that has the key refuses every update the key did not sign. A build without it, such
//! as a development build, keeps checking digests only, and Settings > About says so.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};

/// The release asset that holds the signature of `SHA256SUMS`.
pub(super) const SIGNATURE_ASSET: &str = "SHA256SUMS.sig";
/// A signature file is read up to this size. A real one is 64 bytes.
pub(super) const MAX_SIGNATURE_BYTES: u64 = 4096;
const SIGNATURE_BYTES: usize = 64;
const KEY_BYTES: usize = 32;

// A key that is the wrong size would make this build refuse every update, which no one could
// install over: better that the build stops. (Whether it is the right key is for
// `packaging/sign_release.py sign`, which compares it with the key that signs.)
const _: () = {
    if let Some(key) = option_env!("SID_UPDATE_PUBLIC_KEY") {
        assert!(
            key.is_empty() || key.len() == 44,
            "SID_UPDATE_PUBLIC_KEY must be the 44 characters of base64 that `sign_release.py keygen` prints"
        );
    }
};

/// The release public key this build was made with, if it was given one. An empty value, such
/// as an unset CI variable passed along, counts as none.
pub(super) fn embedded_key() -> Option<&'static str> {
    clean(option_env!("SID_UPDATE_PUBLIC_KEY"))
}

fn clean(value: Option<&'static str>) -> Option<&'static str> {
    value.map(str::trim).filter(|key| !key.is_empty())
}

/// What was done with a release's signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trust {
    /// The release key signed these checksums.
    Signed,
    /// This build has no key, so nothing was checked.
    Unchecked,
}

/// Why a release was not accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// This build's own key cannot be read, so no release can be checked against it.
    Key,
    /// The release has no signature file.
    Unsigned,
    /// The signature file is not 64 bytes.
    Malformed,
    /// A well-formed signature that the release key did not make for these checksums.
    Mismatch,
}

impl Refusal {
    pub(super) fn message(self) -> &'static str {
        match self {
            Self::Key => {
                "This build of Sid has an unreadable update key, so it refuses every update. Download the release from the releases page instead."
            }
            Self::Unsigned => {
                "Sid did not install this update: the release has no signature (SHA256SUMS.sig), so it cannot be traced to Sid’s release key."
            }
            Self::Malformed => {
                "Sid did not install this update: the release’s signature file is damaged. It is not a 64-byte Ed25519 signature."
            }
            Self::Mismatch => {
                "Sid did not install this update: its signature does not match Sid’s release key, so it may not come from the Sid release process."
            }
        }
    }
}

/// Checks `manifest`, the exact bytes of `SHA256SUMS`, against the release's signature. With no
/// key there is nothing to check against, and the release is taken as before.
pub(super) fn check(
    key: Option<&str>,
    manifest: &[u8],
    signature: Option<&[u8]>,
) -> Result<Trust, Refusal> {
    let Some(key) = key else {
        return Ok(Trust::Unchecked);
    };
    let key = STANDARD
        .decode(key.trim())
        .ok()
        .filter(|bytes| bytes.len() == KEY_BYTES)
        .ok_or(Refusal::Key)?;
    let signature = signature.ok_or(Refusal::Unsigned)?;
    if signature.len() != SIGNATURE_BYTES {
        return Err(Refusal::Malformed);
    }
    UnparsedPublicKey::new(&ED25519, &key)
        .verify(manifest, signature)
        .map_err(|_| Refusal::Mismatch)?;
    Ok(Trust::Signed)
}

#[cfg(test)]
mod tests {
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair as _},
    };

    use super::*;

    const MANIFEST: &[u8] =
        b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  SID-macos-arm64.zip\n";

    /// A new key pair: the base64 public key a build would embed, and a signer.
    fn pair() -> (String, Ed25519KeyPair) {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("a key pair");
        let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).expect("a readable key pair");
        (STANDARD.encode(pair.public_key().as_ref()), pair)
    }

    #[test]
    fn a_good_signature_is_accepted() {
        let (key, pair) = pair();
        let signature = pair.sign(MANIFEST);
        assert_eq!(
            check(Some(&key), MANIFEST, Some(signature.as_ref())),
            Ok(Trust::Signed)
        );
    }

    #[test]
    fn a_changed_manifest_is_refused() {
        let (key, pair) = pair();
        let signature = pair.sign(MANIFEST);
        let swapped = MANIFEST.to_ascii_uppercase();
        assert_eq!(
            check(Some(&key), &swapped, Some(signature.as_ref())),
            Err(Refusal::Mismatch)
        );
        let mut longer = MANIFEST.to_vec();
        longer.extend_from_slice(b"0000  SID-evil.zip\n");
        assert_eq!(
            check(Some(&key), &longer, Some(signature.as_ref())),
            Err(Refusal::Mismatch)
        );
    }

    #[test]
    fn another_keys_signature_is_refused() {
        let (key, _) = pair();
        let (_, stranger) = pair();
        let signature = stranger.sign(MANIFEST);
        assert_eq!(
            check(Some(&key), MANIFEST, Some(signature.as_ref())),
            Err(Refusal::Mismatch)
        );
    }

    #[test]
    fn a_damaged_signature_is_refused() {
        let (key, pair) = pair();
        let mut bytes = pair.sign(MANIFEST).as_ref().to_vec();
        bytes[10] ^= 1;
        assert_eq!(
            check(Some(&key), MANIFEST, Some(&bytes)),
            Err(Refusal::Mismatch)
        );
    }

    #[test]
    fn a_release_with_no_signature_is_refused_when_a_key_is_built_in() {
        let (key, _) = pair();
        assert_eq!(check(Some(&key), MANIFEST, None), Err(Refusal::Unsigned));
    }

    #[test]
    fn a_signature_of_the_wrong_length_is_refused() {
        let (key, pair) = pair();
        let good = pair.sign(MANIFEST).as_ref().to_vec();
        for bad in [
            Vec::new(),
            good[..63].to_vec(),
            [good.clone(), vec![0]].concat(),
            STANDARD.encode(&good).into_bytes(),
        ] {
            assert_eq!(
                check(Some(&key), MANIFEST, Some(&bad)),
                Err(Refusal::Malformed),
                "{} bytes",
                bad.len()
            );
        }
    }

    #[test]
    fn a_key_that_cannot_be_read_refuses_every_release() {
        let (_, pair) = pair();
        let signature = pair.sign(MANIFEST);
        let short = STANDARD.encode([7u8; 31]);
        let long = STANDARD.encode([7u8; 33]);
        for key in [
            "not base64!!",
            "AAAA=AAAA",
            "",
            "   ",
            short.as_str(),
            long.as_str(),
        ] {
            assert_eq!(
                check(Some(key), MANIFEST, Some(signature.as_ref())),
                Err(Refusal::Key),
                "{key:?}"
            );
        }
    }

    #[test]
    fn whitespace_around_the_key_is_ignored() {
        let (key, pair) = pair();
        let signature = pair.sign(MANIFEST);
        assert_eq!(
            check(
                Some(&format!(" {key}\n")),
                MANIFEST,
                Some(signature.as_ref())
            ),
            Ok(Trust::Signed)
        );
    }

    #[test]
    fn a_build_without_a_key_checks_nothing() {
        let (_, pair) = pair();
        let signature = pair.sign(b"something else");
        assert_eq!(check(None, MANIFEST, None), Ok(Trust::Unchecked));
        assert_eq!(
            check(None, MANIFEST, Some(signature.as_ref())),
            Ok(Trust::Unchecked)
        );
    }

    #[test]
    fn an_empty_build_variable_is_no_key() {
        assert_eq!(clean(None), None);
        assert_eq!(clean(Some("")), None);
        assert_eq!(clean(Some(" \n")), None);
        assert_eq!(clean(Some(" abc\n")), Some("abc"));
    }

    #[test]
    fn every_refusal_says_what_happened() {
        let messages: Vec<_> = [
            Refusal::Key,
            Refusal::Unsigned,
            Refusal::Malformed,
            Refusal::Mismatch,
        ]
        .map(Refusal::message)
        .into();
        for (index, message) in messages.iter().enumerate() {
            assert!(message.len() > 40, "{message}");
            assert!(
                messages
                    .iter()
                    .skip(index + 1)
                    .all(|other| other != message),
                "{message}"
            );
        }
    }

    /// What `packaging/sign_release.py sign` made (OpenSSL 3, `pkeyutl -sign -rawin`) over exactly
    /// this text, with a key made for this fixture alone and thrown away. It signs nothing real.
    /// The verifier here must accept what the release script writes.
    const SCRIPT_KEY: &str = "N3/kITqSBwErBRwC6bA7zLd4ehpUgn/t3wMlywS7A/w=";
    const SCRIPT_MANIFEST: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  SID-macos-arm64.zip\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  SID-linux-x86_64.tar.gz\n";
    const SCRIPT_SIGNATURE: &str =
        "DKrxqlMfPqY+NHw7oXUEORzHbOoOPQPYudHvQIFH2jaSyDKZhvXDLxWN5Y3UzyGTDtzVXrpmDyem88tY9wwyCQ==";

    #[test]
    fn a_signature_made_by_the_release_script_is_accepted() {
        let signature = STANDARD.decode(SCRIPT_SIGNATURE).unwrap();
        assert_eq!(signature.len(), SIGNATURE_BYTES);
        assert_eq!(
            check(
                Some(SCRIPT_KEY),
                SCRIPT_MANIFEST.as_bytes(),
                Some(&signature)
            ),
            Ok(Trust::Signed)
        );
        // One changed digit of the checksums is enough to refuse them.
        let changed = SCRIPT_MANIFEST.replacen("ba78", "ba79", 1);
        assert_eq!(
            check(Some(SCRIPT_KEY), changed.as_bytes(), Some(&signature)),
            Err(Refusal::Mismatch)
        );
    }
}
