use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub(crate) struct Card {
    name: String,
    number: String,
    month: u8,
    year: u16,
}

impl Card {
    pub(crate) fn new(name: &str, number: &str, month: &str, year: &str) -> Option<Self> {
        let number: String = number
            .chars()
            .filter(|ch| !matches!(ch, ' ' | '-'))
            .collect();
        let month = month
            .parse::<u8>()
            .ok()
            .filter(|month| (1..=12).contains(month))?;
        let year = year
            .parse::<u16>()
            .ok()
            .filter(|year| (2000..=2199).contains(year))?;
        let name = name.trim();
        if name.is_empty() || name.len() > 150 || !valid_number(&number) {
            return None;
        }
        Some(Self {
            name: name.into(),
            number,
            month,
            year,
        })
    }

    pub(crate) fn label(&self) -> String {
        let n = self.number.len().saturating_sub(4);
        format!(
            "{} · •••• {}",
            self.name,
            self.number.get(n..).unwrap_or("")
        )
    }

    pub(crate) fn expiry(&self) -> String {
        format!("{:02}/{}", self.month, self.year)
    }

    pub(super) fn form_values(&self) -> BTreeMap<String, String> {
        BTreeMap::from([
            ("cc-name".into(), self.name.clone()),
            ("cc-number".into(), self.number.clone()),
            (
                "cc-exp".into(),
                format!("{:02}/{:02}", self.month, self.year % 100),
            ),
            ("cc-exp-month".into(), format!("{:02}", self.month)),
            ("cc-exp-year".into(), self.year.to_string()),
        ])
    }
}

fn valid_number(number: &str) -> bool {
    if !(12..=19).contains(&number.len()) || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let checksum: u8 = number
        .bytes()
        .rev()
        .enumerate()
        .map(|(index, byte)| {
            let digit = byte - b'0';
            match (index % 2, digit) {
                (0, _) => digit,
                (_, 5..) => 2 * digit - 9,
                _ => 2 * digit,
            }
        })
        .sum();
    checksum != 0 && checksum.is_multiple_of(10)
}

impl Drop for Card {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.number);
    }
}
