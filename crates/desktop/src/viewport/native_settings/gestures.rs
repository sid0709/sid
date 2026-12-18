//! Settings > Mouse Gestures in GPUI: the switch, how far a drag must go, what each gesture does,
//! and links held to preview them. Its rows, words and changes are the page's
//! (`pages/settings/gestures.rs`).

use browser_core::{GestureAction, GestureDirection, gesture_patterns};
use gpui::{AnyElement, Context, SharedString, prelude::*};

use super::{
    Look,
    parts::{card, group, row},
    wire::{button_row, chips_row, menu_for, set, switch_row},
};
use crate::{locale::t, pages::PageSnapshot, window::BrowserWindow};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let gestures = &snap.preferences.gestures;
    let tk = look.tk;
    let enabled = card(
        tk,
        vec![switch_row(
            look,
            cx,
            "gestures-enabled",
            (
                "Mouse gestures",
                Some(t("Hold the right mouse button and drag the mouse to go back, forward, or open and close a tab. A plain right click still opens the page menu. The page shows the path of the mouse while you drag.").into()),
            ),
            gestures.enabled,
        )],
    );
    let peek_detail = if cfg!(target_os = "macos") {
        t(
            "Press and hold a link for a moment, or click it with Shift and Option, to see it in a preview over the page without leaving it. Preview Link in a link’s menu does the same.",
        )
    } else {
        t(
            "Press and hold a link for a moment, or click it with Shift and Alt, to see it in a preview over the page without leaving it. Preview Link in a link’s menu does the same.",
        )
    };
    let peek = card(
        tk,
        vec![switch_row(
            look,
            cx,
            "peek-links",
            ("Preview links by holding them", Some(peek_detail.into())),
            gestures.peek_links,
        )],
    );
    if !gestures.enabled {
        return vec![enabled.into_any_element(), peek.into_any_element()];
    }
    let distance = card(
        tk,
        vec![chips_row(
            look,
            cx,
            "gestures-threshold",
            (
                "Drag distance",
                Some(t("How far the mouse must move before it counts as a gesture. A shorter drag is a plain right click.").into()),
            ),
            &[
                ("16", "Short"),
                ("24", "Normal"),
                ("40", "Long"),
                ("64", "Longer"),
            ],
            &gestures.threshold.to_string(),
            false,
        )],
    );
    let actions: Vec<(&'static str, SharedString)> = GestureAction::OPTIONS
        .iter()
        .map(|(_, key, name)| (*key, t(name).into()))
        .collect();
    let mut rows: Vec<AnyElement> = gesture_patterns()
        .into_iter()
        .map(|pattern| {
            let arrows: String = pattern
                .chars()
                .filter_map(GestureDirection::from_key)
                .map(GestureDirection::arrow)
                .collect();
            let strokes = if pattern.chars().count() == 1 {
                t("One stroke")
            } else {
                t("Two strokes")
            };
            let chosen = gestures.action(&pattern).key();
            let choice = menu_for(
                look,
                cx,
                (format!("gesture-{pattern}").into(), "gesture-set"),
                vec![("pattern", pattern.into())],
                &actions,
                chosen,
            );
            row(
                tk,
                look.medium,
                arrows,
                Some(strokes.into()),
                vec![choice.into_any_element()],
            )
        })
        .collect();
    rows.push(button_row(
        look,
        "gestures-reset",
        (
            "Reset gestures",
            Some(t("Go back to the four strokes Sid starts with: back, forward, new tab and close tab.").into()),
        ),
        "Reset",
        set(cx, "gestures-reset", "reset"),
    ));
    let map = group(
        tk,
        t("What each gesture does"),
        t(
            "Drag the way the arrows point. Two arrows are two strokes in a row, such as down and then right.",
        ),
        card(tk, rows),
    );
    vec![
        enabled.into_any_element(),
        distance.into_any_element(),
        map.into_any_element(),
        peek.into_any_element(),
    ]
}
