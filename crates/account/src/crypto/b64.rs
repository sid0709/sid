//! Base64url without padding, the only binary text form of the protocol (section 2).

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};

use crate::error::{Error, Result};

/// `bytes` as base64url without padding.
pub fn encode(bytes: impl AsRef<[u8]>) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Strict decoding: the URL-safe alphabet only, no padding, no whitespace.
pub fn decode(text: &str) -> Result<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| Error::Invalid("not base64url"))
}

/// Decodes exactly `N` bytes.
pub fn decode_fixed<const N: usize>(text: &str) -> Result<[u8; N]> {
    decode(text)?
        .try_into()
        .map_err(|_| Error::Invalid("wrong length"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_and_the_standard_alphabet_are_refused() {
        assert_eq!(encode([251, 255]), "-_8");
        assert_eq!(decode("-_8").unwrap(), vec![251, 255]);
        assert!(decode("+/8=").is_err());
        assert!(decode("-_8=").is_err());
        assert!(decode("-_ 8").is_err());
        assert!(decode_fixed::<4>("-_8").is_err());
        assert_eq!(decode_fixed::<2>("-_8").unwrap(), [251, 255]);
    }
}
