//! The keys of a join (`sid-server/docs/federated-sign-in.md` 4.3): how a device that signed in with an identity
//! provider gets the account key from one that holds it, through a server that must learn nothing and change
//! nothing unseen.
//!
//! ```text
//! commitment = SHA-256("sid-join-commit-v1" || 0 || requester_key || requester_nonce)
//! code       = u32be(SHA-256("sid-join-code-v1" || 0 || account_id || 0 || request_id || 0 || requester_key
//!                            || approver_key || requester_nonce || approver_nonce)[..4]) mod 1 000 000
//! grant      = 0x01 || approver_key || nonce(24) || XChaCha20-Poly1305(k, nonce, AK, aad)
//! k          = HKDF(ikm = X25519(approver_secret, requester_key), salt = approver_key || requester_key,
//!                   info = "sid join v1", 32)
//! aad        = "sid-join-v1" || 0 || requester_device_id || 0 || request_id
//! ak_check   = HMAC-SHA256(HKDF(AK, info = "sid ak check v1", 32), "sid-ak-check-v1" || 0 || account_id)
//! ```
//!
//! The asking device commits to its nonce before the approver gives its nonce and one-time key, and reveals it only
//! after: whatever keys a server put in between, it had to choose them before it could know either side's code, so
//! the two codes agree only by a one-in-a-million chance. The grant is sealed from the approver's one-time key, which
//! the code covers, so only the approver can make one the asking device will open.

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use super::{
    AccountKey, DeviceKeys,
    aead::random_bytes,
    keys::{hkdf32, hmac_sha256},
    sealed::{open_box, seal_box},
};
use crate::error::{Error, Result};

const GRANT_INFO: &[u8] = b"sid join v1";

fn grant_aad(requester_device_id: &str, request_id: &str) -> Vec<u8> {
    let mut aad = b"sid-join-v1\0".to_vec();
    aad.extend_from_slice(requester_device_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(request_id.as_bytes());
    aad
}

/// A random 32-byte nonce of one side of a join.
pub struct JoinNonce(Zeroizing<[u8; 32]>);

impl JoinNonce {
    pub fn generate() -> Self {
        Self(Zeroizing::new(random_bytes::<32>()))
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// What the asking device gives with its request: its commitment to `nonce`.
pub fn join_commitment(requester_key: &[u8; 32], nonce: &[u8; 32]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"sid-join-commit-v1\0");
    hash.update(requester_key);
    hash.update(nonce);
    hash.finalize().into()
}

/// Whether the nonce the asking device revealed is the one it committed to.
pub fn commitment_matches(requester_key: &[u8; 32], nonce: &[u8; 32], commitment: &[u8]) -> bool {
    join_commitment(requester_key, nonce)
        .ct_eq(commitment)
        .into()
}

/// What both devices show for the person to compare: six digits.
pub struct CodeInput<'a> {
    pub account_id: &'a str,
    pub request_id: &'a str,
    pub requester_key: &'a [u8; 32],
    pub approver_key: &'a [u8; 32],
    pub requester_nonce: &'a [u8; 32],
    pub approver_nonce: &'a [u8; 32],
}

pub fn match_code(input: &CodeInput<'_>) -> String {
    let mut hash = Sha256::new();
    hash.update(b"sid-join-code-v1\0");
    hash.update(input.account_id.as_bytes());
    hash.update([0]);
    hash.update(input.request_id.as_bytes());
    hash.update([0]);
    hash.update(input.requester_key);
    hash.update(input.approver_key);
    hash.update(input.requester_nonce);
    hash.update(input.approver_nonce);
    let digest = hash.finalize();
    let number = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 1_000_000;
    format!("{number:06}")
}

/// The approver's side of one join: a one-time X25519 key and a nonce.
pub struct ApproverKeys {
    secret: StaticSecret,
    nonce: JoinNonce,
}

impl ApproverKeys {
    pub fn generate() -> Self {
        Self {
            secret: StaticSecret::from(random_bytes::<32>()),
            nonce: JoinNonce::generate(),
        }
    }

    pub fn public_key(&self) -> [u8; 32] {
        PublicKey::from(&self.secret).to_bytes()
    }

    pub fn nonce(&self) -> &[u8; 32] {
        self.nonce.as_bytes()
    }

    /// The account key sealed from this one-time key to the asking device.
    pub fn seal_grant(
        &self,
        requester_key: &[u8; 32],
        requester_device_id: &str,
        request_id: &str,
        key: &AccountKey,
    ) -> Result<Vec<u8>> {
        seal_box(
            &self.secret,
            requester_key,
            GRANT_INFO,
            &grant_aad(requester_device_id, request_id),
            &*key.to_bytes(),
        )
    }
}

impl std::fmt::Debug for ApproverKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApproverKeys([redacted])")
    }
}

