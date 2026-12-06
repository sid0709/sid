//! Just enough OpenPGP to check a download: a detached RSA signature, made with a signing subkey of
//! a key whose fingerprint is pinned in Sid's code.
//!
//! The key is fetched at run time and trusted for one reason: its primary key's fingerprint is the
//! pinned one. Its signing subkeys are trusted because the primary key signed them (a binding
//! signature, checked), they may sign, they are not expired and nobody revoked them. The signature
//! over the data is checked with ring's RSA. Anything this does not read (other algorithms, other
//! versions) is refused or left out, never believed.

use std::fmt;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::{
    digest,
    signature::{self, RsaPublicKeyComponents},
};

/// How far in the future a signature may say it was made, for clocks that differ a little.
const SKEW: u64 = 300;

/// Why a signature was not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Not text in the form OpenPGP is sent as.
    BadArmor,
    /// Bytes that are not OpenPGP packets.
    BadPacket(&'static str),
    /// OpenPGP that is valid but not something this reads.
    Unsupported(&'static str),
    /// The key is not the pinned one. The fingerprint found is given.
    WrongKey(String),
    /// The pinned key was revoked.
    RevokedKey,
    /// No key of the pinned one's may sign, as of now.
    NoSigningKey,
    /// The signature is not the data's.
    BadSignature,
    /// The signature says it was made after now.
    FromTheFuture,
    /// The signature ran out.
    SignatureExpired,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadArmor => formatter.write_str("it is not an OpenPGP block"),
            Self::BadPacket(why) => write!(formatter, "it is not valid OpenPGP ({why})"),
            Self::Unsupported(what) => write!(formatter, "it uses {what}, which Sid does not read"),
            Self::WrongKey(found) => {
                write!(formatter, "the key is {found}, not the one Sid trusts")
            }
            Self::RevokedKey => formatter.write_str("the signing key was revoked"),
            Self::NoSigningKey => {
                formatter.write_str("the key has no signing subkey that is valid now")
            }
            Self::BadSignature => formatter.write_str("the signature does not match the file"),
            Self::FromTheFuture => formatter.write_str("the signature is dated in the future"),
            Self::SignatureExpired => formatter.write_str("the signature has expired"),
        }
    }
}

impl std::error::Error for Error {}

/// A fingerprint as it is compared: its hex digits, upper case, with no spaces.
pub fn normalize_fingerprint(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_hexdigit)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

/// The bytes inside an ASCII armor block.
pub fn dearmor(text: &str) -> Result<Vec<u8>, Error> {
    let mut lines = text.lines().map(str::trim);
    if !lines.any(|line| line.starts_with("-----BEGIN PGP ")) {
        return Err(Error::BadArmor);
    }
    // Armor headers (Version, Comment) end at the first empty line.
    if !lines.by_ref().any(str::is_empty) {
        return Err(Error::BadArmor);
    }
    let mut body = String::new();
    let mut ended = false;
    for line in lines {
        if line.starts_with("-----END PGP ") {
            ended = true;
            break;
        }
        // The checksum line: authenticated by the signatures anyway.
        if line.starts_with('=') {
            continue;
        }
        body.push_str(line);
    }
    if !ended {
        return Err(Error::BadArmor);
    }
    STANDARD
        .decode(body.as_bytes())
        .map_err(|_| Error::BadArmor)
}

struct Packet<'a> {
    tag: u8,
    body: &'a [u8],
}

