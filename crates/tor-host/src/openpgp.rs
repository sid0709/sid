//! Just enough OpenPGP to check a download: a detached RSA signature, made with a signing subkey of
//! a key whose fingerprint is pinned in Sid's code.
//!
//! The key is fetched at run time and trusted for one reason: its primary key's fingerprint is the
//! pinned one. Its signing subkeys are trusted because the primary key signed them (a binding
//! signature, checked), they may sign, they are not expired and nobody revoked them. The signature
//! over the data is checked with ring's RSA. Anything this does not read (other algorithms, other
//! versions) is refused or left out, never believed.

mod keyblock;
mod packet;
mod rsa;
#[cfg(test)]
mod tests;

use std::fmt;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::{
    digest,
    signature::{self, RsaPublicKeyComponents},
};

use keyblock::{key_block, signers};
use packet::{be32, mpi, packets, subpackets};
use rsa::{PublicKey, Signature, rsa_verifies};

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
