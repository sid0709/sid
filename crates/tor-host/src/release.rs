//! The official Tor Expert Bundle: where it is, which file is ours, and the check of a download.
//!
//! The check has two steps and a download is installed only if both pass: the file's SHA-256 is the
//! one in `sha256sums-signed-build.txt`, and that file carries a signature of the Tor Browser
//! Developers key, whose fingerprint is pinned below. The key itself is fetched when it is needed
//! and trusted for its fingerprint alone (`openpgp`).
//!
//! The pinned fingerprint was read from the Tor Project's own page on verifying signatures
//! (support.torproject.org/tbb/how-to-verify-signature/, which names the key as
//! `0xEF6E286DDA85EA2A4BA7DE684E2C6E8793298290`) and checked against its release announcements, on
//! 2026-12-06. The base address, the key's address and the version are data, so that a move of the
//! files is mended without a new Sid; the fingerprint is code.

use std::fmt;

use crate::openpgp;

/// The Tor Browser Developers signing key: Tor's releases are signed with its subkeys.
pub const SIGNING_FINGERPRINT: &str = "EF6E286DDA85EA2A4BA7DE684E2C6E8793298290";
/// Where the releases are. Each version is a folder of it.
pub const BASE_URL: &str = "https://dist.torproject.org/torbrowser";
/// Where the public key is, by its fingerprint (a key server that serves a key by it).
pub const KEY_URL: &str =
    "https://keys.openpgp.org/vks/v1/by-fingerprint/EF6E286DDA85EA2A4BA7DE684E2C6E8793298290";
/// The list of the hashes of a release's files, which a signature covers.
pub const SUMS_FILE: &str = "sha256sums-signed-build.txt";
/// The most a download may be: bundles are about 20 to 35 MB.
pub const MAX_BUNDLE_BYTES: usize = 120 * 1024 * 1024;

/// An operating system and a processor, as the bundle's names have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub os: &'static str,
    pub arch: &'static str,
}

impl Target {
    /// The bundle for this computer, when there is one.
    pub fn current() -> Option<Self> {
        let os = if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "linux") {
            "linux"
        } else {
            return None;
        };
        let arch = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else if cfg!(target_arch = "x86_64") {
            "x86_64"
        } else if cfg!(all(windows, target_arch = "x86")) {
            "i686"
        } else {
            return None;
        };
        // The Tor Project builds no Windows or macOS bundle for other pairs, and no 32 bit Linux.
        let built = matches!(
            (os, arch),
            ("macos", "aarch64" | "x86_64")
                | ("linux", "aarch64" | "x86_64")
                | ("windows", "x86_64" | "i686")
        );
        built.then_some(Self { os, arch })
    }
}

/// A version of Tor Browser's releases, as numbers.
pub fn parse_version(text: &str) -> Option<Vec<u32>> {
    let numbers: Option<Vec<u32>> = text.split('.').map(|part| part.parse().ok()).collect();
    numbers.filter(|numbers| (2..=4).contains(&numbers.len()))
}

/// The newest stable version a folder listing names: the links of folders made of numbers and dots
/// (`16.0.3/`), not alphas (`17.0a1/`) nor other folders.
pub fn latest_stable(listing: &str) -> Option<String> {
    let mut best: Option<(Vec<u32>, String)> = None;
    for part in listing.split("href=\"").skip(1) {
        let Some(name) = part
            .split('"')
            .next()
            .and_then(|link| link.strip_suffix('/'))
        else {
            continue;
        };
        let Some(numbers) = parse_version(name) else {
            continue;
        };
        if best.as_ref().is_none_or(|(known, _)| numbers > *known) {
            best = Some((numbers, name.to_owned()));
        }
    }
    best.map(|(_, name)| name)
}

/// The name of the bundle's file.
pub fn bundle_name(version: &str, target: Target) -> String {
    format!(
        "tor-expert-bundle-{}-{}-{version}.tar.gz",
        target.os, target.arch
    )
}

/// The addresses of what a download needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Urls {
    pub bundle: String,
    pub name: String,
    pub sums: String,
    pub sums_signature: String,
}

/// The addresses for a version under `base`. None for a version that is not made of numbers.
pub fn urls(base: &str, version: &str, target: Target) -> Option<Urls> {
    parse_version(version)?;
    let base = base.trim_end_matches('/');
    let name = bundle_name(version, target);
    Some(Urls {
        bundle: format!("{base}/{version}/{name}"),
        sums: format!("{base}/{version}/{SUMS_FILE}"),
        sums_signature: format!("{base}/{version}/{SUMS_FILE}.asc"),
        name,
    })
}

/// The SHA-256 a sums file gives a file: lines of `<64 hex digits>  <name>` (`*` before the name
/// marks a binary file).
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        let valid = hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
        (valid && file == name).then(|| hash.to_ascii_lowercase())
    })
}

