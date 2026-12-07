//! XChaCha20-Poly1305 with the protocol's framing: `0x01 || nonce(24) || ciphertext || tag(16)`.

use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// Bytes of the random nonce.
pub const NONCE_LEN: usize = 24;
/// Bytes of the authentication tag.
pub const TAG_LEN: usize = 16;
/// The format byte every sealed value starts with.
const FORMAT: u8 = 1;
/// The shortest sealed value: format, nonce and tag around an empty plaintext.
const SHORTEST: usize = 1 + NONCE_LEN + TAG_LEN;

/// `N` random bytes from the operating system. A broken system generator cannot be worked around, so it panics
/// rather than hand out predictable keys.
pub(crate) fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("the system random number generator failed");
    bytes
}

/// `plaintext` sealed under `key`, bound to `aad`, with a fresh random nonce.
pub(crate) fn seal(key: &[u8; 32], aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
    seal_with_nonce(key, random_bytes::<NONCE_LEN>(), aad, plaintext)
}

fn seal_with_nonce(
    key: &[u8; 32],
    nonce: [u8; NONCE_LEN],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Error::Crypto("key length"))?;
    let sealed = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| Error::Crypto("encryption failed"))?;
    let mut out = Vec::with_capacity(1 + NONCE_LEN + sealed.len());
    out.push(FORMAT);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// The plaintext of a value made by [`seal`], or an error when it was changed, made under another key or bound to
/// other associated data.
pub(crate) fn open(key: &[u8; 32], aad: &[u8], sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if sealed.len() < SHORTEST || sealed[0] != FORMAT {
        return Err(Error::Crypto("not a sealed value"));
    }
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Error::Crypto("key length"))?;
    let nonce: [u8; NONCE_LEN] = sealed[1..1 + NONCE_LEN]
        .try_into()
        .map_err(|_| Error::Crypto("nonce length"))?;
    cipher
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: &sealed[1 + NONCE_LEN..],
                aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| Error::Crypto("the value did not open"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // draft-irtf-cfrg-xchacha-03, appendix A.3.1 (the vector the `chacha20poly1305` crate tests with, too).
    const KEY: [u8; 32] = [
        0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d, 0x8e,
        0x8f, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b, 0x9c, 0x9d,
        0x9e, 0x9f,
    ];
    const NONCE: [u8; 24] = [
        0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x4b, 0x4c, 0x4d, 0x4e,
        0x4f, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57,
    ];
    const AAD: [u8; 12] = [
        0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
    ];
    const PLAINTEXT: &[u8] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
    // The first and last bytes of the published ciphertext and the whole tag.
    const CIPHERTEXT_START: [u8; 8] = [0xbd, 0x6d, 0x17, 0x9d, 0x3e, 0x83, 0xd4, 0x3b];
    const TAG: [u8; 16] = [
        0xc0, 0x87, 0x59, 0x24, 0xc1, 0xc7, 0x98, 0x79, 0x47, 0xde, 0xaf, 0xd8, 0x78, 0x0a, 0xcf,
        0x49,
    ];

    #[test]
    fn the_published_xchacha20_poly1305_vector_is_reproduced() {
        let sealed = seal_with_nonce(&KEY, NONCE, &AAD, PLAINTEXT).unwrap();
        assert_eq!(sealed[0], 1);
        assert_eq!(&sealed[1..25], &NONCE);
        assert_eq!(&sealed[25..33], &CIPHERTEXT_START);
        assert_eq!(&sealed[sealed.len() - 16..], &TAG);
        assert_eq!(sealed.len(), 1 + 24 + PLAINTEXT.len() + 16);
        assert_eq!(&**open(&KEY, &AAD, &sealed).unwrap(), PLAINTEXT);
    }

    #[test]
    fn a_changed_key_aad_or_byte_does_not_open() {
        let sealed = seal(&KEY, b"place a", b"secret").unwrap();
        assert_eq!(&**open(&KEY, b"place a", &sealed).unwrap(), b"secret");
        assert!(open(&KEY, b"place b", &sealed).is_err());
        assert!(open(&[1; 32], b"place a", &sealed).is_err());
        for index in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[index] ^= 1;
            assert!(open(&KEY, b"place a", &changed).is_err(), "byte {index}");
        }
        assert!(open(&KEY, b"place a", &sealed[..sealed.len() - 1]).is_err());
        assert!(open(&KEY, b"place a", &[]).is_err());
    }

    #[test]
    fn every_seal_uses_a_new_nonce() {
        let first = seal(&KEY, b"", b"same").unwrap();
        let second = seal(&KEY, b"", b"same").unwrap();
        assert_ne!(first, second);
        assert_ne!(first[1..25], second[1..25]);
    }
}
