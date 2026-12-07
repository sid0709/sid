//! What the tray shows, and the checks and conversions that need no D-Bus.

use std::collections::HashSet;

use crate::{Error, Result};

/// The largest id of a menu item. Separators are given ids above it, so no item's id can be one
/// (dbusmenu ids are 32-bit signed integers, and zero is the menu's root).
pub(crate) const MAX_ITEM_ID: u32 = 0x3FFF_FFFF;
/// The id of the first separator; the next ones follow in the order of the menu.
pub(crate) const SEPARATOR_BASE: i32 = 0x4000_0000;
/// The longest side of the icon, in pixels.
const MAX_SIDE: u32 = 256;
/// The most entries the menu may have.
const MAX_ENTRIES: usize = 64;

/// The picture of the icon: 8-bit RGBA, row by row, not premultiplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Icon {
    pub(crate) fn validate(&self) -> Result<()> {
        let side = 1..=MAX_SIDE;
        if !side.contains(&self.width) || !side.contains(&self.height) {
            return Err(Error::Invalid(format!(
                "The tray icon must be between 1 and {MAX_SIDE} pixels on each side."
            )));
        }
        if self.rgba.len() != self.width as usize * self.height as usize * 4 {
            return Err(Error::Invalid(
                "The tray icon's pixels do not fit its size.".into(),
            ));
        }
        Ok(())
    }

    /// The pixels as StatusNotifierItem's `IconPixmap` wants them: ARGB32 in network byte order,
    /// so each pixel's bytes are alpha, red, green, blue.
    pub(crate) fn argb(&self) -> Vec<u8> {
        self.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[3], pixel[0], pixel[1], pixel[2]])
            .collect()
    }
}

/// One line of the tray's menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A line the person can choose. `id` comes back as [`Event::Menu`].
    Item {
        id: u32,
        label: String,
        enabled: bool,
    },
    Separator,
}

/// What the tray looks like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The name shown in the tooltip and in the tray's overflow lists.
    pub title: String,
    pub icon: Icon,
    pub menu: Vec<Entry>,
}

impl Config {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty() {
            return Err(Error::Invalid("The tray needs a title.".into()));
        }
        self.icon.validate()?;
        if self.menu.len() > MAX_ENTRIES {
            return Err(Error::Invalid(format!(
                "The tray menu may have at most {MAX_ENTRIES} entries."
            )));
        }
        let mut seen = HashSet::new();
        for entry in &self.menu {
            if let Entry::Item { id, label, .. } = entry {
                if *id == 0 || *id > MAX_ITEM_ID {
                    return Err(Error::Invalid(format!(
                        "A tray menu id must be between 1 and {MAX_ITEM_ID}."
                    )));
                }
                if !seen.insert(*id) {
                    return Err(Error::Invalid(format!(
                        "The tray menu id {id} is used twice."
                    )));
                }
                if label.trim().is_empty() {
                    return Err(Error::Invalid("A tray menu item needs a label.".into()));
                }
            }
        }
        Ok(())
    }
}

/// What the person did with the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A left click (or a middle click) on the icon.
    Activate,
    /// The menu line with this id was chosen.
    Menu(u32),
}

/// A value of a dbusmenu property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Prop {
    Text(String),
    Flag(bool),
}

/// The menu as dbusmenu sees it: a root (id 0) with one child for each entry.
#[derive(Clone, Debug)]
pub(crate) struct MenuModel {
    entries: Vec<Entry>,
}

impl MenuModel {
    pub(crate) fn new(entries: Vec<Entry>) -> Self {
        Self { entries }
    }

