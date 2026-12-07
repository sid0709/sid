//! How an import is done and what a profile and an archive hold.

/// What an import does with the data in the profile it lands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMode {
    /// Adds what the profile lacks, and keeps every setting the profile has changed.
    Merge,
    /// Takes the archive's library and settings in place of the profile's.
    Replace,
}

impl ImportMode {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "merge" => Some(Self::Merge),
            "replace" => Some(Self::Replace),
            _ => None,
        }
    }
}

/// What a profile holds of each kind of library data, and how much an archive has of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransferCounts {
    pub bookmarks: usize,
    pub history: usize,
    pub reading_list: usize,
    pub shortcuts: usize,
}
