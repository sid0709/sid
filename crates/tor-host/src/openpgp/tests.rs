//! The fixtures are throwaway keys made with GnuPG (RSA 3072, one primary key that only
//! certifies and three signing subkeys: one without end, one that ends two days after it was
//! made, one that was revoked), made at 2024-01-01 12:00 UTC; the signatures are from 13:00.
use super::*;

const KEY: &str = include_str!("../../tests/fixtures/key.asc");
const KEY_BEFORE_REVOCATION: &str = include_str!("../../tests/fixtures/key.before-revocation.asc");
const OTHER: &str = include_str!("../../tests/fixtures/other.asc");
const DATA: &[u8] = include_bytes!("../../tests/fixtures/data.bin");
const SHA512: &str = include_str!("../../tests/fixtures/data.sha512.asc");
const SHA256: &str = include_str!("../../tests/fixtures/data.sha256.asc");
const EXPIRING: &str = include_str!("../../tests/fixtures/data.expiring.asc");
const REVOKED: &str = include_str!("../../tests/fixtures/data.revoked.asc");
const FINGERPRINT: &str = include_str!("../../tests/fixtures/fingerprint.txt");
/// 2024-01-01 14:00 UTC.
const SOON: u64 = 1_704_117_600;
/// 2024-01-10.
const LATER: u64 = 1_704_844_800;

fn fingerprint() -> String {
    FINGERPRINT.trim().to_owned()
}

#[test]
fn a_signature_by_a_subkey_of_the_pinned_key_is_accepted_with_either_hash() {
    assert_eq!(
        verify_detached(KEY, SHA512, DATA, &fingerprint(), SOON),
        Ok(())
    );
    assert_eq!(
        verify_detached(KEY, SHA256, DATA, &fingerprint(), SOON),
        Ok(())
    );
}

#[test]
fn the_fingerprint_may_be_written_with_spaces_and_small_letters() {
    let spaced: Vec<String> = fingerprint()
        .as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).to_lowercase())
        .collect();
    assert_eq!(
        verify_detached(KEY, SHA512, DATA, &spaced.join(" "), SOON),
        Ok(())
    );
}

#[test]
fn a_changed_file_is_refused() {
    let mut changed = DATA.to_vec();
    changed[0] ^= 1;
    assert_eq!(
        verify_detached(KEY, SHA512, &changed, &fingerprint(), SOON),
        Err(Error::BadSignature)
    );
    assert_eq!(
        verify_detached(KEY, SHA512, &DATA[..DATA.len() - 1], &fingerprint(), SOON),
        Err(Error::BadSignature)
    );
}

#[test]
fn a_key_that_is_not_the_pinned_one_is_refused_however_well_it_signs() {
    // Another key, with its own signatures, is not the key Sid trusts.
    let error = verify_detached(OTHER, SHA512, DATA, &fingerprint(), SOON).unwrap_err();
    assert!(matches!(error, Error::WrongKey(_)), "{error}");
    // A pinned fingerprint that is someone else's.
    let pinned = "EF6E286DDA85EA2A4BA7DE684E2C6E8793298290";
    assert!(matches!(
        verify_detached(KEY, SHA512, DATA, pinned, SOON),
        Err(Error::WrongKey(_))
    ));
    // The right key block with a signature of the other key's making does not verify.
    assert!(
        verify_detached(KEY, &SHA512.replace('A', "B"), DATA, &fingerprint(), SOON).is_err()
    );
}

#[test]
fn a_subkey_that_has_ended_is_refused_but_was_good_before() {
    assert_eq!(
        verify_detached(KEY, EXPIRING, DATA, &fingerprint(), SOON),
        Ok(())
    );
    assert_eq!(
        verify_detached(KEY, EXPIRING, DATA, &fingerprint(), LATER),
        Err(Error::NoSigningKey)
    );
}

#[test]
fn a_revoked_subkey_is_refused_and_a_stale_copy_of_the_key_does_not_hide_it() {
    assert_eq!(
        verify_detached(KEY, REVOKED, DATA, &fingerprint(), SOON),
        Err(Error::NoSigningKey)
    );
    // Before the revocation reached the copy of the key, the subkey was good: which is why a key
    // is fetched fresh each time and not kept.
    assert_eq!(
        verify_detached(KEY_BEFORE_REVOCATION, REVOKED, DATA, &fingerprint(), SOON),
        Ok(())
    );
}

#[test]
fn a_signature_dated_after_now_is_refused() {
    // Before 13:00 on the day of the signature.
    assert_eq!(
        verify_detached(KEY, SHA512, DATA, &fingerprint(), 1_704_110_400),
        Err(Error::FromTheFuture)
    );
    // A few minutes of difference between clocks is allowed.
    assert_eq!(
        verify_detached(KEY, SHA512, DATA, &fingerprint(), 1_704_114_000 - 60),
        Ok(())
    );
}

#[test]
fn what_is_not_openpgp_is_refused_without_a_panic() {
    for text in [
        "",
        "hello",
        "-----BEGIN PGP SIGNATURE-----\n\nnot base64!\n-----END PGP SIGNATURE-----\n",
    ] {
        assert!(verify_detached(KEY, text, DATA, &fingerprint(), SOON).is_err());
        assert!(verify_detached(text, SHA512, DATA, &fingerprint(), SOON).is_err());
    }
    // A block cut anywhere is an error, never a panic.
    for cut in (0..SHA512.len()).step_by(37) {
        let _ = verify_detached(KEY, &SHA512[..cut], DATA, &fingerprint(), SOON);
    }
    for cut in (0..KEY.len()).step_by(211) {
        let _ = verify_detached(&KEY[..cut], SHA512, DATA, &fingerprint(), SOON);
    }
    // A signature file with two signature packets is not one signature.
    let mut bytes = dearmor(SHA512).unwrap();
    bytes.extend(dearmor(SHA256).unwrap());
    let doubled = format!(
        "-----BEGIN PGP SIGNATURE-----\n\n{}\n-----END PGP SIGNATURE-----\n",
        STANDARD.encode(bytes)
    );
    assert!(verify_detached(KEY, &doubled, DATA, &fingerprint(), SOON).is_err());
    // Armor after the first block is not read: what is checked is the first block, whole.
    let two_blocks = format!("{SHA512}{SHA256}");
    assert_eq!(
        verify_detached(KEY, &two_blocks, DATA, &fingerprint(), SOON),
        Ok(())
    );
}

#[test]
fn the_hash_of_a_download_is_written_as_the_sums_file_writes_it() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(normalize_fingerprint("ef6e 286d DA85"), "EF6E286DDA85");
}