/// Why a download was not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckError {
    /// The list of hashes is not signed by the key Sid trusts.
    Signature(openpgp::Error),
    /// The list does not name this file.
    NotListed,
    /// The file is not the one the list describes.
    HashMismatch,
    /// The file is larger than any bundle is.
    TooLarge,
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Signature(error) => {
                write!(formatter, "the list of hashes is not signed: {error}")
            }
            Self::NotListed => formatter.write_str("the list of hashes does not name the file"),
            Self::HashMismatch => formatter.write_str("the file is not the one that was signed"),
            Self::TooLarge => formatter.write_str("the file is larger than a bundle is"),
        }
    }
}

impl std::error::Error for CheckError {}

/// Checks a download: the list of hashes is signed by the pinned key, and the file's hash is in it.
/// `now` is seconds since 1970.
pub fn check(
    sums: &str,
    sums_signature: &str,
    key: &str,
    name: &str,
    bundle: &[u8],
    now: u64,
) -> Result<(), CheckError> {
    check_with(
        sums,
        sums_signature,
        key,
        name,
        bundle,
        SIGNING_FINGERPRINT,
        now,
    )
}

/// The same with the fingerprint given, for the tests, whose keys are their own.
pub fn check_with(
    sums: &str,
    sums_signature: &str,
    key: &str,
    name: &str,
    bundle: &[u8],
    pinned: &str,
    now: u64,
) -> Result<(), CheckError> {
    if bundle.len() > MAX_BUNDLE_BYTES {
        return Err(CheckError::TooLarge);
    }
    openpgp::verify_detached(key, sums_signature, sums.as_bytes(), pinned, now)
        .map_err(CheckError::Signature)?;
    let expected = expected_hash(sums, name).ok_or(CheckError::NotListed)?;
    if openpgp::sha256_hex(bundle) == expected {
        Ok(())
    } else {
        Err(CheckError::HashMismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = r#"<a href="../">../</a> <a href="16.0.3/">16.0.3/</a> <a href="17.0a1/">17.0a1/</a>
        <a href="noscript/">noscript/</a> <a href="15.0.9/">15.0.9/</a> <a href="16.0.10/">16.0.10/</a>
        <a href="tor-browser-linux.tar.xz">file</a>"#;

    #[test]
    fn the_newest_stable_version_is_the_highest_number_and_never_an_alpha() {
        assert_eq!(latest_stable(LISTING), Some("16.0.10".into()));
        assert_eq!(latest_stable(r#"<a href="17.0a1/">x</a>"#), None);
        assert_eq!(latest_stable(""), None);
        assert_eq!(parse_version("16.0.3"), Some(vec![16, 0, 3]));
        assert_eq!(parse_version("16"), None);
        assert_eq!(parse_version("../"), None);
        assert_eq!(parse_version("16.0.3/../../x"), None);
    }

    #[test]
    fn the_addresses_follow_the_names_the_tor_project_uses() {
        let target = Target {
            os: "linux",
            arch: "x86_64",
        };
        let urls = urls(BASE_URL, "16.0.3", target).unwrap();
        assert_eq!(
            urls.bundle,
            "https://dist.torproject.org/torbrowser/16.0.3/tor-expert-bundle-linux-x86_64-16.0.3.tar.gz"
        );
        assert_eq!(urls.name, "tor-expert-bundle-linux-x86_64-16.0.3.tar.gz");
        assert_eq!(
            urls.sums,
            "https://dist.torproject.org/torbrowser/16.0.3/sha256sums-signed-build.txt"
        );
        assert_eq!(urls.sums_signature, format!("{}.asc", urls.sums));
        assert!(super::urls(BASE_URL, "../evil", target).is_none());
        assert!(
            super::urls("https://mirror.example/tor/", "16.0.3", target)
                .unwrap()
                .bundle
                .starts_with("https://mirror.example/tor/16.0.3/")
        );
    }

    #[test]
    fn a_hash_is_found_by_the_files_whole_name() {
        let sums = "\
874818cf583e50f10d5bed76e12c973a886a046b4f967520313c7f9510cd4e12  geckodriver-linux-x86_64-16.0.3.tar.xz\n\
a3fae0d3c263b81ba09e3446bd2af92bc9f8f6edf5bd8f16ab666c6140dc29f7  tor-expert-bundle-linux-x86_64-16.0.3.tar.gz\n\
0AFC78AE11288EDD5E5CBB6F3CA45EDE0505F275AABD95CCCCD620630EE59E28 *tor-expert-bundle-macos-aarch64-16.0.3.tar.gz\n";
        assert_eq!(
            expected_hash(sums, "tor-expert-bundle-linux-x86_64-16.0.3.tar.gz").as_deref(),
            Some("a3fae0d3c263b81ba09e3446bd2af92bc9f8f6edf5bd8f16ab666c6140dc29f7")
        );
        assert_eq!(
            expected_hash(sums, "tor-expert-bundle-macos-aarch64-16.0.3.tar.gz").as_deref(),
            Some("0afc78ae11288edd5e5cbb6f3ca45ede0505f275aabd95ccccd620630ee59e28")
        );
        assert_eq!(expected_hash(sums, "tor-expert-bundle-linux-x86_64"), None);
        assert_eq!(expected_hash(sums, "x.tar.gz"), None);
        assert_eq!(expected_hash("short  tor.tar.gz", "tor.tar.gz"), None);
    }

    #[test]
    fn the_pinned_fingerprint_is_the_one_the_tor_project_names() {
        assert_eq!(SIGNING_FINGERPRINT.len(), 40);
        assert_eq!(
            openpgp::normalize_fingerprint("EF6E 286D DA85 EA2A 4BA7 DE68 4E2C 6E87 9329 8290"),
            SIGNING_FINGERPRINT
        );
        assert!(KEY_URL.ends_with(SIGNING_FINGERPRINT));
        assert!(BASE_URL.starts_with("https://dist.torproject.org/"));
    }

    // The fixtures are throwaway keys made with GnuPG (see `openpgp`'s tests): a list of hashes
    // that names `data.bin` as the bundle, and its signature.
    const KEY: &str = include_str!("../tests/fixtures/key.asc");
    const OTHER: &str = include_str!("../tests/fixtures/other.asc");
    const SUMS: &str = include_str!("../tests/fixtures/sums.txt");
    const SUMS_SIGNATURE: &str = include_str!("../tests/fixtures/sums.txt.asc");
    const BUNDLE: &[u8] = include_bytes!("../tests/fixtures/data.bin");
    const FINGERPRINT: &str = include_str!("../tests/fixtures/fingerprint.txt");
    const NAME: &str = "tor-expert-bundle-test.tar.gz";
    /// 2024-01-01 14:00 UTC.
    const SOON: u64 = 1_704_117_600;

    fn verdict(sums: &str, name: &str, bundle: &[u8]) -> Result<(), CheckError> {
        check_with(
            sums,
            SUMS_SIGNATURE,
            KEY,
            name,
            bundle,
            FINGERPRINT.trim(),
            SOON,
        )
    }

    #[test]
    fn a_download_that_is_the_signed_listed_file_is_accepted() {
        assert_eq!(verdict(SUMS, NAME, BUNDLE), Ok(()));
    }

    #[test]
    fn a_download_that_differs_in_a_byte_is_refused() {
        let mut changed = BUNDLE.to_vec();
        changed[3] ^= 0x20;
        assert_eq!(verdict(SUMS, NAME, &changed), Err(CheckError::HashMismatch));
        assert_eq!(verdict(SUMS, NAME, &[]), Err(CheckError::HashMismatch));
    }

    #[test]
    fn a_list_that_was_changed_after_it_was_signed_is_refused() {
        // The attacker swaps the hash of the bundle for the hash of a file they made.
        let forged = SUMS.replace(
            &openpgp::sha256_hex(BUNDLE),
            &openpgp::sha256_hex(b"a bundle of the attacker's"),
        );
        assert_ne!(forged, SUMS);
        let error = verdict(&forged, NAME, b"a bundle of the attacker's").unwrap_err();
        assert_eq!(error, CheckError::Signature(openpgp::Error::BadSignature));
    }

    #[test]
    fn a_file_the_list_does_not_name_is_refused() {
        assert_eq!(
            verdict(SUMS, "tor-expert-bundle-other.tar.gz", BUNDLE),
            Err(CheckError::NotListed)
        );
    }

    #[test]
    fn a_list_signed_by_another_key_is_refused_even_if_it_is_that_keys_own() {
        let error = check_with(
            SUMS,
            SUMS_SIGNATURE,
            OTHER,
            NAME,
            BUNDLE,
            FINGERPRINT.trim(),
            SOON,
        )
        .unwrap_err();
        assert!(
            matches!(error, CheckError::Signature(openpgp::Error::WrongKey(_))),
            "{error}"
        );
        // And the real pinned fingerprint is not the test key's.
        let error = check(SUMS, SUMS_SIGNATURE, KEY, NAME, BUNDLE, SOON).unwrap_err();
        assert!(
            matches!(error, CheckError::Signature(openpgp::Error::WrongKey(_))),
            "{error}"
        );
    }

    #[test]
    fn a_download_larger_than_any_bundle_is_not_looked_at() {
        let huge = vec![0u8; MAX_BUNDLE_BYTES + 1];
        assert_eq!(verdict(SUMS, NAME, &huge), Err(CheckError::TooLarge));
    }

    #[test]
    fn this_computer_has_a_bundle_or_none() {
        if let Some(target) = Target::current() {
            assert!(["macos", "linux", "windows"].contains(&target.os));
            assert!(bundle_name("16.0.3", target).contains(target.arch));
        }
    }
}
