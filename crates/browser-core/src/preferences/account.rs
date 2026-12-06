//! Nonsecret choices for the profile's account and encrypted sync.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountPreferences {
    /// An empty address uses the build's default, if the build has one.
    pub server: String,
    /// An empty address uses the build's alias endpoint if configured.
    pub alias_server: String,
    /// Every collection starts off until the person enables it.
    pub sync: BTreeSet<String>,
}
