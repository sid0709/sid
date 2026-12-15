//! The recovery key: 32 random bytes the person writes down once (protocol 3.3).

use std::fmt;

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::{
    aead::{random_bytes, seal},
    b64,
    keys::{AccountKey, hkdf32, recovery_aad, unwrap_key},
};
use crate::error::{Error, Result};

/// RFC 4648 Base32 alphabet.
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
/// Bytes of the check that follows the key in its written form.
const CHECK_LEN: usize = 3;

/// A recovery key. Shown once as 14 groups of four Base32 characters; the server keeps only a wrap of the account key
/// made from it and a hash to check it.
pub struct RecoveryKey(Zeroizing<[u8; 32]>);

impl RecoveryKey {
    /// A new random recovery key.
    pub fn generate() -> Self {
        Self(Zeroizing::new(random_bytes::<32>()))
    }

    /// From the 32 raw bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// The key as the person writes it: `ABCD-EFGH-...` (14 groups).
    pub fn display(&self) -> String {
        let check = check_bytes(&self.0);
        let mut raw = Zeroizing::new(Vec::with_capacity(32 + CHECK_LEN));
        raw.extend_from_slice(&*self.0);
        raw.extend_from_slice(&check);
        let text = Zeroizing::new(base32_encode(&raw));
        let mut out = String::with_capacity(text.len() + text.len() / 4);
        for (index, character) in text.chars().enumerate() {
            if index > 0 && index % 4 == 0 {
                out.push('-');
            }
            out.push(character);
        }
        out
    }

    /// Reads what the person typed: case, spaces and dashes do not matter, `0` reads as `O` and `1` as `I`. A typing
    /// mistake is caught by the check and reported as [`Error::RecoveryKeyTypo`].
    pub fn parse(text: &str) -> Result<Self> {
        let cleaned: Zeroizing<String> = Zeroizing::new(
            text.chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .map(|c| match c.to_ascii_uppercase() {
                    '0' => 'O',
                    '1' => 'I',
                    other => other,
                })
                .collect(),
        );
        let raw = Zeroizing::new(base32_decode(&cleaned).ok_or(Error::RecoveryKeyTypo)?);
        if raw.len() != 32 + CHECK_LEN {
            return Err(Error::RecoveryKeyTypo);
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&raw[..32]);
        let key = Zeroizing::new(key);
        if check_bytes(&key) != raw[32..] {
            return Err(Error::RecoveryKeyTypo);
        }
        Ok(Self(key))
    }

    /// What the server checks the key by (`recovery_auth`), base64url.
    pub fn auth_b64(&self) -> String {
        b64::encode(*hkdf32(&*self.0, b"sid recovery auth v1"))
    }

    fn wrap_key(&self) -> Zeroizing<[u8; 32]> {
        hkdf32(&*self.0, b"sid recovery wrap v1")
    }

    /// The account key wrapped under this recovery key (73 bytes).
    pub fn wrap(&self, key: &AccountKey, email: &str) -> Result<Vec<u8>> {
        seal(&self.wrap_key(), &recovery_aad(email), &*key.to_bytes())
    }

    /// The account key out of the recovery wrap the server kept.
    pub fn unwrap(&self, wrapped: &[u8], email: &str) -> Result<AccountKey> {
        unwrap_key(&self.wrap_key(), &recovery_aad(email), wrapped)
    }

    /// The account key wrapped for an account made with an identity provider, which may have no address: the wrap
    /// names the account id instead (`"sid-ak-recovery-v2" || 0 || account_id`).
    pub fn wrap_for_account(&self, key: &AccountKey, account_id: &str) -> Result<Vec<u8>> {
        seal(&self.wrap_key(), &account_aad(account_id), &*key.to_bytes())
    }

    pub fn unwrap_for_account(&self, wrapped: &[u8], account_id: &str) -> Result<AccountKey> {
        unwrap_key(&self.wrap_key(), &account_aad(account_id), wrapped)
    }
}

fn account_aad(account_id: &str) -> Vec<u8> {
    let mut aad = b"sid-ak-recovery-v2\0".to_vec();
    aad.extend_from_slice(account_id.as_bytes());
    aad
}

impl fmt::Debug for RecoveryKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryKey([redacted])")
    }
}

fn check_bytes(key: &[u8; 32]) -> [u8; CHECK_LEN] {
    let mut hash = Sha256::new();
    hash.update(b"sid-recovery-check");
    hash.update(key);
    let digest = hash.finalize();
    let mut out = [0u8; CHECK_LEN];
    out.copy_from_slice(&digest[..CHECK_LEN]);
    out
}

