//! The list of dangerous addresses, kept as hashes, and how a feed is read into it.

use super::*;

/// A line of a feed longer than this is not an address.
pub(super) const LINE_LIMIT: usize = 4_096;

/// The addresses of the feeds, as hashes: eight bytes each, sorted. A feed of tens of thousands
/// of addresses takes a few hundred kilobytes, and a lookup is a handful of binary searches.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ThreatList {
    pub(super) entries: Vec<u64>,
}

impl fmt::Debug for ThreatList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThreatList")
            .field("entries", &self.entries.len())
            .finish()
    }
}

impl ThreatList {
    /// The list of feeds, each a text of one address a line and what its addresses are. Lines
    /// that are blank, comments (`#`), or not a web address are skipped.
    pub fn from_feeds<'a>(feeds: impl IntoIterator<Item = (&'a str, Threat)>) -> Self {
        let mut entries = Vec::new();
        for (text, threat) in feeds {
            entries.extend(feed_entries(text, threat));
        }
        entries.sort_unstable();
        entries.dedup();
        entries.shrink_to_fit();
        Self { entries }
    }

    /// How many addresses the list holds.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// What `address` is known for, when the list has it or a site, folder or file above it.
    /// Only web addresses are looked up, and never those of this computer or its network.
    pub fn lookup(&self, address: &str) -> Option<Threat> {
        if self.entries.is_empty() {
            return None;
        }
        let parts = parts(address)?;
        if is_local(&parts) {
            return None;
        }
        let mut found = None;
        for expression in expressions(&parts) {
            let probe = hash(&expression) & !1;
            let first = self.entries.partition_point(|entry| *entry < probe);
            for entry in self.entries[first..]
                .iter()
                .take_while(|entry| **entry & !1 == probe)
            {
                if entry & 1 == Threat::Malware.bit() {
                    return Some(Threat::Malware);
                }
                found = Some(Threat::Phishing);
            }
        }
        found
    }
}

/// The hashes of a feed's addresses, with the kind in the lowest bit.
pub(super) fn feed_entries(text: &str, threat: Threat) -> impl Iterator<Item = u64> + '_ {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(move |line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.len() > LINE_LIMIT {
                return None;
            }
            let token = line.split_whitespace().next()?;
            // A line may be a bare `host/path`.
            let address = if token.contains("://") {
                Cow::Borrowed(token)
            } else {
                Cow::Owned(format!("http://{token}"))
            };
            let parts = parts(&address)?;
            if is_local(&parts) {
                return None;
            }
            Some((hash(&entry_expression(&parts)) & !1) | threat.bit())
        })
}
