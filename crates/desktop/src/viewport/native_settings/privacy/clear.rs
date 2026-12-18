//! Privacy and Security's clearing of browsing data: what to clear, ticked in boxes, over which
//! time, and the question before it is cleared, as the page's form is (`pages/settings/privacy/
//! clear.rs`). What is ticked and chosen stays with the window until it is sent.

use design_tokens::row as spacing;
use design_ui::{Checkbox, Choice};
use gpui::{AnyElement, ClickEvent, Context, MouseDownEvent, SharedString, div, prelude::*};

use super::super::{
    Look,
    choices::{PressDown, menu},
    forms::{primary_button, sheet as sheet_over},
    parts::{Press, button, card, plain, row},
    wire::{close_sheet, open_sheet},
};
use crate::{
    locale::{phrase, t},
    pages::{DATA_RANGES, PageSnapshot},
    window::BrowserWindow,
};

/// The form, and the sheet that asks before it is sent.
const FORM: &str = "clear-data";
/// The menu of time ranges.
const RANGE_MENU: &str = "clear-data-range";
/// All time: the range in which saved data and site permissions can be cleared too.
const ALL_TIME: &str = "0";

/// What can be cleared: its name in the form, its words, and whether it is ticked at first.
fn kinds(snap: &PageSnapshot) -> Vec<(&'static str, &'static str, SharedString, bool)> {
    let mut kinds = vec![
        (
            "history",
            "Browsing history",
            phrase("{} pages remembered by this profile.", &[&snap.history_len()]).into(),
            true,
        ),
        (
            "downloads",
            "Download history",
            t("Remove the list of downloads. Files stay on this computer.").into(),
            true,
        ),
        ("cookies", "Cookies", t("You may be signed out of websites.").into(), false),
        (
            "cache",
            "Cached images and files",
            t("Clears the entire cache for any time range. Some pages may load more slowly on your next visit.").into(),
            true,
        ),
    ];
    if !snap.guest {
        for (key, label, detail) in [
            (
                "saved-logins",
                "Saved passwords",
                "Remove passwords and usernames from this profile.",
            ),
            (
                "saved-cards",
                "Payment methods",
                "Remove cards saved for Autofill.",
            ),
            (
                "saved-addresses",
                "Addresses",
                "Remove addresses saved for Autofill.",
            ),
            (
                "site-permissions",
                "Site permissions",
                "Reset each site’s choices to the profile defaults.",
            ),
        ] {
            kinds.push((key, label, t(detail).into(), false));
        }
    }
    kinds
}

/// Whether `key` can be cleared only for all time.
fn all_time_only(key: &str) -> bool {
    !matches!(key, "history" | "downloads" | "cookies" | "cache")
}

/// The range chosen, and whether `key` is ticked, as picked in the window or as at first.
fn picked<'a>(look: &Look<'a>) -> (SharedString, impl Fn(&'static str, bool) -> bool + 'a) {
    let browser: &'a BrowserWindow = look.browser;
    let fields = &browser.settings_fields;
    let range = fields
        .pick(FORM, "range")
        .cloned()
        .unwrap_or_else(|| ALL_TIME.into());
    let all_time = range.as_ref() == ALL_TIME;
    let ticked = move |key: &'static str, first: bool| {
        (all_time || !all_time_only(key))
            && fields
                .pick(FORM, key)
                .map_or(first, |value| value.as_ref() == "on")
    };
    (range, ticked)
}

/// What a press does: picks `value` for `name` in the form.
fn pick(cx: &Context<BrowserWindow>, name: &'static str, value: &'static str) -> Press {
    Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
        view.pick_settings_value(FORM.into(), name, value.into(), cx);
    }))
}

pub(super) fn card_for(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let (range, ticked) = picked(look);
    let all_time = range.as_ref() == ALL_TIME;
    let choices = DATA_RANGES
        .iter()
        .map(|&(value, name)| Choice {
            label: t(name).into(),
            chosen: value == range.as_ref(),
            press: pick(cx, "range", value),
        })
        .collect();
    let open = look
        .browser
        .settings_menu
        .as_ref()
        .is_some_and(|id| id.as_ref() == RANGE_MENU);
    let close = open.then(|| -> PressDown {
        Box::new(cx.listener(|view, _: &MouseDownEvent, _, cx| view.close_settings_menu(cx)))
    });
    let toggle: Press = Box::new(cx.listener(|view, _: &ClickEvent, _, cx| {
        view.toggle_settings_menu(RANGE_MENU.into(), cx);
    }));
    let ranges = menu(tk, medium, RANGE_MENU.into(), choices, close, toggle);
    // A recent range says what it leaves out, as the page does.
    let note = (!all_time).then(|| t("A recent range limits browsing history, download history and cookies to that period. Choose All time to remove saved data and reset site permissions.").into());
    let mut rows = vec![row(
        tk,
        medium,
        t("Clear browsing data"),
        note,
        vec![ranges.into_any_element()],
    )];
    for (index, (key, label, detail, first)) in kinds(snap).into_iter().enumerate() {
        let on = ticked(key, first);
        let check = Checkbox::new(plain(tk), ("clear-data-kind", index), on)
            .disabled(!all_time && all_time_only(key))
            .on_click(pick(cx, key, if on { "off" } else { "on" }));
        rows.push(row(
            tk,
            medium,
            t(label),
            Some(detail),
            vec![check.into_any_element()],
        ));
    }
    let ask = button(
        tk,
        medium,
        "clear-data-ask",
        t("Clear data…"),
        open_sheet(cx, FORM),
    );
    rows.push(
        div()
            .flex()
            .justify_end()
            .px(spacing::PAD_X)
            .py(spacing::PAD_Y)
            .child(ask)
            .into_any_element(),
    );
    card(tk, rows).into_any_element()
}

/// The question before the ticked data is cleared, when it is the sheet open.
pub(super) fn sheet(
    open: &SharedString,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if open.as_ref() != FORM {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let (range, ticked) = picked(look);
    let mut fields: Vec<(&'static str, SharedString)> = kinds(snap)
        .into_iter()
        .filter(|&(key, _, _, first)| ticked(key, first))
        .map(|(key, _, _, _)| (key, SharedString::from("on")))
        .collect();
    fields.push(("range", range));
    fields.push(("value", "confirm".into()));
    let clear = cx.listener(move |view, _: &ClickEvent, window, cx| {
        let sent: Vec<(&str, &str)> = fields
            .iter()
            .map(|(name, value)| (*name, value.as_ref()))
            .collect();
        if view.change_setting_form(FORM, &sent, window, cx) {
            view.forget_settings_picks(FORM);
            view.close_settings_sheet(window, cx);
        }
    });
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-confirm", t("Clear data"), clear).into_any_element(),
    ];
    Some(
        sheet_over(
            tk,
            (
                t("Clear browsing data?").into(),
                Some(t("This removes the selected data from this profile.").into()),
            ),
            Vec::new(),
            actions,
        )
        .into_any_element(),
    )
}
