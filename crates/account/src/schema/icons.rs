//! The icons of bookmarked sites.

use super::*;

/// The icon of a bookmarked page or site, so that a bookmark shows it on every device. Kept apart from the
/// bookmarks themselves: a Sid that does not know icons never reads this collection, so never rewrites or
/// removes what is in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteIconRecord {
    /// What the icon is of: a page or a site, as the desktop names it.
    pub key: String,
    /// The PNG, in standard base64.
    pub png: String,
}

impl Schema for SiteIconRecord {
    const COLLECTION: Collection = Collection::SiteIcons;

    fn natural_key(&self) -> Option<String> {
        Some(self.key.clone())
    }
}
