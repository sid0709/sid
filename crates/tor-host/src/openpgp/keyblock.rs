//! A public key block: its primary key, its subkeys and which of them may sign.

use super::*;

pub(super) struct Subkey {
    pub(super) key: PublicKey,
    pub(super) signatures: Vec<Signature>,
}

pub(super) struct KeyBlock {
    pub(super) primary: PublicKey,
    pub(super) primary_signatures: Vec<Signature>,
    pub(super) subkeys: Vec<Subkey>,
}

enum Section {
    Primary,
    UserId,
    Subkey,
}

pub(super) fn key_block(data: &[u8]) -> Result<KeyBlock, Error> {
    let mut primary = None;
    let mut primary_signatures = Vec::new();
    let mut subkeys: Vec<Subkey> = Vec::new();
    let mut section = Section::Primary;
    for packet in packets(data)? {
        match packet.tag {
            6 if primary.is_none() => primary = Some(PublicKey::parse(packet.body)?),
            6 => return Err(Error::Unsupported("more than one key")),
            14 => {
                subkeys.push(Subkey {
                    key: PublicKey::parse(packet.body)?,
                    signatures: Vec::new(),
                });
                section = Section::Subkey;
            }
            13 | 17 => section = Section::UserId,
            // A signature this does not read says nothing that is believed.
            2 => {
                if let Ok(signature) = Signature::parse(packet.body) {
                    match section {
                        Section::Primary => primary_signatures.push(signature),
                        Section::Subkey => {
                            if let Some(subkey) = subkeys.last_mut() {
                                subkey.signatures.push(signature);
                            }
                        }
                        Section::UserId => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(KeyBlock {
        primary: primary.ok_or(Error::BadPacket("there is no key"))?,
        primary_signatures,
        subkeys,
    })
}

/// What a key signs when it vouches for a subkey: the two keys, as OpenPGP hashes them.
fn binding_prefix(primary: &PublicKey, subkey: &PublicKey) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(primary.body.len() + subkey.body.len() + 6);
    for key in [primary, subkey] {
        prefix.push(0x99);
        prefix.extend_from_slice(
            &u16::try_from(key.body.len())
                .unwrap_or(u16::MAX)
                .to_be_bytes(),
        );
        prefix.extend_from_slice(&key.body);
    }
    prefix
}

/// The keys that may sign as of `now`: the primary key, and each subkey the primary key vouched for
/// for signing that is neither expired nor revoked.
pub(super) fn signers(block: &KeyBlock, now: u64) -> Result<Vec<&PublicKey>, Error> {
    // A revocation of the key itself.
    let key_prefix = {
        let mut prefix = vec![0x99];
        prefix.extend_from_slice(
            &u16::try_from(block.primary.body.len())
                .unwrap_or(u16::MAX)
                .to_be_bytes(),
        );
        prefix.extend_from_slice(&block.primary.body);
        prefix
    };
    if block.primary_signatures.iter().any(|signature| {
        signature.kind == 0x20
            && signature.issued_by(&block.primary)
            && rsa_verifies(&block.primary, signature, &key_prefix)
    }) {
        return Err(Error::RevokedKey);
    }
    let mut found = vec![&block.primary];
    for subkey in &block.subkeys {
        let prefix = binding_prefix(&block.primary, &subkey.key);
        let mut binding: Option<&Signature> = None;
        let mut revoked = false;
        for signature in &subkey.signatures {
            if !signature.issued_by(&block.primary)
                || !rsa_verifies(&block.primary, signature, &prefix)
            {
                continue;
            }
            match signature.kind {
                0x18 if binding.is_none_or(|best| signature.created > best.created) => {
                    binding = Some(signature);
                }
                0x28 => revoked = true,
                _ => {}
            }
        }
        let Some(binding) = binding.filter(|_| !revoked) else {
            continue;
        };
        // It may sign.
        if binding.flags.is_none_or(|flags| flags & 0x02 == 0) {
            continue;
        }
        // It has not run out.
        if let Some(seconds) = binding.key_expires_in.filter(|seconds| *seconds > 0)
            && u64::from(subkey.key.created) + u64::from(seconds) <= now
        {
            continue;
        }
        found.push(&subkey.key);
    }
    Ok(found)
}
