//! A strong password for a new sign-in: 20 characters from letters, digits and a few signs
//! every site takes, at least one of each kind, from the system's secure random numbers.
//! Letters and digits that look alike (l, I, O, 0, 1) are left out.

const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS: &[u8] = b"23456789";
const SIGNS: &[u8] = b"-_.!@#";
const LENGTH: usize = 20;

pub(crate) fn strong_password() -> Result<String, String> {
    let mut random = Random;
    let all: Vec<u8> = [LOWER, UPPER, DIGITS, SIGNS].concat();
    let mut characters = Vec::with_capacity(LENGTH);
    for kind in [LOWER, UPPER, DIGITS, SIGNS] {
        characters.push(kind[random.below(kind.len())?]);
    }
    while characters.len() < LENGTH {
        characters.push(all[random.below(all.len())?]);
    }
    for at in (1..characters.len()).rev() {
        let other = random.below(at + 1)?;
        characters.swap(at, other);
    }
    String::from_utf8(characters).map_err(|error| error.to_string())
}

#[derive(Default)]
struct Random;

impl Random {
    /// A number below `limit`, every one equally likely.
    fn below(&mut self, limit: usize) -> Result<usize, String> {
        let limit = u32::try_from(limit).map_err(|error| error.to_string())?;
        let fair = u32::MAX - u32::MAX % limit;
        loop {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes)
                .map_err(|error| format!("No secure random numbers: {error}"))?;
            let number = u32::from_le_bytes(bytes);
            if number < fair {
                return Ok((number % limit) as usize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strong_password_mixes_every_kind_and_differs_each_time() {
        let first = strong_password().unwrap();
        assert_eq!(first.len(), LENGTH);
        for kind in [LOWER, UPPER, DIGITS, SIGNS] {
            assert!(first.bytes().any(|byte| kind.contains(&byte)), "{first}");
        }
        assert!(
            first
                .bytes()
                .all(|byte| [LOWER, UPPER, DIGITS, SIGNS].concat().contains(&byte))
        );
        assert_ne!(first, strong_password().unwrap());
    }
}
