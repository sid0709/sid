//! Tor's start in four steps a person can follow, read from the percent Tor reports. Tor counts its
//! bootstrap in phases of its own (5 a first relay, 10 to 40 the directory, 45 to 75 the relays'
//! descriptors, 80 to 95 the first circuit, 100 done); these are the same phases, in words.

use crate::locale::t;

/// The steps, in order.
pub(crate) const STEPS: [&str; 4] = [
    "Reach the Tor network",
    "Get the list of relays",
    "Learn about the relays",
    "Build a private path",
];

/// Which of `STEPS` Tor is on at `percent`.
pub(crate) fn step(percent: u8) -> usize {
    match percent {
        0..=9 => 0,
        10..=44 => 1,
        45..=79 => 2,
        _ => 3,
    }
}

/// What the step means, in a sentence, in the person's language.
pub(crate) fn meaning(step: usize) -> &'static str {
    t(match step {
        0 => "Sid's Tor is reaching a first relay of the Tor network.",
        1 => "Tor is downloading the signed list of the network's relays.",
        2 => "Tor is reading what each relay offers, so that it can choose among them.",
        _ => {
            "Tor is building an encrypted path through three relays. Sites will see the last relay's address, not yours."
        }
    })
}

/// What being connected means, in a sentence.
pub(crate) fn connected_meaning() -> &'static str {
    t(
        "Each page this window opens goes through three Tor relays, and sites see the last one's address, not yours.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_percent_tor_reports_is_one_of_four_steps() {
        assert_eq!(step(0), 0);
        assert_eq!(step(5), 0);
        assert_eq!(step(10), 1);
        assert_eq!(step(30), 1);
        assert_eq!(step(45), 2);
        assert_eq!(step(75), 2);
        assert_eq!(step(80), 3);
        assert_eq!(step(95), 3);
        assert_eq!(step(100), 3);
        assert_eq!(STEPS.len(), 4);
    }
}
