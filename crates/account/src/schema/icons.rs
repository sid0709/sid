//! The icons of bookmarked sites.

use super::*;

/// Icons are padded up to a multiple of this, so that the size of a sealed one does not tell which
/// site's icon it is.
const BLOCK: usize = 4 * 1024;

/// The icon of a bookmarked page or site, so that a bookmark shows it on every device. Kept apart from the
/// bookmarks themselves: a Sid that does not know icons never reads this collection, so never rewrites or
/// removes what is in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteIconRecord {
    /// What the icon is of: a page or a site, as the desktop names it.
    pub key: String,
    /// The PNG, in standard base64.
    pub png: String,
    /// Spaces, and nothing else: see [`BLOCK`].
    #[serde(default)]
    pad: String,
}

impl SiteIconRecord {
    pub fn new(key: impl Into<String>, png: impl Into<String>) -> Self {
        let (key, png) = (key.into(), png.into());
        let length = key.len() + png.len();
        let pad = " ".repeat(length.next_multiple_of(BLOCK) - length);
        Self { key, png, pad }
    }
}

impl Schema for SiteIconRecord {
    const COLLECTION: Collection = Collection::SiteIcons;

    fn natural_key(&self) -> Option<String> {
        Some(self.key.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_of_different_sizes_are_one_size_when_sent() {
        let sent = |key: &str, png: usize| {
            serde_json::to_string(&SiteIconRecord::new(key, "A".repeat(png)))
                .unwrap()
                .len()
        };
        let small = sent("site a.example", 300);
        assert_eq!(small, sent("page https://a-longer.example/path", 3000));
        assert!(sent("site a.example", 6000) > small);
    }
}
