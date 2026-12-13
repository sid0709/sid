//! Sealed boxes: an ephemeral X25519 key, HKDF and XChaCha20-Poly1305 to a device's public key (protocol 3.6). Send-tab
//! seals from a fresh key for every message, so the sender is anonymous at this layer (`sendtab` authenticates it
//! with a tag made from AK); a join grant seals from the approver's one-time key, which the match code covers
//! (`join`). The two use their own HKDF labels and associated data.

use hkdf::Hkdf;
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use super::{
    DeviceKeys,
    aead::{self, NONCE_LEN, random_bytes},
};
use crate::error::{Error, Result};

const FORMAT: u8 = 1;
const SENDTAB_INFO: &[u8] = b"sid sendtab v1";

fn aad(recipient_device_id: &str) -> Vec<u8> {
    let mut aad = b"sid-sendtab-v1".to_vec();
    aad.push(0);
    aad.extend_from_slice(recipient_device_id.as_bytes());
    aad
}

fn box_key(
    shared: &[u8; 32],
    ephemeral_public: &[u8; 32],
    recipient_public: &[u8; 32],
    info: &[u8],
) -> Zeroizing<[u8; 32]> {
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(ephemeral_public);
    salt[32..].copy_from_slice(recipient_public);
    let mut key = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(&salt), shared)
        .expand(info, &mut *key)
        .expect("32 bytes is a valid HKDF-SHA256 length");
    key
}

/// `plaintext` sealed from `ephemeral` to `recipient_public`: `0x01 || epk(32) || nonce(24) || ciphertext || tag(16)`.
pub(crate) fn seal_box(
    ephemeral: &StaticSecret,
    recipient_public: &[u8; 32],
    info: &[u8],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>> {
    let ephemeral_public = PublicKey::from(ephemeral).to_bytes();
    let shared = ephemeral.diffie_hellman(&PublicKey::from(*recipient_public));
    if !shared.was_contributory() {
        return Err(Error::Crypto("the recipient's key is not a valid point"));
    }
    let key = box_key(shared.as_bytes(), &ephemeral_public, recipient_public, info);
    let sealed = aead::seal(&key, aad, plaintext)?;
    // `aead::seal` writes `format || nonce || ct`; the box puts the ephemeral key in front of the nonce.
    let mut out = Vec::with_capacity(1 + 32 + sealed.len() - 1);
    out.push(FORMAT);
    out.extend_from_slice(&ephemeral_public);
    out.extend_from_slice(&sealed[1..]);
    Ok(out)
}

/// The plaintext of a box sealed to `device`.
pub(crate) fn open_box(
    device: &DeviceKeys,
    info: &[u8],
    aad: &[u8],
    message: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    // format + epk + nonce + tag
    if message.len() < 1 + 32 + NONCE_LEN + 16 || message[0] != FORMAT {
        return Err(Error::Crypto("not a sealed message"));
    }
    let mut ephemeral_public = [0u8; 32];
    ephemeral_public.copy_from_slice(&message[1..33]);
    let shared = device
        .secret()
        .diffie_hellman(&PublicKey::from(ephemeral_public));
    if !shared.was_contributory() {
        return Err(Error::Crypto("the sender's key is not a valid point"));
    }
    let key = box_key(
        shared.as_bytes(),
        &ephemeral_public,
        &device.public_key(),
        info,
    );
    let mut inner = Vec::with_capacity(message.len() - 32);
    inner.push(FORMAT);
    inner.extend_from_slice(&message[33..]);
    aead::open(&key, aad, &inner)
}

/// `plaintext` sealed to the device `recipient_device_id` whose public key is `recipient_public`, from a fresh key.
pub fn seal_to(
    recipient_public: &[u8; 32],
    recipient_device_id: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>> {
    let ephemeral = StaticSecret::from(random_bytes::<32>());
    seal_box(
        &ephemeral,
        recipient_public,
        SENDTAB_INFO,
        &aad(recipient_device_id),
        plaintext,
    )
}

/// The plaintext of a send-tab box sealed to this device.
pub fn open_sealed(
    device: &DeviceKeys,
    own_device_id: &str,
    message: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    open_box(device, SENDTAB_INFO, &aad(own_device_id), message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn unhex<const N: usize>(text: &str) -> [u8; N] {
        let bytes: Vec<u8> = (0..text.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
            .collect();
        bytes.try_into().unwrap()
    }

    #[test]
    fn x25519_matches_rfc_7748_section_6_1() {
        let alice = DeviceKeys::from_secret_bytes(unhex(
            "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a",
        ));
        let bob = DeviceKeys::from_secret_bytes(unhex(
            "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb",
        ));
        assert_eq!(
            hex(&alice.public_key()),
            "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"
        );
        assert_eq!(
            hex(&bob.public_key()),
            "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f"
        );
        let shared = alice
            .secret()
            .diffie_hellman(&PublicKey::from(bob.public_key()));
        assert_eq!(
            hex(shared.as_bytes()),
            "4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742"
        );
    }

    #[test]
    fn a_box_opens_for_its_recipient_only() {
        let target = DeviceKeys::generate();
        let other = DeviceKeys::generate();
        let message = seal_to(&target.public_key(), "dev-target", b"https://example.com/").unwrap();
        assert_eq!(
            &**open_sealed(&target, "dev-target", &message).unwrap(),
            b"https://example.com/"
        );
        // Another device's key, or the right key under another device id, does not open it.
        assert!(open_sealed(&other, "dev-target", &message).is_err());
        assert!(open_sealed(&target, "dev-other", &message).is_err());
        for index in 0..message.len() {
            let mut changed = message.clone();
            changed[index] ^= 1;
            assert!(
                open_sealed(&target, "dev-target", &changed).is_err(),
                "byte {index}"
            );
        }
        assert!(open_sealed(&target, "dev-target", &message[..40]).is_err());
    }

    #[test]
    fn every_box_has_its_own_ephemeral_key() {
        let target = DeviceKeys::generate();
        let first = seal_to(&target.public_key(), "d", b"same").unwrap();
        let second = seal_to(&target.public_key(), "d", b"same").unwrap();
        assert_ne!(first[1..33], second[1..33]);
        assert_ne!(first, second);
    }

    #[test]
    fn a_low_order_public_key_is_refused() {
        // The all-zero point makes the shared secret zero whatever the sender's secret.
        assert!(seal_to(&[0u8; 32], "d", b"x").is_err());
    }
}
