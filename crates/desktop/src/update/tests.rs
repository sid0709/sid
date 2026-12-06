use super::*;

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn names_the_archive_for_each_platform() {
    assert_eq!(
        archive_name("macos", "aarch64").as_deref(),
        Some("SID-macos-arm64.zip")
    );
    assert_eq!(
        archive_name("windows", "x86_64").as_deref(),
        Some("SID-windows-x86_64.zip")
    );
    assert_eq!(
        archive_name("linux", "x86_64").as_deref(),
        Some("SID-linux-x86_64.tar.gz")
    );
    assert_eq!(archive_name("freebsd", "x86_64"), None);
}

#[test]
fn reads_checksums_in_text_and_binary_modes() {
    let sums =
        format!("{ABC_SHA256}  SID-linux-x86_64.tar.gz\n{ABC_SHA256} *SID-windows-x86_64.zip\n");
    assert_eq!(
        checksum_for(&sums, "SID-windows-x86_64.zip").unwrap(),
        ABC_SHA256
    );
    assert!(checksum_for(&sums, "SID-macos-arm64.zip").is_err());
}

#[test]
fn hashes_the_archive_bytes() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let path = folder.path().join("abc");
    fs::write(&path, b"abc").expect("write fixture");
    assert_eq!(sha256_file(&path).unwrap(), ABC_SHA256);
}

#[test]
fn only_takes_assets_from_this_repository() {
    let release = serde_json::json!({ "assets": [
        { "name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS" },
        { "name": "SHA256SUMS", "browser_download_url":
            "https://github.com/sid0709/sid/releases/download/v9.0.0/SHA256SUMS" },
    ]});
    let found = asset(&release, "SHA256SUMS").expect("release asset");
    assert!(found.url.starts_with(DOWNLOAD_PREFIX));
    let foreign = serde_json::json!({ "assets": [
        { "name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS" },
    ]});
    assert!(asset(&foreign, "SHA256SUMS").is_none());
}

mod release_trust {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair as _},
    };

    use super::*;

    fn sums() -> String {
        format!("{ABC_SHA256}  SID-macos-arm64.zip\n")
    }

    /// A release key pair: the base64 public key a build would embed, and its signer.
    fn release_key() -> (String, Ed25519KeyPair) {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("a key pair");
        let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).expect("a readable key pair");
        (STANDARD.encode(pair.public_key().as_ref()), pair)
    }

    #[test]
    fn a_signed_release_is_believed() {
        let (key, pair) = release_key();
        let signature = pair.sign(sums().as_bytes());
        let text = believe(sums().into_bytes(), Some(signature.as_ref()), Some(&key)).unwrap();
        assert_eq!(
            checksum_for(&text, "SID-macos-arm64.zip").unwrap(),
            ABC_SHA256
        );
    }

    /// The archive and its checksums come from one place, so whoever can replace one can replace
    /// the other: only the signature tells them apart from the real ones.
    #[test]
    fn checksums_swapped_after_signing_are_refused() {
        let (key, pair) = release_key();
        let signature = pair.sign(sums().as_bytes());
        let forged = format!("{}  SID-macos-arm64.zip\n", "0".repeat(64));
        let error = believe(forged.into_bytes(), Some(signature.as_ref()), Some(&key))
            .expect_err("forged checksums");
        assert!(error.contains("does not match"), "{error}");
    }

    #[test]
    fn a_release_without_a_signature_is_refused_when_the_build_has_a_key() {
        let (key, _) = release_key();
        let error = believe(sums().into_bytes(), None, Some(&key)).expect_err("no signature");
        assert!(error.contains("no signature"), "{error}");
    }

    #[test]
    fn a_damaged_signature_file_is_refused_with_a_reason() {
        let (key, _) = release_key();
        let error = believe(sums().into_bytes(), Some(b"short"), Some(&key))
            .expect_err("a damaged signature");
        assert!(error.contains("damaged"), "{error}");
    }

    #[test]
    fn a_build_without_a_key_takes_the_checksums_as_before() {
        assert_eq!(believe(sums().into_bytes(), None, None).unwrap(), sums());
    }

    #[test]
    fn checksums_that_are_not_text_are_refused_even_when_signed() {
        let (key, pair) = release_key();
        let bytes = vec![0xff, 0xfe, b'\n'];
        let signature = pair.sign(&bytes);
        assert!(believe(bytes, Some(signature.as_ref()), Some(&key)).is_err());
    }

    #[test]
    fn the_signature_is_one_of_the_releases_own_assets() {
        let release = serde_json::json!({ "assets": [
            { "name": "SHA256SUMS.sig", "browser_download_url": "https://example.com/SHA256SUMS.sig" },
        ]});
        assert!(asset(&release, signature::SIGNATURE_ASSET).is_none());
        let release = serde_json::json!({ "assets": [
            { "name": "SHA256SUMS.sig", "browser_download_url":
                "https://github.com/sid0709/sid/releases/download/v9.0.0/SHA256SUMS.sig" },
        ]});
        assert!(asset(&release, signature::SIGNATURE_ASSET).is_some());
    }
}
