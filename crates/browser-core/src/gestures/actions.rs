//! What a gesture can do, and the gestures the editor shows.

use super::*;

/// What a gesture can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureAction {
    Back,
    Forward,
    NewTab,
    CloseTab,
    Reload,
    ReopenTab,
    PreviousTab,
    NextTab,
    ScrollTop,
    ScrollBottom,
    /// Nothing: the gesture is left unused.
    None,
}

impl GestureAction {
    /// Every action, in the order the editor offers them: its key and its English name.
    pub const OPTIONS: [(Self, &'static str, &'static str); 11] = [
        (Self::None, "none", "Nothing"),
        (Self::Back, "back", "Back"),
        (Self::Forward, "forward", "Forward"),
        (Self::NewTab, "new-tab", "New tab"),
        (Self::CloseTab, "close-tab", "Close tab"),
        (Self::Reload, "reload", "Reload"),
        (Self::ReopenTab, "reopen-tab", "Reopen closed tab"),
        (Self::PreviousTab, "previous-tab", "Previous tab"),
        (Self::NextTab, "next-tab", "Next tab"),
        (Self::ScrollTop, "scroll-top", "Scroll to top"),
        (Self::ScrollBottom, "scroll-bottom", "Scroll to bottom"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(action, _, _)| *action == self)
            .map_or("none", |(_, key, _)| key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .iter()
            .find(|(_, name, _)| *name == key)
            .map(|(action, _, _)| *action)
    }
}

/// The gestures the editor shows, in its order: the four strokes, then the pairs.
pub fn patterns() -> Vec<String> {
    let mut patterns: Vec<String> = Direction::ALL
        .into_iter()
        .map(|direction| direction.key().to_string())
        .collect();
    for first in Direction::ALL {
        for second in Direction::ALL {
            if first != second {
                patterns.push(format!("{}{}", first.key(), second.key()));
            }
        }
    }
    patterns
}

/// Whether `pattern` is a gesture the editor knows: one stroke, or two different ones.
pub fn is_pattern(pattern: &str) -> bool {
    let strokes: Vec<Option<Direction>> = pattern.chars().map(Direction::from_key).collect();
    match strokes.as_slice() {
        [Some(_)] => true,
        [Some(first), Some(second)] => first != second,
        _ => false,
    }
}