    /// The ids of the children of the root, in order.
    pub(crate) fn child_ids(&self) -> Vec<i32> {
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                Entry::Item { id, .. } => *id as i32,
                Entry::Separator => SEPARATOR_BASE + index as i32,
            })
            .collect()
    }

    fn entry(&self, id: i32) -> Option<&Entry> {
        self.child_ids()
            .iter()
            .position(|child| *child == id)
            .map(|index| &self.entries[index])
    }

    pub(crate) fn exists(&self, id: i32) -> bool {
        id == 0 || self.entry(id).is_some()
    }

    /// The id of an enabled menu item, as the event it is when chosen.
    pub(crate) fn choice(&self, id: i32) -> Option<u32> {
        match self.entry(id)? {
            Entry::Item {
                id, enabled: true, ..
            } => Some(*id),
            _ => None,
        }
    }

    /// The properties of the node `id`, or of those among them that `names` lists (all when it
    /// is empty). `None` when there is no such node.
    pub(crate) fn properties(
        &self,
        id: i32,
        names: &[String],
    ) -> Option<Vec<(&'static str, Prop)>> {
        let all: Vec<(&'static str, Prop)> = if id == 0 {
            vec![("children-display", Prop::Text("submenu".into()))]
        } else {
            match self.entry(id)? {
                Entry::Item { label, enabled, .. } => vec![
                    ("label", Prop::Text(label.clone())),
                    ("enabled", Prop::Flag(*enabled)),
                    ("visible", Prop::Flag(true)),
                ],
                Entry::Separator => vec![
                    ("type", Prop::Text("separator".into())),
                    ("visible", Prop::Flag(true)),
                ],
            }
        };
        Some(
            all.into_iter()
                .filter(|(name, _)| names.is_empty() || names.iter().any(|wanted| wanted == name))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn icon(width: u32, height: u32) -> Icon {
        Icon {
            width,
            height,
            rgba: (0..width * height * 4).map(|byte| byte as u8).collect(),
        }
    }

    fn item(id: u32, label: &str, enabled: bool) -> Entry {
        Entry::Item {
            id,
            label: label.into(),
            enabled,
        }
    }

    #[test]
    fn an_icon_is_checked_for_size_and_pixels() {
        assert!(icon(32, 32).validate().is_ok());
        assert!(icon(256, 1).validate().is_ok());
        for (width, height) in [(0, 8), (8, 0), (257, 8), (8, 257)] {
            let mut picture = icon(8, 8);
            picture.width = width;
            picture.height = height;
            assert!(
                matches!(picture.validate(), Err(Error::Invalid(_))),
                "{width}x{height}"
            );
        }
        let mut short = icon(4, 4);
        short.rgba.pop();
        assert!(matches!(short.validate(), Err(Error::Invalid(_))));
    }

    #[test]
    fn pixels_are_converted_to_argb_in_network_byte_order() {
        let picture = Icon {
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 4, 10, 20, 30, 40],
        };
        assert_eq!(picture.argb(), [4, 1, 2, 3, 40, 10, 20, 30]);
    }

    #[test]
    fn a_menu_needs_unique_nonzero_ids_and_labels() {
        let config = |menu| Config {
            title: "Sid".into(),
            icon: icon(2, 2),
            menu,
        };
        assert!(
            config(vec![
                item(1, "Open", true),
                Entry::Separator,
                item(2, "Quit", true)
            ])
            .validate()
            .is_ok()
        );
        for menu in [
            vec![item(0, "Zero", true)],
            vec![item(MAX_ITEM_ID + 1, "Too large", true)],
            vec![item(1, "A", true), item(1, "B", true)],
            vec![item(1, "  ", true)],
            (1..=65).map(|id| item(id, "x", true)).collect(),
        ] {
            assert!(
                matches!(config(menu.clone()).validate(), Err(Error::Invalid(_))),
                "{menu:?}"
            );
        }
        let mut untitled = config(vec![]);
        untitled.title = " ".into();
        assert!(matches!(untitled.validate(), Err(Error::Invalid(_))));
    }

    #[test]
    fn separators_get_ids_that_no_item_can_have() {
        let model = MenuModel::new(vec![
            item(5, "Open", true),
            Entry::Separator,
            item(9, "Quit", false),
        ]);
        assert_eq!(model.child_ids(), [5, SEPARATOR_BASE + 1, 9]);
        assert!(model.exists(0) && model.exists(5) && model.exists(SEPARATOR_BASE + 1));
        assert!(!model.exists(6) && !model.exists(-1));
        assert_eq!(model.choice(5), Some(5));
        assert_eq!(model.choice(9), None, "a disabled line cannot be chosen");
        assert_eq!(model.choice(SEPARATOR_BASE + 1), None);
        assert_eq!(model.choice(0), None);
    }

    #[test]
    fn properties_follow_the_dbusmenu_names_and_filter_by_name() {
        let model = MenuModel::new(vec![item(5, "Open", true), Entry::Separator]);
        assert_eq!(
            model.properties(0, &[]),
            Some(vec![("children-display", Prop::Text("submenu".into()))])
        );
        assert_eq!(
            model.properties(5, &[]),
            Some(vec![
                ("label", Prop::Text("Open".into())),
                ("enabled", Prop::Flag(true)),
                ("visible", Prop::Flag(true)),
            ])
        );
        assert_eq!(
            model.properties(5, &["label".to_owned(), "nothing".to_owned()]),
            Some(vec![("label", Prop::Text("Open".into()))])
        );
        assert_eq!(
            model.properties(SEPARATOR_BASE + 1, &["type".to_owned()]),
            Some(vec![("type", Prop::Text("separator".into()))])
        );
        assert_eq!(model.properties(77, &[]), None);
    }
}
