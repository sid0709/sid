//! What Settings > Mouse Gestures asks: every change is to the profile's preferences.

use browser_core::{GESTURE_MAX_THRESHOLD, GESTURE_MIN_THRESHOLD, GestureAction};

use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_gestures(&mut self, action: &str, field: super::Field<'_>) -> bool {
        let gestures = &mut self.preferences.gestures;
        match action {
            "gestures-enabled" => {
                let Some(enabled) = super::toggle(field("value")) else {
                    return false;
                };
                gestures.enabled = enabled;
            }
            "peek-links" => {
                let Some(enabled) = super::toggle(field("value")) else {
                    return false;
                };
                gestures.peek_links = enabled;
            }
            "gestures-threshold" => {
                let Ok(pixels) = field("value").parse::<u16>() else {
                    return false;
                };
                if !(GESTURE_MIN_THRESHOLD..=GESTURE_MAX_THRESHOLD).contains(&pixels) {
                    return false;
                }
                gestures.threshold = pixels;
            }
            "gesture-set" => {
                let Some(chosen) = GestureAction::from_key(field("value")) else {
                    return false;
                };
                if !gestures.set(field("pattern"), chosen) {
                    return false;
                }
            }
            "gestures-reset" => {
                if field("value") != "reset" {
                    return false;
                }
                gestures.reset_map();
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> PageSnapshot {
        crate::pages::snapshot::snapshot(
            &browser_core::Profile::default(),
            false,
            "Test",
            "",
            false,
            true,
        )
    }

    fn form(pairs: &[(&'static str, &'static str)]) -> &'static dyn Fn(&str) -> &'static str {
        let pairs: Vec<_> = pairs.to_vec();
        Box::leak(Box::new(move |name: &str| -> &'static str {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value)
        }))
    }

    #[test]
    fn the_switch_the_distance_and_each_gesture_are_changed() {
        let mut snap = snapshot();
        assert!(!snap.preferences.gestures.enabled);
        assert!(snap.change_gestures("gestures-enabled", form(&[("value", "on")])));
        assert!(snap.preferences.gestures.enabled);
        assert!(snap.change_gestures("gestures-threshold", form(&[("value", "40")])));
        assert_eq!(snap.preferences.gestures.threshold, 40);
        assert!(snap.change_gestures(
            "gesture-set",
            form(&[("pattern", "DR"), ("value", "reopen-tab")])
        ));
        assert_eq!(
            snap.preferences.gestures.action("DR"),
            GestureAction::ReopenTab
        );
        assert!(snap.change_gestures("gesture-set", form(&[("pattern", "L"), ("value", "none")])));
        assert_eq!(snap.preferences.gestures.action("L"), GestureAction::None);
        assert!(snap.change_gestures("gestures-reset", form(&[("value", "reset")])));
        assert_eq!(snap.preferences.gestures.action("L"), GestureAction::Back);
        assert_eq!(snap.preferences.gestures.action("DR"), GestureAction::None);
        assert!(snap.change_gestures("gestures-enabled", form(&[("value", "off")])));
        assert!(!snap.preferences.gestures.enabled);
    }

    #[test]
    fn holding_a_link_to_preview_it_is_turned_off_and_on() {
        let mut snap = snapshot();
        assert!(snap.preferences.gestures.peek_links);
        assert!(snap.change_gestures("peek-links", form(&[("value", "off")])));
        assert!(!snap.preferences.gestures.peek_links);
        assert!(snap.change_gestures("peek-links", form(&[("value", "on")])));
        assert!(snap.preferences.gestures.peek_links);
        assert!(!snap.change_gestures("peek-links", form(&[("value", "soon")])));
    }

    #[test]
    fn what_makes_no_sense_changes_nothing() {
        let mut snap = snapshot();
        let before = snap.preferences.gestures.clone();
        for (action, pairs) in [
            ("gestures-enabled", vec![("value", "maybe")]),
            ("gestures-threshold", vec![("value", "3")]),
            ("gestures-threshold", vec![("value", "9000")]),
            ("gestures-threshold", vec![("value", "far")]),
            ("gesture-set", vec![("pattern", "LL"), ("value", "back")]),
            ("gesture-set", vec![("pattern", "L"), ("value", "fly")]),
            ("gestures-reset", vec![("value", "now")]),
            ("gestures-other", vec![("value", "on")]),
        ] {
            assert!(!snap.change_gestures(action, form(&pairs)), "{action}");
        }
        assert_eq!(snap.preferences.gestures, before);
    }
}
