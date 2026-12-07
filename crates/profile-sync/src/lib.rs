//! Shared conversions between browser-core profiles and encrypted sync records.

pub mod bookmarks;

/// Only share web addresses without embedded credentials.
pub fn web_url(address: &str) -> bool {
    address.len() <= 4096
        && url::Url::parse(address).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

pub fn title(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect()
}
