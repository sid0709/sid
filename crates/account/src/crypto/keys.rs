//! The keys of the protocol and where each comes from (protocol 3.1 to 3.4, 3.6).

use std::fmt;

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use super::{
    aead::{open, random_bytes, seal},
    b64,
    kdf::{KdfParams, derive_master, normalize_email},
};
use crate::error::{Error, Result};

/// `HKDF-SHA256(ikm, salt = none, info)` as 32 bytes.
pub(crate) fn hkdf32(ikm: &[u8], info: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut out = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(None, ikm)
        .expand(info, &mut *out)
        .expect("32 bytes is a valid HKDF-SHA256 length");
    out
}

/// `HMAC-SHA256(key, parts concatenated)`.
pub(crate) fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC accepts a key of any length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// The keys made from a password: `auth_key` goes to the server, `wrap_key` never leaves the device.
pub struct PasswordKeys {
    auth_key: Zeroizing<[u8; 32]>,
    wrap_key: Zeroizing<[u8; 32]>,
}

impl PasswordKeys {
    /// Argon2id of the password, then HKDF into the two keys. Slow on purpose.
    pub fn derive(password: &str, email: &str, params: &KdfParams) -> Result<Self> {
        let master = derive_master(password, email, params)?;
        Ok(Self::from_master(&master))
    }

    /// The two keys of an already derived master key.
    pub fn from_master(master: &[u8; 32]) -> Self {
        Self {
            auth_key: hkdf32(master, b"sid auth v1"),
            wrap_key: hkdf32(master, b"sid wrap v1"),
        }
    }

    /// The `auth_key` as the server takes it.
    pub fn auth_key_b64(&self) -> String {
        b64::encode(*self.auth_key)
    }

    /// The account key wrapped for the server to keep (73 bytes).
    pub fn wrap(&self, key: &AccountKey, email: &str) -> Result<Vec<u8>> {
        seal(&self.wrap_key, &wrap_aad(email), &*key.0)
    }

    /// The account key out of what the server kept; fails when the password was not the one that wrapped it.
    pub fn unwrap(&self, wrapped: &[u8], email: &str) -> Result<AccountKey> {
        unwrap_key(&self.wrap_key, &wrap_aad(email), wrapped)
    }
}

pub(crate) fn wrap_aad(email: &str) -> Vec<u8> {
    aad_with_email(b"sid-ak-wrap-v1", email)
}

pub(crate) fn recovery_aad(email: &str) -> Vec<u8> {
    aad_with_email(b"sid-ak-recovery-v1", email)
}

fn aad_with_email(label: &[u8], email: &str) -> Vec<u8> {
    let mut aad = label.to_vec();
    aad.push(0);
    aad.extend_from_slice(normalize_email(email).as_bytes());
    aad
}

pub(crate) fn unwrap_key(wrap_key: &[u8; 32], aad: &[u8], wrapped: &[u8]) -> Result<AccountKey> {
    let plain = open(wrap_key, aad, wrapped)?;
    let bytes: [u8; 32] = plain
        .as_slice()
        .try_into()
        .map_err(|_| Error::Crypto("wrapped key length"))?;
    Ok(AccountKey(Zeroizing::new(bytes)))
}

/// The account key (AK): 32 random bytes that encrypt everything synced.
#[derive(Clone)]
pub struct AccountKey(pub(crate) Zeroizing<[u8; 32]>);

impl AccountKey {
    /// A new random key.
    pub fn generate() -> Self {
        Self(Zeroizing::new(random_bytes::<32>()))
    }

    /// A key from its 32 bytes (a stored session).
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// The 32 bytes, for the platform's secure store.
    pub fn to_bytes(&self) -> Zeroizing<[u8; 32]> {
        self.0.clone()
    }

    /// The key of one collection: `HKDF(AK, "sid collection v1:" || name)`.
    pub fn collection_key(&self, collection: &str) -> CollectionKey {
        let mut info = b"sid collection v1:".to_vec();
        info.extend_from_slice(collection.as_bytes());
        CollectionKey(hkdf32(&*self.0, &info))
    }

    /// Encrypts a host's local sync checkpoint. The scope identifies the device and local
    /// library. It is authenticated and never included in the output.
    pub fn seal_sync_checkpoint(&self, scope: &str, bytes: &[u8]) -> Result<Vec<u8>> {
        let key = hkdf32(&*self.0, b"sid local sync checkpoint v1");
        seal(&key, scope.as_bytes(), bytes)
    }

    /// Opens a checkpoint for the same device and local library.
    pub fn open_sync_checkpoint(&self, scope: &str, bytes: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let key = hkdf32(&*self.0, b"sid local sync checkpoint v1");
        open(&key, scope.as_bytes(), bytes)
    }

