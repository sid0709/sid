//! What the toolbar knows of the profile's extensions: the list read from Chromium's preferences,
//! which changes rarely, kept for a moment so that drawing the toolbar does not read it each frame,
//! and the icons of the extensions, decoded once.

use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use engine_cef::Extension;
use gpui::RenderImage;
use image::{ImageReader, Limits};

/// How long the list is kept before it is read again.
const KEEP: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct ExtensionBar {
    extensions: Vec<Extension>,
    read_at: Option<Instant>,
    icons: HashMap<PathBuf, Option<Arc<RenderImage>>>,
}

impl ExtensionBar {
    /// Whether the list is old enough to be read again.
    pub(crate) fn due(&self) -> bool {
        self.read_at.is_none_or(|at| at.elapsed() >= KEEP)
    }

    /// Replaces the list with a fresh one. True when the toolbar has something new to show.
    pub(crate) fn set(&mut self, extensions: Vec<Extension>) -> bool {
        self.read_at = Some(Instant::now());
        let changed = !same(&self.extensions, &extensions);
        if changed {
            self.extensions = extensions;
        }
        changed
    }

    /// Every installed extension, by name.
    pub(crate) fn all(&self) -> &[Extension] {
        &self.extensions
    }

    /// The extensions with a button on the toolbar: pinned, on, and with a button to press, in the
    /// order they were pinned.
    pub(crate) fn pinned(&self) -> Vec<&Extension> {
        pinned_in_order(&self.extensions)
    }

    /// The extension's icon as it was decoded; none when it has no readable picture.
    pub(crate) fn icon(&self, path: &Path) -> Option<Arc<RenderImage>> {
        self.icons.get(path).cloned().flatten()
    }

    /// Decodes the icons of the extensions in the list that are not decoded yet.
    pub(crate) fn load_icons(&mut self) {
        for path in self
            .extensions
            .iter()
            .filter_map(|extension| extension.icon.clone())
        {
            self.icons
                .entry(path.clone())
                .or_insert_with(|| decode(&path));
        }
    }
}

/// The pinned extensions that have a button, in the order of the toolbar.
fn pinned_in_order(extensions: &[Extension]) -> Vec<&Extension> {
    let mut pinned: Vec<&Extension> = extensions
        .iter()
        .filter(|extension| extension.pinned && extension.enabled && extension.has_action)
        .collect();
    pinned.sort_by_key(|extension| extension.pin_position);
    pinned
}

/// Whether two lists say the same to the toolbar.
fn same(left: &[Extension], right: &[Extension]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(a, b)| {
            a.id == b.id
                && a.name == b.name
                && a.enabled == b.enabled
                && a.pinned == b.pinned
                && a.pin_position == b.pin_position
                && a.has_action == b.has_action
                && a.icon == b.icon
                && a.popup == b.popup
                && a.version == b.version
        })
}

/// The picture as GPUI draws it: small, and in the order of colours it wants.
fn decode(path: &Path) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(path)
        .ok()
        .filter(|bytes| bytes.len() < 4 << 20)?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let mut pixels = reader.decode().ok()?.thumbnail(64, 64).to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extension(id: &str, pinned: bool, position: usize) -> Extension {
        Extension {
            id: id.into(),
            name: id.into(),
            enabled: true,
            pinned,
            pin_position: position,
            has_action: true,
            ..Extension::default()
        }
    }

    #[test]
    fn the_toolbar_shows_pinned_extensions_in_the_order_they_were_pinned() {
        let list = [
            extension("alpha", true, 1),
            extension("beta", false, 0),
            extension("gamma", true, 0),
        ];
        let ids: Vec<&str> = pinned_in_order(&list)
            .iter()
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(ids, ["gamma", "alpha"]);
    }

    #[test]
    fn an_extension_that_is_off_or_has_no_button_is_not_on_the_toolbar() {
        let mut off = extension("off", true, 0);
        off.enabled = false;
        let mut quiet = extension("quiet", true, 1);
        quiet.has_action = false;
        assert!(pinned_in_order(&[off, quiet]).is_empty());
    }

    #[test]
    fn a_new_list_that_says_the_same_changes_nothing() {
        let mut bar = ExtensionBar::default();
        assert!(bar.due());
        assert!(bar.set(vec![extension("a", true, 0)]));
        assert!(!bar.due());
        assert!(!bar.set(vec![extension("a", true, 0)]));
        assert!(bar.set(vec![extension("a", false, 0)]));
        assert_eq!(bar.all().len(), 1);
    }

    #[test]
    fn a_missing_or_broken_picture_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let broken = dir.path().join("broken.png");
        std::fs::write(&broken, b"not a picture").unwrap();
        let mut bar = ExtensionBar::default();
        let mut with_icon = extension("a", true, 0);
        with_icon.icon = Some(broken.clone());
        let mut missing = extension("b", true, 1);
        missing.icon = Some(PathBuf::from("/nonexistent/icon.png"));
        bar.set(vec![with_icon, missing]);
        bar.load_icons();
        assert!(bar.icon(&broken).is_none());
        assert!(bar.icon(Path::new("/nonexistent/icon.png")).is_none());
        assert!(bar.icon(Path::new("/never/asked.png")).is_none());
    }
}
