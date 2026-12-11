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

use browser_core::TabId;
use engine_cef::{ActionSnapshot, Extension, ExtensionAction};
use gpui::RenderImage;
use image::{ImageReader, Limits};

/// How long the list is kept before it is read again.
const KEEP: Duration = Duration::from_secs(2);
/// How long to wait before asking the engine again for a page it had no buttons for.
const RETRY: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(crate) struct ExtensionBar {
    extensions: Vec<Extension>,
    read_at: Option<Instant>,
    icons: HashMap<PathBuf, Option<Arc<RenderImage>>>,
    actions: Actions,
    /// The extension installed since the list was read before, and when it was seen: the menu
    /// says it was added, as Chrome's bubble under its puzzle piece does.
    added: Option<(String, Instant)>,
    /// The menu is to open, once, to say so.
    announce: bool,
}

/// What Sid's own engine said about the buttons for the page in front: badge, title and the
/// picture an extension set for that page. Empty where the engine is stock CEF.
#[derive(Default)]
struct Actions {
    /// The tab the snapshot is for.
    tab: Option<TabId>,
    /// The engine's change counter when it was read.
    serial: Option<i32>,
    snapshot: Option<ActionSnapshot>,
    asked_at: Option<Instant>,
    /// The pictures extensions set for the page, decoded, by extension id, with a hash of the PNG
    /// they came from so that an unchanged one is not decoded again.
    pictures: HashMap<String, (u64, Option<Arc<RenderImage>>)>,
}

impl ExtensionBar {
    /// Whether the list is old enough to be read again.
    pub(crate) fn due(&self) -> bool {
        self.read_at.is_none_or(|at| at.elapsed() >= KEEP)
    }

    /// Replaces the list with a fresh one. True when the toolbar has something new to show.
    pub(crate) fn set(&mut self, extensions: Vec<Extension>) -> bool {
        let first = self.read_at.is_none();
        self.read_at = Some(Instant::now());
        let changed = !same(&self.extensions, &extensions);
        if changed {
            // One that was not there before, on a list read before: it was just installed.
            if !first
                && let Some(new) = extensions
                    .iter()
                    .find(|new| !self.extensions.iter().any(|old| old.id == new.id))
            {
                self.added = Some((new.id.clone(), Instant::now()));
                self.announce = true;
            }
            self.extensions = extensions;
        }
        changed
    }

    /// Whether the menu is to open to say an extension was added; asked once.
    pub(crate) fn take_announce(&mut self) -> bool {
        std::mem::take(&mut self.announce)
    }