    fn record_id_key(&self) -> Zeroizing<[u8; 32]> {
        hkdf32(&*self.0, b"sid record id v1")
    }

    fn device_proof_key(&self) -> Zeroizing<[u8; 32]> {
        hkdf32(&*self.0, b"sid device key v1")
    }

    fn sendtab_tag_key(&self) -> Zeroizing<[u8; 32]> {
        hkdf32(&*self.0, b"sid sendtab tag v1")
    }
}

impl fmt::Debug for AccountKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccountKey([redacted])")
    }
}

/// The key of one collection's records.
pub struct CollectionKey(Zeroizing<[u8; 32]>);

impl CollectionKey {
    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for CollectionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CollectionKey([redacted])")
    }
}

/// The record id of an item with a natural key (an address, an origin and user name, a setting's name): the same on
/// every device, unreadable to the server.
pub(crate) fn record_id_for(key: &AccountKey, collection: &str, natural_key: &str) -> String {
    let mac = hmac_sha256(
        &*key.record_id_key(),
        &[collection.as_bytes(), &[0], natural_key.as_bytes()],
    );
    b64::encode(&mac[..16])
}

/// `HMAC-SHA256` under the send-tab tag key of `key`.
pub(crate) fn tag_key_mac(key: &AccountKey, parts: &[&[u8]]) -> [u8; 32] {
    hmac_sha256(&*key.sendtab_tag_key(), parts)
}

/// The proof that a device's public key was registered by someone who holds AK.
pub fn device_key_proof(key: &AccountKey, device_id: &str, public_key: &[u8; 32]) -> [u8; 32] {
    hmac_sha256(
        &*key.device_proof_key(),
        &[b"sid-device-key-v1", &[0], device_id.as_bytes(), public_key],
    )
}

/// Whether `proof` is the proof for this device and key, compared in constant time.
pub fn key_proof_matches(
    key: &AccountKey,
    device_id: &str,
    public_key: &[u8; 32],
    proof: &[u8],
) -> bool {
    let expected = device_key_proof(key, device_id, public_key);
    expected.ct_eq(proof).into()
}

/// A device's X25519 key pair. The secret stays on the device.
pub struct DeviceKeys {
    secret: StaticSecret,
}

impl DeviceKeys {
    /// A new random key pair.
    pub fn generate() -> Self {
        Self {
            secret: StaticSecret::from(random_bytes::<32>()),
        }
    }

    /// The pair of a stored secret.
    pub fn from_secret_bytes(bytes: [u8; 32]) -> Self {
        Self {
            secret: StaticSecret::from(bytes),
        }
    }

    /// The secret's bytes, for the platform's secure store.
    pub fn secret_bytes(&self) -> Zeroizing<[u8; 32]> {
        Zeroizing::new(self.secret.to_bytes())
    }

    /// The public key other devices seal to.
    pub fn public_key(&self) -> [u8; 32] {
        PublicKey::from(&self.secret).to_bytes()
    }

    pub(crate) fn secret(&self) -> &StaticSecret {
        &self.secret
    }
}

