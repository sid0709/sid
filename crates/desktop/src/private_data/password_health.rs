//! What is wrong with a saved password, judged on this computer only: too short, among the
//! passwords everyone tries first, of one kind of character, or used for another site too.
//! Nothing is looked up in a breach list.

use std::collections::HashMap;

/// Passwords tried first by anyone guessing, lowercased.
const COMMON: &[&str] = &[
    "password",
    "password1",
    "password123",
    "123456",
    "1234567",
    "12345678",
    "123456789",
    "1234567890",
    "qwerty",
    "qwerty123",
    "qwertyuiop",
    "1q2w3e4r",
    "111111",
    "000000",
    "123123",
    "abc123",
    "iloveyou",
    "admin",
    "letmein",
    "welcome",
    "monkey",
    "dragon",
    "sunshine",
    "princess",
    "football",
    "baseball",
    "master",
    "shadow",
    "superman",
    "trustno1",
    "passw0rd",
    "asdfghjkl",
    "zaq12wsx",
];

/// Why a password is weak, if it is.
pub(crate) fn weakness(password: &str) -> Option<&'static str> {
    let length = password.chars().count();
    if COMMON.contains(&password.to_lowercase().as_str()) {
        return Some(crate::locale::t(
            "Weak password: one of the first ones guessed",
        ));
    }
    if length < 8 {
        return Some(crate::locale::t(
            "Weak password: shorter than 8 characters",
        ));
    }
    let one_kind = password.chars().all(|letter| letter.is_ascii_digit())
        || password.chars().all(|letter| letter.is_ascii_lowercase())
        || password.chars().all(|letter| letter.is_ascii_uppercase());
    (one_kind && length < 12).then(|| crate::locale::t("Weak password: one kind of character"))
}

/// The warning for each saved sign-in that has one, by its id: weak, or used for another
/// site's sign-in too.
pub(crate) fn warnings(logins: &[(String, &str)]) -> HashMap<String, String> {
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for (_, password) in logins {
        *uses.entry(password).or_default() += 1;
    }
    logins
        .iter()
        .filter_map(|(id, password)| {
            let breached = super::breaches::is_breached(password)
                .then(|| crate::locale::t("Found in a data breach: change it").to_owned());
            let warning = breached
                .or_else(|| weakness(password).map(str::to_owned))
                .or_else(|| {
                    let others = uses[password] - 1;
                    (others > 0).then(|| match others {
                        1 => crate::locale::t("Reused: another saved sign-in has this password")
                            .to_owned(),
                        count => crate::locale::phrase(
                            "Reused: {} other saved sign-ins have this password",
                            &[&count],
                        ),
                    })
                })?;
            Some((id.clone(), warning))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{warnings, weakness};

    #[test]
    fn weak_passwords_are_named() {
        assert!(weakness("Password").is_some());
        assert!(weakness("x7#kQ").is_some());
        assert!(weakness("12345678901").is_some());
        assert!(weakness("abcdefghij").is_some());
        assert_eq!(weakness("correct-horse-battery"), None);
        assert_eq!(weakness("Tr0ub4dor&3x"), None);
    }

    #[test]
    fn a_password_on_two_sites_is_reused() {
        let found = warnings(&[
            ("a".into(), "correct-horse-battery"),
            ("b".into(), "correct-horse-battery"),
            ("c".into(), "another-long-phrase-9"),
            ("d".into(), "short"),
        ]);
        assert!(found["a"].starts_with("Reused"));
        assert!(found["b"].starts_with("Reused"));
        assert!(!found.contains_key("c"));
        assert!(found["d"].starts_with("Weak"));
    }
}
