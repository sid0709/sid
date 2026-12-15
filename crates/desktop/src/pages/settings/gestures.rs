//! Settings > Mouse Gestures: the switch (off until turned on), how far a drag must go, and what
//! each gesture does. A plain right click still opens the page menu. Below them, links held to
//! preview them (on until turned off), which is not a right-button gesture.

use browser_core::{
    GESTURE_MAX_THRESHOLD, GESTURE_MIN_THRESHOLD, GestureAction, GestureDirection, gesture_patterns,
};

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

const BACK: &str = "gestures";

pub(super) fn page(snap: &PageSnapshot) -> String {
    let gestures = &snap.preferences.gestures;
    let gestures_switch = card(&row(
        "Mouse gestures",
        "Hold the right mouse button and drag the mouse to go back, forward, or open and close a tab. A plain right click still opens the page menu. The page shows the path of the mouse while you drag.",
        &switch("gestures-enabled", BACK, "Mouse gestures", gestures.enabled),
    ));
    let peek = card(&row(
        "Preview links by holding them",
        if cfg!(target_os = "macos") {
            "Press and hold a link for a moment, or click it with Shift and Option, to see it in a preview over the page without leaving it. Preview Link in a link’s menu does the same."
        } else {
            "Press and hold a link for a moment, or click it with Shift and Alt, to see it in a preview over the page without leaving it. Preview Link in a link’s menu does the same."
        },
        &switch(
            "peek-links",
            BACK,
            "Preview links by holding them",
            gestures.peek_links,
        ),
    ));
    if !gestures.enabled {
        return gestures_switch + &peek;
    }
    let distance = card(&row(
        "Drag distance",
        "How far the mouse must move before it counts as a gesture. A shorter drag is a plain right click.",
        &segment(
            "gestures-threshold",
            BACK,
            "Drag distance",
            &[
                ("16", "Short"),
                ("24", "Normal"),
                ("40", "Long"),
                ("64", "Longer"),
            ],
            &gestures.threshold.to_string(),
            false,
        ),
    ));
    let rows: String = gesture_patterns()
        .iter()
        .map(|pattern| {
            let arrows: String = pattern
                .chars()
                .filter_map(GestureDirection::from_key)
                .map(GestureDirection::arrow)
                .collect();
            row(
                data(&arrows),
                if pattern.len() == 1 {
                    "One stroke"
                } else {
                    "Two strokes"
                },
                &action_choice(pattern, gestures.action(pattern)),
            )
        })
        .collect();
    let map = group(
        "What each gesture does",
        "Drag the way the arrows point. Two arrows are two strokes in a row, such as down and then right.",
        &(rows
            + &row(
                "Reset gestures",
                "Go back to the four strokes Sid starts with: back, forward, new tab and close tab.",
                &submit("gestures-reset", "reset", BACK, "Reset"),
            )),
    );
    gestures_switch + &distance + &map + &peek
}

/// The list of what a gesture can do; it is sent as it is chosen.
fn action_choice(pattern: &str, chosen: GestureAction) -> String {
    let options: Vec<(&str, &str)> = GestureAction::OPTIONS
        .iter()
        .map(|(_, key, name)| (*key, *name))
        .collect();
    format!(
        r#"<form class="inline-form auto-select" method="post" action="{}"><!--sid-form-token-->{}{}<button type="submit" hidden>{}</button></form>"#,
        esc(&action("gesture-set", BACK)),
        hidden("pattern", pattern),
        select("value", "What the gesture does", &options, chosen.key()),
        esc(t("Save")),
    )
}

#[allow(dead_code)]
const _: (u16, u16) = (GESTURE_MIN_THRESHOLD, GESTURE_MAX_THRESHOLD);

#[cfg(test)]
mod tests {
    use browser_core::Profile;

    use super::*;

    fn snapshot(enabled: bool) -> PageSnapshot {
        let mut snap =
            crate::pages::snapshot::snapshot(&Profile::default(), false, "Me", "", false, true);
        snap.preferences.gestures.enabled = enabled;
        snap
    }

    #[test]
    fn gestures_are_off_by_default_and_show_only_their_switch() {
        let html = page(&snapshot(false));
        assert!(html.contains("Mouse gestures"), "{html}");
        assert!(html.contains("gestures-enabled"), "{html}");
        assert!(html.contains(r#"aria-checked="false""#), "{html}");
        assert!(!html.contains("gesture-set"), "{html}");
    }

    #[test]
    fn turned_on_the_page_lists_the_distance_and_every_gesture_with_its_action() {
        let html = page(&snapshot(true));
        assert!(html.contains("gestures-threshold"), "{html}");
        assert!(html.contains("gestures-reset"), "{html}");
        for arrows in ["←", "→", "↑", "↓", "↓→", "→↑"] {
            assert!(html.contains(arrows), "{arrows}");
        }
        assert_eq!(html.matches("gesture-set").count(), 16);
        // The four a profile starts with are chosen: Back for left.
        assert!(html.contains(r#"<option value="back" selected>"#), "{html}");
        assert!(html.contains(r#"name="pattern" value="DR""#), "{html}");
    }

    #[test]
    fn the_page_is_in_korean_for_every_part_of_it() {
        let snap = snapshot(true);
        let (html, missing) = crate::locale::testing::drawn_in(true, || page(&snap));
        assert!(missing.is_empty(), "no Korean for: {missing:?}");
        assert!(html.contains("마우스 제스처"), "{html}");
        assert!(html.contains("뒤로"), "{html}");
    }

    #[test]
    fn holding_a_link_to_preview_it_is_on_and_shown_whether_gestures_are_on_or_not() {
        for enabled in [false, true] {
            let html = page(&snapshot(enabled));
            assert!(html.contains("Preview links by holding them"), "{html}");
            assert!(html.contains("peek-links"), "{html}");
        }
        let mut snap = snapshot(false);
        assert!(snap.preferences.gestures.peek_links);
        snap.preferences.gestures.peek_links = false;
        let html = page(&snap);
        assert!(!html.contains(r#"aria-checked="true""#), "{html}");
    }
}
