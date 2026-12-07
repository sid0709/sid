//! RSA public keys and signatures, and the check that a key made a signature.

use super::*;

#[derive(Clone, Debug)]
pub(super) struct PublicKey {
    pub(super) created: u32,
    pub(super) algorithm: u8,
    pub(super) n: Vec<u8>,
    pub(super) e: Vec<u8>,
    pub(super) fingerprint: [u8; 20],
    pub(super) body: Vec<u8>,
}

impl PublicKey {
    pub(super) fn parse(body: &[u8]) -> Result<Self, Error> {
        if body.len() < 6 {
            return Err(Error::BadPacket("a key is cut short"));
        }
        if body[0] != 4 {
            return Err(Error::Unsupported("a key of another version"));
        }
        let created = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
        let algorithm = body[5];
        let mut rest = &body[6..];
        // RSA, or RSA for signing only. A key of another kind is kept for its fingerprint.
        let (n, e) = if matches!(algorithm, 1 | 3) {
            (mpi(&mut rest)?.to_vec(), mpi(&mut rest)?.to_vec())
        } else {
            (Vec::new(), Vec::new())
        };
        let mut context = digest::Context::new(&digest::SHA1_FOR_LEGACY_USE_ONLY);
        context.update(&[0x99]);
        context.update(&u16::try_from(body.len()).unwrap_or(u16::MAX).to_be_bytes());
        context.update(body);
        let mut fingerprint = [0; 20];
        fingerprint.copy_from_slice(context.finish().as_ref());
        Ok(Self {
            created,
            algorithm,
            n,
            e,
            fingerprint,
            body: body.to_vec(),
        })
    }

    fn key_id(&self) -> [u8; 8] {
        let mut id = [0; 8];
        id.copy_from_slice(&self.fingerprint[12..]);
        id
    }
}

#[derive(Clone, Debug)]
pub(super) struct Signature {
    pub(super) kind: u8,
    pub(super) algorithm: u8,
    pub(super) hash: u8,
    pub(super) hashed: Vec<u8>,
    pub(super) created: Option<u32>,
    pub(super) expires_in: Option<u32>,
    pub(super) key_expires_in: Option<u32>,
    pub(super) issuer_id: Option<[u8; 8]>,
    pub(super) issuer_fingerprint: Option<[u8; 20]>,
    pub(super) flags: Option<u8>,
    pub(super) value: Vec<u8>,
}

impl Signature {
    pub(super) fn parse(body: &[u8]) -> Result<Self, Error> {
        if body.len() < 6 {
            return Err(Error::BadPacket("a signature is cut short"));
        }
        if body[0] != 4 {
            return Err(Error::Unsupported("a signature of another version"));
        }
        let (kind, algorithm, hash) = (body[1], body[2], body[3]);
        let hashed_length = usize::from(u16::from_be_bytes([body[4], body[5]]));
        let hashed = body
            .get(6..6 + hashed_length)
            .ok_or(Error::BadPacket("a signature is cut short"))?;
        let mut at = 6 + hashed_length;
        let unhashed_length = body
            .get(at..at + 2)
            .map(|bytes| usize::from(u16::from_be_bytes([bytes[0], bytes[1]])))
            .ok_or(Error::BadPacket("a signature is cut short"))?;
        at += 2;
        let unhashed = body
            .get(at..at + unhashed_length)
            .ok_or(Error::BadPacket("a signature is cut short"))?;
        at += unhashed_length + 2;
        let mut rest = body
            .get(at..)
            .ok_or(Error::BadPacket("a signature is cut short"))?;
        let value = if matches!(algorithm, 1 | 3) {
            mpi(&mut rest)?.to_vec()
        } else {
            Vec::new()
        };
        let mut signature = Self {
            kind,
            algorithm,
            hash,
            hashed: hashed.to_vec(),
            created: None,
            expires_in: None,
            key_expires_in: None,
            issuer_id: None,
            issuer_fingerprint: None,
            flags: None,
            value,
        };
        // What counts is in the hashed area, which the signature covers. The unhashed area
        // may only say who signed, which is checked by the signature anyway.
        for (kind, data) in subpackets(hashed)? {
            match kind {
                2 => signature.created = be32(data),
                3 => signature.expires_in = be32(data),
                9 => signature.key_expires_in = be32(data),
                27 => signature.flags = data.first().copied(),
                16 if data.len() == 8 => signature.issuer_id = data.try_into().ok(),
                33 if data.len() == 21 && data[0] == 4 => {
                    signature.issuer_fingerprint = data[1..].try_into().ok();
                }
                _ => {}
            }
        }
        for (kind, data) in subpackets(unhashed)? {
            match kind {
                16 if data.len() == 8 && signature.issuer_id.is_none() => {
                    signature.issuer_id = data.try_into().ok();
                }
                33 if data.len() == 21
                    && data[0] == 4
                    && signature.issuer_fingerprint.is_none() =>
                {
                    signature.issuer_fingerprint = data[1..].try_into().ok();
                }
                _ => {}
            }
        }
        Ok(signature)
    }

    /// Whether the signature says `key` made it, or says nothing of who did.
    pub(super) fn issued_by(&self, key: &PublicKey) -> bool {
        match (self.issuer_fingerprint, self.issuer_id) {
            (Some(fingerprint), _) => fingerprint == key.fingerprint,
            (None, Some(id)) => id == key.key_id(),
            (None, None) => true,
        }
    }
}

/// Whether `key` made `signature` over `prefix` (the data, before the signature's own trailer).
pub(super) fn rsa_verifies(key: &PublicKey, signature: &Signature, prefix: &[u8]) -> bool {
    if !matches!(key.algorithm, 1 | 3) || !matches!(signature.algorithm, 1 | 3) {
        return false;
    }
    if key.n.is_empty() || key.e.is_empty() || signature.value.is_empty() {
        return false;
    }
    let parameters: &signature::RsaParameters = match signature.hash {
        8 => &signature::RSA_PKCS1_2048_8192_SHA256,
        9 => &signature::RSA_PKCS1_2048_8192_SHA384,
        10 => &signature::RSA_PKCS1_2048_8192_SHA512,
        // MD5, SHA-1 and RIPEMD are not trusted to say what was signed.
        _ => return false,
    };
    let Ok(hashed_length) = u16::try_from(signature.hashed.len()) else {
        return false;
    };
    let mut message = Vec::with_capacity(prefix.len() + signature.hashed.len() + 12);
    message.extend_from_slice(prefix);
    message.extend_from_slice(&[4, signature.kind, signature.algorithm, signature.hash]);
    message.extend_from_slice(&hashed_length.to_be_bytes());
    message.extend_from_slice(&signature.hashed);
    message.extend_from_slice(&[4, 0xFF]);
    let trailer = 6 + u32::from(hashed_length);
    message.extend_from_slice(&trailer.to_be_bytes());
    // The signature number is as long as the key's, with the zeros that were left off.
    let mut value = vec![0; key.n.len().saturating_sub(signature.value.len())];
    value.extend_from_slice(&signature.value);
    RsaPublicKeyComponents {
        n: &key.n[..],
        e: &key.e[..],
    }
    .verify(parameters, &message, &value)
    .is_ok()
}
