//! What a dangerous address is known for.

use super::*;

/// What a dangerous address is known for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threat {
    /// A page that pretends to be another to get passwords, payment details or other secrets.
    Phishing,
    /// A page or file that spreads harmful software.
    Malware,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreatSource {
    #[default]
    PublicFeeds,
    WebRisk {
        expires_at: u64,
    },
}

impl Threat {
    pub fn key(self) -> &'static str {
        match self {
            Self::Phishing => "phishing",
            Self::Malware => "malware",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "phishing" => Some(Self::Phishing),
            "malware" => Some(Self::Malware),
            _ => None,
        }
    }

    /// The lowest bit of a hash in the list: which kind of entry it is.
    fn bit(self) -> u64 {
        match self {
            Self::Phishing => 0,
            Self::Malware => 1,
        }
    }
}