/// The account key out of a grant, when it was sealed from `approver_key` (the key the code covered) to this device.
pub fn open_grant(
    device: &DeviceKeys,
    own_device_id: &str,
    request_id: &str,
    approver_key: &[u8; 32],
    sealed: &[u8],
) -> Result<AccountKey> {
    if sealed.get(1..33) != Some(approver_key.as_slice()) {
        return Err(Error::Crypto(
            "the grant is not from the approver the code named",
        ));
    }
    let plain = open_box(
        device,
        GRANT_INFO,
        &grant_aad(own_device_id, request_id),
        sealed,
    )?;
    let bytes: [u8; 32] = plain
        .as_slice()
        .try_into()
        .map_err(|_| Error::Crypto("grant length"))?;
    Ok(AccountKey::from_bytes(bytes))
}

/// What lets a device tell that a key it was handed is this account's.
pub fn ak_check(key: &AccountKey, account_id: &str) -> [u8; 32] {
    let check_key = hkdf32(&*key.to_bytes(), b"sid ak check v1");
    hmac_sha256(
        &*check_key,
        &[b"sid-ak-check-v1", &[0], account_id.as_bytes()],
    )
}

pub fn ak_check_matches(key: &AccountKey, account_id: &str, check: &[u8]) -> bool {
    ak_check(key, account_id).ct_eq(check).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sides {
        requester: DeviceKeys,
        requester_nonce: JoinNonce,
        approver: ApproverKeys,
    }

    fn sides() -> Sides {
        Sides {
            requester: DeviceKeys::generate(),
            requester_nonce: JoinNonce::generate(),
            approver: ApproverKeys::generate(),
        }
    }

    fn code(sides: &Sides, requester_key: &[u8; 32], approver_key: &[u8; 32]) -> String {
        match_code(&CodeInput {
            account_id: "acct",
            request_id: "req",
            requester_key,
            approver_key,
            requester_nonce: sides.requester_nonce.as_bytes(),
            approver_nonce: sides.approver.nonce(),
        })
    }

    #[test]
    fn both_sides_show_the_same_six_digits_and_a_swapped_key_shows_others() {
        let sides = sides();
        let (requester_key, approver_key) =
            (sides.requester.public_key(), sides.approver.public_key());
        let shown = code(&sides, &requester_key, &approver_key);
        assert_eq!(shown.len(), 6);
        assert!(shown.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(shown, code(&sides, &requester_key, &approver_key));
        let intruder = DeviceKeys::generate().public_key();
        // Not certain for one pair (one in a million), but these keys are random.
        assert_ne!(shown, code(&sides, &intruder, &approver_key));
        assert_ne!(shown, code(&sides, &requester_key, &intruder));
    }

    #[test]
    fn the_commitment_holds_the_nonce() {
        let sides = sides();
        let key = sides.requester.public_key();
        let committed = join_commitment(&key, sides.requester_nonce.as_bytes());
        assert!(commitment_matches(
            &key,
            sides.requester_nonce.as_bytes(),
            &committed
        ));
        assert!(!commitment_matches(&key, &[0; 32], &committed));
        assert!(!commitment_matches(
            &DeviceKeys::generate().public_key(),
            sides.requester_nonce.as_bytes(),
            &committed
        ));
    }

    #[test]
    fn a_grant_opens_on_the_asking_device_from_the_named_approver_only() {
        let sides = sides();
        let key = AccountKey::generate();
        let requester_key = sides.requester.public_key();
        let sealed = sides
            .approver
            .seal_grant(&requester_key, "dev-new", "req-1", &key)
            .unwrap();
        assert_eq!(sealed.len(), 1 + 32 + 24 + 32 + 16);
        let approver_key = sides.approver.public_key();
        let opened =
            open_grant(&sides.requester, "dev-new", "req-1", &approver_key, &sealed).unwrap();
        assert_eq!(*opened.to_bytes(), *key.to_bytes());
        // Another request, another device id, another approver key, or a server's own grant: refused.
        assert!(open_grant(&sides.requester, "dev-new", "req-2", &approver_key, &sealed).is_err());
        assert!(
            open_grant(
                &sides.requester,
                "dev-other",
                "req-1",
                &approver_key,
                &sealed
            )
            .is_err()
        );
        let server = ApproverKeys::generate();
        let forged = server
            .seal_grant(&requester_key, "dev-new", "req-1", &AccountKey::generate())
            .unwrap();
        assert!(open_grant(&sides.requester, "dev-new", "req-1", &approver_key, &forged).is_err());
        let mut relabelled = forged.clone();
        relabelled[1..33].copy_from_slice(&approver_key);
        assert!(
            open_grant(
                &sides.requester,
                "dev-new",
                "req-1",
                &approver_key,
                &relabelled
            )
            .is_err()
        );
    }

    #[test]
    fn the_account_key_check_names_one_key_and_one_account() {
        let key = AccountKey::generate();
        let check = ak_check(&key, "acct-1");
        assert!(ak_check_matches(&key, "acct-1", &check));
        assert!(!ak_check_matches(&key, "acct-2", &check));
        assert!(!ak_check_matches(&AccountKey::generate(), "acct-1", &check));
    }
}
