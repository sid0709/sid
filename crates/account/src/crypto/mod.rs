//! Every cryptographic operation of the protocol (`sid-server/docs/protocol.md`, section 3), in one place.
//!
//! Only RustCrypto crates do the work: `argon2` (Argon2id), `hkdf` and `hmac` over `sha2`,
//! `chacha20poly1305` (XChaCha20-Poly1305) and `x25519-dalek`. Nothing here is a home-made primitive;
//! the modules compose them with the labels, associated data and framing the protocol fixes. Secrets are
//! `Zeroizing` or `ZeroizeOnDrop`, compared with `subtle`, and print as `[redacted]`.

mod aead;
mod b64;
mod join;
mod kdf;
mod keys;
mod recovery;
mod sealed;

pub use aead::{NONCE_LEN, TAG_LEN};
pub use b64::{decode as b64_decode, decode_fixed as b64_decode_fixed, encode as b64_encode};
pub use join::{
    ApproverKeys, CodeInput, JoinNonce, ak_check, ak_check_matches, commitment_matches,
    join_commitment, match_code, open_grant,
};
pub use kdf::{KdfParams, derive_master, email_salt, normalize_email};
pub use keys::{
    AccountKey, CollectionKey, DeviceKeys, PasswordKeys, device_key_proof, key_proof_matches,
};
pub use recovery::RecoveryKey;
pub use sealed::{open_sealed, seal_to};

pub(crate) use aead::{open, random_bytes, seal};
pub(crate) use keys::{record_id_for, tag_key_mac};
