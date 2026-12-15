//! What the person chose for gestures.

use super::*;

/// What the person chose for gestures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GesturePreferences {
    /// Off until turned on.
    pub enabled: bool,
    /// The shortest drag that counts, in pixels.
    pub threshold: u16,
    /// What each gesture does, by its letters. A gesture with no entry does nothing.
    pub map: BTreeMap<String, GestureAction>,
    /// A link held pressed for a moment, or clicked with Shift and Option, is previewed beside the
    /// page instead of followed. On until turned off; it is not a right-button gesture, so it does
    /// not wait for `enabled`.
    pub peek_links: bool,
}

impl Default for GesturePreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold: DEFAULT_THRESHOLD,
            map: BTreeMap::from([
                ("L".into(), GestureAction::Back),
                ("R".into(), GestureAction::Forward),
                ("U".into(), GestureAction::NewTab),
                ("D".into(), GestureAction::CloseTab),
            ]),
            peek_links: true,
        }
    }
}

impl GesturePreferences {
    /// The threshold, kept within what makes sense.
    pub fn stroke(&self) -> f64 {
        f64::from(self.threshold.clamp(MIN_THRESHOLD, MAX_THRESHOLD))
    }

    /// What a path does: the action of the gesture its points make, when it has one.
    pub fn action_for(&self, points: &[(f64, f64)]) -> Option<GestureAction> {
        let strokes = recognize(points, self.stroke());
        if strokes.is_empty() {
            return None;
        }
        self.map
            .get(&key_of(&strokes))
            .copied()
            .filter(|action| *action != GestureAction::None)
    }

    /// What a gesture is set to do.
    pub fn action(&self, pattern: &str) -> GestureAction {
        self.map
            .get(pattern)
            .copied()
            .unwrap_or(GestureAction::None)
    }

    /// Sets what a gesture does. False for a pattern the editor does not know.
    pub fn set(&mut self, pattern: &str, action: GestureAction) -> bool {
        if !is_pattern(pattern) {
            return false;
        }
        if action == GestureAction::None {
            self.map.remove(pattern);
        } else {
            self.map.insert(pattern.to_owned(), action);
        }
        true
    }

    /// Goes back to the gestures a profile starts with.
    pub fn reset_map(&mut self) {
        self.map = Self::default().map;
    }
}