impl fmt::Debug for DeviceKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceKeys(public {})", b64::encode(self.public_key()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn sequence() -> [u8; 32] {
        std::array::from_fn(|index| index as u8)
    }

    #[test]
    fn hkdf_matches_rfc_5869_test_case_1() {
        let ikm = [0x0b; 22];
        let salt: Vec<u8> = (0..=0x0c).collect();
        let info: Vec<u8> = (0xf0..=0xf9).collect();
        let mut okm = [0u8; 42];
        Hkdf::<Sha256>::new(Some(&salt), &ikm)
            .expand(&info, &mut okm)
            .unwrap();
        assert_eq!(
            hex(&okm),
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        );
    }

    #[test]
    fn hmac_matches_rfc_4231_test_case_2() {
        assert_eq!(
            hex(&hmac_sha256(
                b"Jefe",
                &[b"what do ya ", b"want for nothing?"]
            )),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn the_password_keys_match_an_independent_derivation() {
        // Made with Python's hmac and hashlib from the labels of protocol 3.1.
        let keys = PasswordKeys::from_master(&sequence());
        assert_eq!(
            hex(&*keys.auth_key),
            "c8881b2c44b12e38182e06a37fe7ed06329e7a607825f0a604479f9107564cde"
        );
        assert_eq!(
            hex(&*keys.wrap_key),
            "3fc975b9df4a3ec94a92f9fd1fca70241787cb755eba7da5cccbe4c4ec92048f"
        );
    }

    #[test]
    fn the_keys_derived_from_the_account_key_match_an_independent_derivation() {
        let ak = AccountKey::from_bytes(sequence());
        assert_eq!(
            hex(ak.collection_key("bookmarks").as_bytes()),
            "8bd3f789298315876be50c2e7f90fe9ae8d27ea2a0cc5b631bed06f170487959"
        );
        assert_eq!(
            hex(ak.collection_key("history").as_bytes()),
            "c5ac4377aba0e99890a2e3d92ec4acd2b5ed3bf3083591844fdfadda6b4b30a7"
        );
        assert_eq!(
            hex(&*ak.record_id_key()),
            "2478ca5beb4a934637b0ef75ccd9c5fe6544c918971934fe7c4d4e9aa34b9c49"
        );
        assert_eq!(
            record_id_for(&ak, "history", "https://example.com/"),
            "TJ3zM_UcwCZV7aCy8t2m8g"
        );
        assert_eq!(
            hex(&*ak.device_proof_key()),
            "305183a27eb130837d8d558724e3575ed78ef4d9a9343b6aee5df8cdd216f74e"
        );
        assert_eq!(
            hex(&*ak.sendtab_tag_key()),
            "264716d9ab8555038574189f8057affffabad10f01628d2716081c7117c1fd7c"
        );
        assert_eq!(
            hex(&device_key_proof(&ak, "DEVICEID", &[7; 32])),
            "6e96a737744779f055997839ee536711713ce790869eb89bae3894a146595b38"
        );
    }

    #[test]
    fn record_ids_differ_by_collection_and_key_and_are_22_characters() {
        let ak = AccountKey::from_bytes(sequence());
        let a = record_id_for(&ak, "history", "https://a.example/");
        assert_eq!(a.len(), 22);
        assert_ne!(a, record_id_for(&ak, "history", "https://b.example/"));
        assert_ne!(a, record_id_for(&ak, "passwords", "https://a.example/"));
        assert_ne!(
            a,
            record_id_for(&AccountKey::generate(), "history", "https://a.example/")
        );
        assert_eq!(a, record_id_for(&ak, "history", "https://a.example/"));
    }

    #[test]
    fn the_account_key_wraps_only_for_the_right_password_and_email() {
        let fast = KdfParams {
            alg: "argon2id".into(),
            m: 19_456,
            t: 2,
            p: 1,
        };
        let keys = PasswordKeys::derive("correct horse", "Kim@Example.com", &fast).unwrap();
        let ak = AccountKey::generate();
        let wrapped = keys.wrap(&ak, "kim@example.com").unwrap();
        assert_eq!(wrapped.len(), 73);
        assert_eq!(
            keys.unwrap(&wrapped, " KIM@example.com ")
                .unwrap()
                .to_bytes(),
            ak.to_bytes()
        );
        // Another email is another salt, so another key; and the email is part of the associated data.
        assert!(keys.unwrap(&wrapped, "other@example.com").is_err());
        let other = PasswordKeys::derive("wrong horse", "kim@example.com", &fast).unwrap();
        assert!(other.unwrap(&wrapped, "kim@example.com").is_err());
        let again = PasswordKeys::derive("correct horse", "kim@example.com", &fast).unwrap();
        assert_eq!(again.auth_key_b64(), keys.auth_key_b64());
        assert_ne!(other.auth_key_b64(), keys.auth_key_b64());
        // The server only ever sees the auth key, which must not reveal the wrap key.
        assert_ne!(*keys.auth_key, *keys.wrap_key);
    }

    #[test]
    fn key_proofs_bind_the_device_and_the_key() {
        let ak = AccountKey::generate();
        let keys = DeviceKeys::generate();
        let proof = device_key_proof(&ak, "dev-1", &keys.public_key());
        assert!(key_proof_matches(&ak, "dev-1", &keys.public_key(), &proof));
        assert!(!key_proof_matches(&ak, "dev-2", &keys.public_key(), &proof));
        assert!(!key_proof_matches(&ak, "dev-1", &[9; 32], &proof));
        assert!(!key_proof_matches(
            &AccountKey::generate(),
            "dev-1",
            &keys.public_key(),
            &proof
        ));
        assert!(!key_proof_matches(
            &ak,
            "dev-1",
            &keys.public_key(),
            &proof[..31]
        ));
    }

    #[test]
    fn secrets_do_not_print() {
        let ak = AccountKey::generate();
        assert_eq!(format!("{ak:?}"), "AccountKey([redacted])");
        assert_eq!(
            format!("{:?}", ak.collection_key("history")),
            "CollectionKey([redacted])"
        );
        let device = DeviceKeys::generate();
        assert!(!format!("{device:?}").contains(&b64::encode(*device.secret_bytes())));
    }

    #[test]
    fn a_device_key_pair_survives_storage() {
        let device = DeviceKeys::generate();
        let again = DeviceKeys::from_secret_bytes(*device.secret_bytes());
        assert_eq!(device.public_key(), again.public_key());
    }
}
