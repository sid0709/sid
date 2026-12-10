//! What a sync of one collection or of all of them did.

use super::*;

/// What a sync of one collection did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollectionReport {
    /// Records the server sent.
    pub pulled: usize,
    /// Of those, how many were newer than the local copy and written.
    pub applied: usize,
    /// Of those, how many lost against a newer local copy.
    pub kept_local: usize,
    /// Local edits the server took.
    pub pushed: usize,
    /// Local edits the server already had a newer version of.
    pub stale: usize,
    /// Local edits the server refused: `(record id, code)`. `bad_timestamp` means this device's clock is ahead.
    pub rejected: Vec<(String, String)>,
    /// Records that did not open (wrong key, moved or altered by the server) and were skipped.
    pub undecryptable: usize,
    /// Records of a newer schema than this build knows, left alone.
    pub unsupported: usize,
    /// The server's copy of the collection had been erased: this device uploaded its own again.
    pub wiped: bool,
    /// Records removed here because other devices deleted them long ago.
    pub deleted_elsewhere: usize,
}

impl CollectionReport {
    /// Whether nothing at all happened.
    pub fn is_quiet(&self) -> bool {
        *self == Self::default()
    }

    pub fn clock_is_ahead(&self) -> bool {
        self.rejected
            .iter()
            .any(|(_, code)| code == "bad_timestamp")
    }
}

/// What one pass over the collections did.
#[derive(Debug, Default)]
pub struct SyncReport {
    pub collections: Vec<(Collection, CollectionReport)>,
    /// Collections that failed, with why. A network failure stops the pass, so only the first of those is here.
    pub errors: Vec<(Collection, Error)>,
}

impl SyncReport {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn first_error(&self) -> Option<&Error> {
        self.errors.first().map(|(_, error)| error)
    }

    pub fn report(&self, collection: Collection) -> Option<&CollectionReport> {
        self.collections
            .iter()
            .find(|(name, _)| *name == collection)
            .map(|(_, report)| report)
    }

    /// Records written locally across collections.
    pub fn applied(&self) -> usize {
        self.collections
            .iter()
            .map(|(_, report)| report.applied)
            .sum()
    }

    /// Edits the server took across collections.
    pub fn pushed(&self) -> usize {
        self.collections
            .iter()
            .map(|(_, report)| report.pushed)
            .sum()
    }
}