fn packets(data: &[u8]) -> Result<Vec<Packet<'_>>, Error> {
    let mut found = Vec::new();
    let mut at = 0;
    let take = |at: &mut usize, count: usize| -> Result<&[u8], Error> {
        let end = at
            .checked_add(count)
            .filter(|end| *end <= data.len())
            .ok_or(Error::BadPacket("cut short"))?;
        let bytes = &data[*at..end];
        *at = end;
        Ok(bytes)
    };
    while at < data.len() {
        let first = take(&mut at, 1)?[0];
        if first & 0x80 == 0 {
            return Err(Error::BadPacket("not a packet header"));
        }
        let (tag, length) = if first & 0x40 != 0 {
            let tag = first & 0x3F;
            let first_length = take(&mut at, 1)?[0] as usize;
            let length = match first_length {
                0..=191 => first_length,
                192..=223 => {
                    let second = take(&mut at, 1)?[0] as usize;
                    ((first_length - 192) << 8) + second + 192
                }
                255 => {
                    let bytes = take(&mut at, 4)?;
                    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
                }
                _ => return Err(Error::Unsupported("a packet of partial length")),
            };
            (tag, length)
        } else {
            let tag = (first >> 2) & 0x0F;
            let length = match first & 3 {
                0 => take(&mut at, 1)?[0] as usize,
                1 => {
                    let bytes = take(&mut at, 2)?;
                    usize::from(u16::from_be_bytes([bytes[0], bytes[1]]))
                }
                2 => {
                    let bytes = take(&mut at, 4)?;
                    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
                }
                _ => return Err(Error::Unsupported("a packet of no set length")),
            };
            (tag, length)
        };
        found.push(Packet {
            tag,
            body: take(&mut at, length)?,
        });
    }
    Ok(found)
}

/// A multiprecision integer: its bytes with no leading zero.
fn mpi<'a>(data: &mut &'a [u8]) -> Result<&'a [u8], Error> {
    if data.len() < 2 {
        return Err(Error::BadPacket("a number is cut short"));
    }
    let bits = usize::from(u16::from_be_bytes([data[0], data[1]]));
    let length = bits.div_ceil(8);
    if data.len() < 2 + length {
        return Err(Error::BadPacket("a number is cut short"));
    }
    let number = &data[2..2 + length];
    *data = &data[2 + length..];
    let zeros = number.iter().take_while(|byte| **byte == 0).count();
    Ok(&number[zeros..])
}

#[derive(Clone, Debug)]
struct PublicKey {
    created: u32,
    algorithm: u8,
    n: Vec<u8>,
    e: Vec<u8>,
    fingerprint: [u8; 20],
    body: Vec<u8>,
}

