//! Identifiers for what this module writes. They are derived from what is written, so a call
//! that is made again finds the blocks of the first one instead of creating new ones.

use ring::digest::{Context, SHA256};

const COLUMN_ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The SHA-256 of `parts`. Each part is length-prefixed, so ("ab", "c") and ("a", "bc") differ.
fn digest(parts: &[&str]) -> [u8; 32] {
    let mut context = Context::new(&SHA256);
    for part in parts {
        context.update(&(part.len() as u64).to_be_bytes());
        context.update(part.as_bytes());
    }
    let mut hash = [0u8; 32];
    hash.copy_from_slice(context.finish().as_ref());
    hash
}

/// A version 4 shaped, lowercase, dashed UUID that is a pure function of `parts`.
pub(super) fn derive_id(parts: &[&str]) -> String {
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest(parts)[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// The short id of a table column, which Notion keeps as four characters.
pub(super) fn column_id(table: &str, index: usize) -> String {
    let hash = digest(&["column", table, &index.to_string()]);
    hash[..4]
        .iter()
        .map(|byte| COLUMN_ALPHABET[usize::from(*byte) % COLUMN_ALPHABET.len()] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_dashed_and_depend_on_every_part() {
        let first = derive_id(&["page", "parent", "Title", "body"]);
        assert_eq!(first, derive_id(&["page", "parent", "Title", "body"]));
        assert_ne!(first, derive_id(&["page", "parent", "Title", "body2"]));
        assert_ne!(derive_id(&["ab", "c"]), derive_id(&["a", "bc"]));
        let bytes = first.as_bytes();
        assert_eq!(first.len(), 36);
        assert!([8, 13, 18, 23].iter().all(|at| bytes[*at] == b'-'));
        assert_eq!(bytes[14], b'4');
        assert!(matches!(bytes[19], b'8' | b'9' | b'a' | b'b'));
        assert_eq!(column_id("t", 0).len(), 4);
        assert_ne!(column_id("t", 0), column_id("t", 1));
    }
}
