//! Verification codes (TOTP, RFC 6238) from the setup key a site gives when two-step
//! verification is turned on: the key itself, in base32, or the `otpauth://totp/…` address
//! its QR code holds.

use std::time::{SystemTime, UNIX_EPOCH};

use ring::hmac;

/// What a setup key says: the secret, and how codes are made from it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Generator {
    secret: Vec<u8>,
    algorithm: Algorithm,
    digits: u32,
    period: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Algorithm {
    Sha1,
    Sha256,
    Sha512,
}

impl Drop for Generator {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.secret);
    }
}

impl Generator {
    /// Reads a base32 key or an `otpauth://totp/` address. `None` when it is neither, or the
    /// key is too short to be one.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut generator = Self {
            secret: Vec::new(),
            algorithm: Algorithm::Sha1,
            digits: 6,
            period: 30,
        };
        if text.to_ascii_lowercase().starts_with("otpauth://") {
            let url = url::Url::parse(text).ok()?;
            if url.host_str() != Some("totp") {
                return None;
            }
            for (key, value) in url.query_pairs() {
                match key.to_ascii_lowercase().as_str() {
                    "secret" => generator.secret = base32(&value)?,
                    "algorithm" => {
                        generator.algorithm = match value.to_ascii_uppercase().as_str() {
                            "SHA1" => Algorithm::Sha1,
                            "SHA256" => Algorithm::Sha256,
                            "SHA512" => Algorithm::Sha512,
                            _ => return None,
                        }
                    }
                    "digits" => {
                        generator.digits = value.parse().ok().filter(|d| (6..=8).contains(d))?
                    }
                    "period" => {
                        generator.period = value.parse().ok().filter(|p| (1..=300).contains(p))?
                    }
                    _ => {}
                }
            }
        } else {
            generator.secret = base32(text)?;
        }
        (generator.secret.len() >= 10).then_some(generator)
    }

    /// The code for the given Unix time.
    fn code_at(&self, unix_seconds: u64) -> String {
        let counter = (unix_seconds / self.period).to_be_bytes();
        let algorithm = match self.algorithm {
            Algorithm::Sha1 => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
            Algorithm::Sha256 => hmac::HMAC_SHA256,
            Algorithm::Sha512 => hmac::HMAC_SHA512,
        };
        let key = hmac::Key::new(algorithm, &self.secret);
        let tag = hmac::sign(&key, &counter);
        let digest = tag.as_ref();
        let offset = usize::from(digest[digest.len() - 1] & 0x0f);
        let value = u32::from_be_bytes([
            digest[offset] & 0x7f,
            digest[offset + 1],
            digest[offset + 2],
            digest[offset + 3],
        ]);
        let code = value % 10u32.pow(self.digits);
        format!("{code:0width$}", width = self.digits as usize)
    }

    /// The code now.
    pub(crate) fn code(&self) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        self.code_at(now)
    }
}

/// RFC 4648 base32, without padding or with it, in either case, spaces and dashes ignored.
fn base32(text: &str) -> Option<Vec<u8>> {
    let mut bits: u64 = 0;
    let mut count = 0;
    let mut out = Vec::new();
    for ch in text.chars() {
        let value = match ch.to_ascii_uppercase() {
            letter @ 'A'..='Z' => letter as u64 - 'A' as u64,
            digit @ '2'..='7' => digit as u64 - '2' as u64 + 26,
            ' ' | '-' | '=' => continue,
            _ => return None,
        };
        bits = (bits << 5) | value;
        count += 5;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_reads_as_sites_write_it() {
        assert_eq!(base32("MZXW6YTBOI======").unwrap(), b"foobar");
        assert_eq!(base32("mzxw 6ytb oi").unwrap(), b"foobar");
        assert!(base32("not base32!").is_none());
    }

    #[test]
    fn codes_match_the_rfc_6238_examples() {
        // The RFC's SHA-1 key, "12345678901234567890", in base32, with 8 digits.
        let generator = Generator::parse(
            "otpauth://totp/Example:ana?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8",
        )
        .unwrap();
        assert_eq!(generator.code_at(59), "94287082");
        assert_eq!(generator.code_at(1_111_111_109), "07081804");
        assert_eq!(generator.code_at(20_000_000_000), "65353130");
        let sha256 = Generator::parse(
            "otpauth://totp/x?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZA&digits=8&algorithm=SHA256",
        )
        .unwrap();
        assert_eq!(sha256.code_at(59), "46119246");
    }

    #[test]
    fn a_plain_key_gives_six_digits_every_thirty_seconds() {
        let generator = Generator::parse("GEZD GNBV GY3T QOJQ GEZD GNBV GY3T QOJQ").unwrap();
        assert_eq!(generator.code_at(59).len(), 6);
        assert_eq!(generator.code_at(60), generator.code_at(89));
        assert!(Generator::parse("ABC").is_none());
        assert!(Generator::parse("otpauth://hotp/x?secret=GEZDGNBVGY3TQOJQ").is_none());
    }
}