impl PublicKey {
    fn parse(body: &[u8]) -> Result<Self, Error> {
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
struct Signature {
    kind: u8,
    algorithm: u8,
    hash: u8,
    hashed: Vec<u8>,
    created: Option<u32>,
    expires_in: Option<u32>,
    key_expires_in: Option<u32>,
    issuer_id: Option<[u8; 8]>,
    issuer_fingerprint: Option<[u8; 20]>,
    flags: Option<u8>,
    value: Vec<u8>,
}

/// The subpackets of an area: their type (without the critical bit) and data.
fn subpackets(mut area: &[u8]) -> Result<Vec<(u8, &[u8])>, Error> {
    let mut found = Vec::new();
    while !area.is_empty() {
        let (length, header): (usize, usize) = match area[0] {
            first @ 0..=191 => (usize::from(first), 1),
            first @ 192..=254 => {
                let second = *area
                    .get(1)
                    .ok_or(Error::BadPacket("a subpacket is cut short"))?;
                (
                    ((usize::from(first) - 192) << 8) + usize::from(second) + 192,
                    2,
                )
            }
            255 => {
                let bytes = area
                    .get(1..5)
                    .ok_or(Error::BadPacket("a subpacket is cut short"))?;
                (
                    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize,
                    5,
                )
            }
        };
        let end = header
            .checked_add(length)
            .filter(|end| *end <= area.len() && length > 0)
            .ok_or(Error::BadPacket("a subpacket is cut short"))?;
        found.push((area[header] & 0x7F, &area[header + 1..end]));
        area = &area[end..];
    }
    Ok(found)
}

fn be32(data: &[u8]) -> Option<u32> {
    (data.len() == 4).then(|| u32::from_be_bytes([data[0], data[1], data[2], data[3]]))
}

impl Signature {
    fn parse(body: &[u8]) -> Result<Self, Error> {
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
    fn issued_by(&self, key: &PublicKey) -> bool {
        match (self.issuer_fingerprint, self.issuer_id) {
            (Some(fingerprint), _) => fingerprint == key.fingerprint,
            (None, Some(id)) => id == key.key_id(),
            (None, None) => true,
        }
    }
}

/// Whether `key` made `signature` over `prefix` (the data, before the signature's own trailer).
fn rsa_verifies(key: &PublicKey, signature: &Signature, prefix: &[u8]) -> bool {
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

struct Subkey {
    key: PublicKey,
    signatures: Vec<Signature>,
}

struct KeyBlock {
    primary: PublicKey,
    primary_signatures: Vec<Signature>,
    subkeys: Vec<Subkey>,
}

enum Section {
    Primary,
    UserId,
    Subkey,
}

fn key_block(data: &[u8]) -> Result<KeyBlock, Error> {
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
fn signers(block: &KeyBlock, now: u64) -> Result<Vec<&PublicKey>, Error> {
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

/// Checks that `signature` (ASCII armor) is the pinned key's signature over `data`. `key` is the
/// public key block (ASCII armor), `pinned` the fingerprint its primary key must have, and `now`
/// the time in seconds since 1970.
pub fn verify_detached(
    key: &str,
    signature: &str,
    data: &[u8],
    pinned: &str,
    now: u64,
) -> Result<(), Error> {
    let block = key_block(&dearmor(key)?)?;
    if normalize_fingerprint(pinned) != hex(&block.primary.fingerprint) {
        return Err(Error::WrongKey(hex(&block.primary.fingerprint)));
    }
    let bytes = dearmor(signature)?;
    let packets = packets(&bytes)?;
    let [packet] = packets.as_slice() else {
        return Err(Error::BadPacket("a signature file holds one signature"));
    };
    if packet.tag != 2 {
        return Err(Error::BadPacket("it is not a signature"));
    }
    let signature = Signature::parse(packet.body)?;
    // A binary document's signature.
    if signature.kind != 0x00 {
        return Err(Error::Unsupported("a signature of text"));
    }
    if !matches!(signature.algorithm, 1 | 3) {
        return Err(Error::Unsupported("a signature that is not RSA"));
    }
    let created = u64::from(
        signature
            .created
            .ok_or(Error::BadPacket("the signature has no date"))?,
    );
    if created > now + SKEW {
        return Err(Error::FromTheFuture);
    }
    if let Some(seconds) = signature.expires_in.filter(|seconds| *seconds > 0)
        && created + u64::from(seconds) <= now
    {
        return Err(Error::SignatureExpired);
    }
    let candidates: Vec<&PublicKey> = signers(&block, now)?
        .into_iter()
        .filter(|key| signature.issued_by(key))
        .collect();
    if candidates.is_empty() {
        return Err(Error::NoSigningKey);
    }
    if candidates
        .into_iter()
        .any(|key| rsa_verifies(key, &signature, data))
    {
        Ok(())
    } else {
        Err(Error::BadSignature)
    }
}

/// The SHA-256 of some bytes, as lower case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    digest::digest(&digest::SHA256, data)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    //! The fixtures are throwaway keys made with GnuPG (RSA 3072, one primary key that only
    //! certifies and three signing subkeys: one without end, one that ends two days after it was
    //! made, one that was revoked), made at 2024-01-01 12:00 UTC; the signatures are from 13:00.
    use super::*;

    const KEY: &str = include_str!("../tests/fixtures/key.asc");
    const KEY_BEFORE_REVOCATION: &str = include_str!("../tests/fixtures/key.before-revocation.asc");
    const OTHER: &str = include_str!("../tests/fixtures/other.asc");
    const DATA: &[u8] = include_bytes!("../tests/fixtures/data.bin");
    const SHA512: &str = include_str!("../tests/fixtures/data.sha512.asc");
    const SHA256: &str = include_str!("../tests/fixtures/data.sha256.asc");
    const EXPIRING: &str = include_str!("../tests/fixtures/data.expiring.asc");
    const REVOKED: &str = include_str!("../tests/fixtures/data.revoked.asc");
    const FINGERPRINT: &str = include_str!("../tests/fixtures/fingerprint.txt");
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
}
