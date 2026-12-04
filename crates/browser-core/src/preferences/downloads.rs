use std::path::Path;

use crate::DownloadPreferences;

pub const AUTOMATIC_DOWNLOAD_TYPES: &[(&str, &str)] = &[
    ("pdf", "PDF"),
    ("png", "PNG image"),
    ("jpg", "JPEG image (.jpg)"),
    ("jpeg", "JPEG image (.jpeg)"),
    ("gif", "GIF image"),
    ("webp", "WebP image"),
    ("txt", "Plain text"),
];

impl DownloadPreferences {
    pub fn opens_automatically(&self, path: &Path) -> bool {
        automatic_download_type(path)
            .is_some_and(|extension| self.auto_open_types.contains(extension))
    }
}

pub fn automatic_download_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?;
    AUTOMATIC_DOWNLOAD_TYPES
        .iter()
        .find_map(|(allowed, _)| allowed.eq_ignore_ascii_case(extension).then_some(*allowed))
}