    /// The extension added in the last two minutes, which the menu names at its top.
    pub(crate) fn just_added(&self) -> Option<&Extension> {
        let (id, at) = self.added.as_ref()?;
        (at.elapsed() < Duration::from_secs(120))
            .then(|| self.extensions.iter().find(|extension| extension.id == *id))
            .flatten()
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

    /// Whether the engine's buttons must be read again for tab `tab`: another tab is in front, the
    /// engine's counter moved, or the last read found nothing (the page may not have existed).
    pub(crate) fn actions_stale(&self, tab: TabId, serial: Option<i32>) -> bool {
        let actions = &self.actions;
        if actions.tab != Some(tab) || actions.serial != serial {
            return true;
        }
        actions.snapshot.is_none() && actions.asked_at.is_none_or(|at| at.elapsed() >= RETRY)
    }

    /// Takes a read of the engine's buttons for tab `tab`. True when the toolbar has something new
    /// to draw.
    pub(crate) fn set_actions(
        &mut self,
        tab: TabId,
        serial: Option<i32>,
        snapshot: Option<ActionSnapshot>,
    ) -> bool {
        let changed = self.actions.snapshot != snapshot;
        let mut pictures = HashMap::new();
        for action in snapshot.iter().flat_map(|snapshot| &snapshot.actions) {
            let Some(png) = &action.icon_png else {
                continue;
            };
            let hash = hash_of(png);
            let picture = match self.actions.pictures.remove(&action.id) {
                Some((kept, picture)) if kept == hash => picture,
                _ => decode_bytes(png.clone()),
            };
            pictures.insert(action.id.clone(), (hash, picture));
        }
        self.actions = Actions {
            tab: Some(tab),
            serial,
            snapshot,
            asked_at: Some(Instant::now()),
            pictures,
        };
        changed
    }

    /// Forgets what the engine said (stock CEF, a private window, no tab). True when the toolbar
    /// drew something of it.
    pub(crate) fn clear_actions(&mut self) -> bool {
        let had = self.actions.snapshot.is_some();
        self.actions = Actions::default();
        had
    }

    /// The engine's word on extension `id`'s button for the page in front.
    pub(crate) fn action(&self, id: &str) -> Option<&ExtensionAction> {
        self.actions.snapshot.as_ref()?.get(id)
    }

    /// The picture extension `id` set for the page in front, decoded.
    pub(crate) fn action_picture(&self, id: &str) -> Option<Arc<RenderImage>> {
        self.actions.pictures.get(id)?.1.clone()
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

fn hash_of(bytes: &[u8]) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// The picture in a file, as GPUI draws it.
fn decode(path: &Path) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(path)
        .ok()
        .filter(|bytes| bytes.len() < 4 << 20)?;
    decode_bytes(bytes)
}

/// The picture as GPUI draws it: small, and in the order of colours it wants.
fn decode_bytes(bytes: Vec<u8>) -> Option<Arc<RenderImage>> {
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
    fn an_extension_that_comes_after_the_first_reading_is_announced_once() {
        let mut bar = ExtensionBar::default();
        // The list as Sid starts: nothing is new.
        bar.set(vec![extension("alpha", false, 0)]);
        assert!(!bar.take_announce());
        assert!(bar.just_added().is_none());
        bar.set(vec![
            extension("alpha", false, 0),
            extension("beta", false, 0),
        ]);
        assert!(bar.take_announce());
        assert!(!bar.take_announce(), "announced once");
        assert_eq!(bar.just_added().map(|e| e.id.as_str()), Some("beta"));
        // One taken away is not announced.
        bar.set(vec![extension("beta", false, 0)]);
        assert!(!bar.take_announce());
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

    const ALPHA: &str = "abcdefghijklmnopabcdefghijklmnop";

    /// Two tabs that are not the same.
    fn two_tabs() -> (TabId, TabId) {
        let mut tabs = browser_core::Tabs::default();
        (tabs.open(String::new()), tabs.open(String::new()))
    }

    fn button(id: &str, badge: &str) -> ExtensionAction {
        ExtensionAction {
            id: id.into(),
            badge: badge.into(),
            visible: true,
            ..ExtensionAction::default()
        }
    }

    fn snapshot(actions: Vec<ExtensionAction>) -> Option<ActionSnapshot> {
        Some(ActionSnapshot { actions })
    }

    /// A real, tiny PNG (one pixel).
    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgba8(1, 1)
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn the_engines_buttons_are_read_again_for_another_tab_or_a_moved_counter_and_not_otherwise() {
        let mut bar = ExtensionBar::default();
        let (one, two) = two_tabs();
        // Nothing read yet.
        assert!(bar.actions_stale(one, Some(0)));
        assert!(bar.set_actions(one, Some(0), snapshot(vec![button(ALPHA, "3")])));
        assert!(!bar.actions_stale(one, Some(0)));
        // The counter moved, or another tab is in front.
        assert!(bar.actions_stale(one, Some(1)));
        assert!(bar.actions_stale(two, Some(0)));
        // The same snapshot again changes nothing to draw; a different badge does.
        assert!(!bar.set_actions(one, Some(1), snapshot(vec![button(ALPHA, "3")])));
        assert!(bar.set_actions(one, Some(2), snapshot(vec![button(ALPHA, "4")])));
        assert_eq!(bar.action(ALPHA).unwrap().badge, "4");
        assert!(bar.action("other").is_none());
    }

    #[test]
    fn a_page_the_engine_had_no_buttons_for_is_asked_again_soon_but_not_at_once() {
        let mut bar = ExtensionBar::default();
        let tab = two_tabs().0;
        assert!(
            !bar.set_actions(tab, Some(0), None),
            "nothing before, nothing now"
        );
        assert!(!bar.actions_stale(tab, Some(0)), "just asked");
        bar.actions.asked_at = Some(Instant::now() - RETRY * 2);
        assert!(bar.actions_stale(tab, Some(0)), "asked a while ago");
        // An empty snapshot is an answer, not a failure: it is not asked again.
        bar.set_actions(tab, Some(0), snapshot(Vec::new()));
        bar.actions.asked_at = Some(Instant::now() - RETRY * 2);
        assert!(!bar.actions_stale(tab, Some(0)));
    }

    #[test]
    fn clearing_forgets_the_engines_buttons_and_says_whether_any_were_drawn() {
        let mut bar = ExtensionBar::default();
        let tab = two_tabs().0;
        assert!(!bar.clear_actions());
        bar.set_actions(tab, Some(0), snapshot(vec![button(ALPHA, "")]));
        assert!(bar.clear_actions());
        assert!(bar.action(ALPHA).is_none());
        assert!(bar.actions_stale(tab, Some(0)));
        assert!(!bar.clear_actions());
    }

    #[test]
    fn a_picture_an_extension_set_is_decoded_once_and_dropped_with_its_button() {
        let mut bar = ExtensionBar::default();
        let tab = two_tabs().0;
        let with_picture = ExtensionAction {
            icon_png: Some(png()),
            ..button(ALPHA, "")
        };
        bar.set_actions(tab, Some(0), snapshot(vec![with_picture.clone()]));
        let first = bar.action_picture(ALPHA).expect("a real PNG decodes");
        bar.set_actions(tab, Some(1), snapshot(vec![with_picture]));
        let again = bar.action_picture(ALPHA).unwrap();
        assert!(
            Arc::ptr_eq(&first, &again),
            "an unchanged picture is not decoded again"
        );
        // Bytes that are not a picture give no picture, and a button without one gives none.
        let broken = ExtensionAction {
            icon_png: Some(b"not a picture".to_vec()),
            ..button(ALPHA, "")
        };
        bar.set_actions(tab, Some(2), snapshot(vec![broken]));
        assert!(bar.action_picture(ALPHA).is_none());
        bar.set_actions(tab, Some(3), snapshot(vec![button(ALPHA, "")]));
        assert!(bar.action_picture(ALPHA).is_none());
    }
}