/// RFC 4648 Base32 without padding.
fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            out.push(ALPHABET[((buffer >> (bits - 5)) & 31) as usize] as char);
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// The inverse of [`base32_encode`]; none for a character outside the alphabet or leftover bits that are not zero.
fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for character in text.bytes() {
        let value = ALPHABET.iter().position(|&letter| letter == character)? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            out.push((buffer >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    (buffer & ((1 << bits) - 1) == 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn base32_matches_rfc_4648_vectors() {
        for (plain, encoded) in [
            ("", ""),
            ("f", "MY"),
            ("fo", "MZXQ"),
            ("foo", "MZXW6"),
            ("foob", "MZXW6YQ"),
            ("fooba", "MZXW6YTB"),
            ("foobar", "MZXW6YTBOI"),
        ] {
            assert_eq!(base32_encode(plain.as_bytes()), encoded);
            assert_eq!(base32_decode(encoded).unwrap(), plain.as_bytes());
        }
        assert!(base32_decode("MZXW6YTBO!").is_none());
        // "MY" has four unused bits that must be zero.
        assert!(base32_decode("MZ").is_none());
    }

    #[test]
    fn the_recovery_key_is_written_as_fourteen_groups_and_read_back() {
        let key = RecoveryKey::from_bytes(std::array::from_fn(|index| 100 + index as u8));
        let text = key.display();
        assert_eq!(
            text,
            "MRSW-MZ3I-NFVG-W3DN-NZXX-A4LS-ON2H-K5TX-PB4X-U634-PV7H-7AEB-QKBS-6OOE"
        );
        assert_eq!(text.split('-').count(), 14);
        let again = RecoveryKey::parse(&text).unwrap();
        assert_eq!(*again.0, *key.0);
        // Case, spaces and a missing or extra dash do not matter.
        let sloppy = text.to_lowercase().replace('-', " ");
        assert_eq!(*RecoveryKey::parse(&sloppy).unwrap().0, *key.0);
        assert_eq!(
            hex(&*hkdf32(&*key.0, b"sid recovery auth v1")),
            "4d2189ae84cede1824b9908aa124b01a45804a026e1eb46a6834fda859bf36d8"
        );
        assert_eq!(
            hex(&*key.wrap_key()),
            "992054a3efd2607df37659d58095f1f21741ed99840ee031d4daf29701def21b"
        );
    }

    #[test]
    fn a_typing_mistake_is_caught() {
        let key = RecoveryKey::generate();
        let text = key.display();
        let mut chars: Vec<char> = text.chars().collect();
        // Change one letter (not a dash) to another letter of the alphabet.
        let index = chars.iter().position(|c| *c != '-').unwrap();
        chars[index] = if chars[index] == 'A' { 'B' } else { 'A' };
        let wrong: String = chars.into_iter().collect();
        assert!(matches!(
            RecoveryKey::parse(&wrong),
            Err(Error::RecoveryKeyTypo)
        ));
        assert!(matches!(
            RecoveryKey::parse(&text[..text.len() - 5]),
            Err(Error::RecoveryKeyTypo)
        ));
        assert!(matches!(
            RecoveryKey::parse(""),
            Err(Error::RecoveryKeyTypo)
        ));
        assert!(matches!(
            RecoveryKey::parse("!!!!"),
            Err(Error::RecoveryKeyTypo)
        ));
    }

    #[test]
    fn zero_and_one_read_as_o_and_i() {
        let bytes = [0u8; 32];
        let key = RecoveryKey::from_bytes(bytes);
        let text = key.display();
        assert!(text.starts_with("AAAA"));
        // A key whose text holds an O or an I can be typed with 0 or 1.
        let mut found = false;
        for seed in 0..200u8 {
            let key = RecoveryKey::from_bytes([seed; 32]);
            let shown = key.display();
            if shown.contains('O') || shown.contains('I') {
                let typed = shown.replace('O', "0").replace('I', "1");
                assert_eq!(*RecoveryKey::parse(&typed).unwrap().0, *key.0);
                found = true;
                break;
            }
        }
        assert!(found);
    }

    #[test]
    fn the_recovery_wrap_opens_only_with_the_key_and_the_email() {
        let ak = AccountKey::generate();
        let key = RecoveryKey::generate();
        let wrapped = key.wrap(&ak, "kim@example.com").unwrap();
        assert_eq!(wrapped.len(), 73);
        assert_eq!(
            key.unwrap(&wrapped, "kim@example.com").unwrap().to_bytes(),
            ak.to_bytes()
        );
        assert!(key.unwrap(&wrapped, "x@example.com").is_err());
        assert!(
            RecoveryKey::generate()
                .unwrap(&wrapped, "kim@example.com")
                .is_err()
        );
        assert_ne!(key.auth_b64(), RecoveryKey::generate().auth_b64());
        assert_eq!(format!("{key:?}"), "RecoveryKey([redacted])");
    }
}
