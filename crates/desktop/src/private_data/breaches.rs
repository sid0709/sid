//! Breached passwords, looked up in Have I Been Pwned's Pwned Passwords range API when the
//! person asks. Only the first five characters of each password's SHA-1 hash leave the
//! computer; the padded answer lists every breached hash with that start, and the match is
//! made here. What was found lasts until Sid quits.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};

use ring::digest;

const RANGE: &str = "https://api.pwnedpasswords.com/range/";

static BREACHED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn sha1_hex(password: &str) -> String {
    digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, password.as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect()
}

/// Whether the last check found the password in a breach.
pub(crate) fn is_breached(password: &str) -> bool {
    BREACHED
        .lock()
        .is_ok_and(|breached| breached.contains(&sha1_hex(password)))
}

/// The breached suffixes of an answer: `SUFFIX:COUNT` lines, padding having a count of 0.
fn suffixes(body: &str) -> BTreeSet<String> {
    body.lines()
        .filter_map(|line| {
            let (suffix, count) = line.trim().split_once(':')?;
            (count.trim().parse::<u64>().ok()? > 0).then(|| suffix.trim().to_ascii_uppercase())
        })
        .collect()
}

/// Looks the passwords up, through `agent`. Answers how many of them were found.
pub(crate) fn check(agent: &ureq::Agent, passwords: &[String]) -> Result<usize, String> {
    let mut by_prefix: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for password in passwords {
        let hash = sha1_hex(password);
        by_prefix
            .entry(hash[..5].to_owned())
            .or_default()
            .push(hash);
    }
    let mut found = BTreeSet::new();
    for (prefix, hashes) in by_prefix {
        let body = agent
            .get(&format!("{RANGE}{prefix}"))
            .header("Add-Padding", "true")
            .call()
            .map_err(|error| format!("Have I Been Pwned could not be reached: {error}"))?
            .body_mut()
            .read_to_string()
            .map_err(|error| format!("Have I Been Pwned's answer could not be read: {error}"))?;
        let breached = suffixes(&body);
        found.extend(
            hashes
                .into_iter()
                .filter(|hash| breached.contains(&hash[5..])),
        );
    }
    let count = passwords
        .iter()
        .filter(|password| found.contains(&sha1_hex(password)))
        .count();
    if let Ok(mut breached) = BREACHED.lock() {
        breached.extend(found);
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_upper_case_hex() {
        assert_eq!(
            sha1_hex("password"),
            "5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8"
        );
    }

    #[test]
    fn padding_is_not_a_breach() {
        let body = "1E4C9B93F3F0682250B6CF8331B7EE68FD8:9545824\r\n0018A45C4D1DEF81644B54AB7F969B88D65:0\r\n";
        let found = suffixes(body);
        assert!(found.contains("1E4C9B93F3F0682250B6CF8331B7EE68FD8"));
        assert!(!found.contains("0018A45C4D1DEF81644B54AB7F969B88D65"));
    }
}
