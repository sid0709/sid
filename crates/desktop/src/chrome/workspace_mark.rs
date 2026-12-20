//! What marks a workspace where it is named: the icon the person chose for it, or the one its place
//! gives it, and the icons they can choose from.

use gpui::{AnyElement, SharedString, div, prelude::*, px, rgb};

use crate::{chrome::space_glyph, icons::icon};

/// The line drawings a workspace can have besides an emoji: the three the canvas draws its spaces
/// with. The profile keeps the name of the drawing.
pub(crate) const GLYPHS: [&str; 3] = ["space-sun", "space-shapes", "space-plane"];

/// The plain dot, a circle in the workspace's own ink. The profile keeps this word for it.
pub(crate) const DOT: &str = "dot";

/// The emoji a workspace can be marked with, in rows of eight by what they stand for: work,
/// numbers and plans, home and food, play, going out, animals and weather, and the rest. Each is
/// one character with the picture as its own, so every system draws it the same.
pub(crate) const EMOJI: [&str; 56] = [
    "💼", "📁", "📚", "🎓", "📝", "💡", "🔬", "💻", //
    "📊", "📈", "📅", "🔒", "🔑", "🧠", "🧩", "🎯", //
    "🏠", "🛒", "🍳", "☕", "🍕", "🍎", "🍜", "🎁", //
    "🎵", "🎧", "🎮", "🎬", "📷", "🎨", "📺", "📱", //
    "🚗", "🚲", "🛫", "🧳", "🌍", "🌳", "🌸", "🌈", //
    "🐶", "🐱", "⭐", "🔥", "⚡", "🌙", "🚀", "🏆", //
    "💰", "🏦", "🧾", "⚽", "🏀", "🧘", "💊", "📰", //
];

/// What marks a workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Glyph(&'static str),
    Dot,
    Emoji(SharedString),
}

impl Mark {
    /// The mark that `chosen`, which the profile keeps for a workspace, names; and where it names
    /// none, the one the workspace at `index` has by its place.
    pub(crate) fn of(chosen: Option<&str>, index: usize) -> Self {
        match chosen {
            Some(DOT) => Self::Dot,
            Some(name) => GLYPHS
                .iter()
                .copied()
                .find(|glyph| *glyph == name)
                .map_or_else(|| Self::Emoji(name.to_owned().into()), Self::Glyph),
            None => space_glyph(index).map_or(Self::Dot, Self::Glyph),
        }
    }

    /// What the profile keeps to say a workspace is marked with this.
    pub(crate) fn key(&self) -> String {
        match self {
            Self::Glyph(name) => (*name).to_owned(),
            Self::Dot => DOT.to_owned(),
            Self::Emoji(text) => text.to_string(),
        }
    }

    /// Every mark a workspace can be given, in the order the choice shows them: the drawings and the
    /// dot, then the emoji.
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        GLYPHS
            .iter()
            .copied()
            .map(Self::Glyph)
            .chain([Self::Dot])
            .chain(EMOJI.iter().map(|emoji| Self::Emoji((*emoji).into())))
    }

    /// The mark in a box `size` across: a drawing in `ink`, a dot of `ink` a little smaller than the
    /// box, and an emoji in its own colors.
    pub(crate) fn element(&self, size: f32, ink: u32) -> AnyElement {
        match self {
            Self::Glyph(name) => icon(name, size, ink).into_any_element(),
            Self::Dot => div()
                .size(px((size * 0.7).round()))
                .rounded_full()
                .bg(rgb(ink))
                .into_any_element(),
            Self::Emoji(text) => div()
                .size(px(size))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(size - 1.))
                .line_height(px(size))
                .child(text.clone())
                .into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_with_no_choice_is_marked_by_its_place() {
        let marks: Vec<_> = (0..6).map(|index| Mark::of(None, index)).collect();
        assert_eq!(
            marks,
            [
                Mark::Glyph("space-sun"),
                Mark::Glyph("space-shapes"),
                Mark::Glyph("space-plane"),
                Mark::Dot,
                Mark::Dot,
                Mark::Glyph("space-sun"),
            ]
        );
    }

    #[test]
    fn what_the_profile_keeps_is_the_mark_back() {
        for mark in Mark::all() {
            assert_eq!(Mark::of(Some(&mark.key()), 0), mark, "{mark:?}");
        }
        // The name of a drawing that is not one of the three reads as the text it is.
        assert_eq!(Mark::of(Some("🚀"), 3), Mark::Emoji("🚀".into()));
    }

    #[test]
    fn every_mark_to_choose_from_is_there_once_and_an_emoji_is_one_character() {
        let keys: Vec<_> = Mark::all().map(|mark| mark.key()).collect();
        assert_eq!(keys.len(), GLYPHS.len() + 1 + EMOJI.len());
        let mut sorted = keys.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "a mark is offered twice");
        for emoji in EMOJI {
            assert_eq!(
                emoji.chars().count(),
                1,
                "{emoji} is drawn from several characters"
            );
        }
    }
}
