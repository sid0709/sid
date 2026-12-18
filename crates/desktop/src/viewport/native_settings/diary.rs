//! Settings > Diary in GPUI: the way to each run's steps, and each day of the person's own orders
//! with its summary, the orders as they were given (shown on asking), and deleting the day behind
//! a question. Its rows, words and changes are the page's (`pages/settings/diary.rs`).

use gpui::{AnyElement, ClickEvent, Context, SharedString, prelude::*};
use sid_harness::diary::{self, Day, View};

use super::{
    Look,
    parts::{button, card, group, link_row, row},
    wire::{confirm_sheet, go, open_sheet},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::BrowserWindow,
};

/// The question before the day named after this is deleted.
const DELETE: &str = "diary-delete:";
/// Which days show their orders, picked in the window.
const SHOWN: &str = "diary-shown";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let said = |title: &'static str, detail: &'static str| {
        card(
            tk,
            vec![row(
                tk,
                medium,
                t(title),
                Some(t(detail).into()),
                Vec::new(),
            )],
        )
        .into_any_element()
    };
    let mut cards = vec![
        card(
            tk,
            vec![link_row(
                tk,
                medium,
                "diary-runs",
                (
                    t("Steps and screens of each run").into(),
                    Some(t("What the agent saw, said and did at each step.").into()),
                ),
                None,
                go(cx, "sid://settings/system/runs"),
            )],
        )
        .into_any_element(),
    ];
    let Some(folder) = snap.folder.as_ref().filter(|_| !snap.guest) else {
        cards.push(said(
            "Guest session",
            "Your orders are kept in regular profiles.",
        ));
        return cards;
    };
    let kept = diary::load(folder);
    let days: Vec<&Day> = kept
        .days
        .iter()
        .rev()
        .filter(|day| !day.orders.is_empty())
        .collect();
    if days.is_empty() {
        cards.push(said(
            "No orders yet",
            "What you ask the agent appears here, with a summary of each day.",
        ));
        return cards;
    }
    for (index, day) in days.into_iter().enumerate() {
        cards.push(day_group(index, day, look, cx));
    }
    cards
}

fn day_group(index: usize, day: &Day, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let count = day.orders.len();
    let counted = phrase(if count == 1 { "{} order" } else { "{} orders" }, &[&count]);
    let mut rows = vec![match &day.summary {
        Some(summary) => {
            let mut said = summary.text.clone();
            if day.stale() {
                said.push('\n');
                said.push_str(t("Orders came after this summary."));
            }
            row(tk, medium, t("Summary"), Some(said.into()), Vec::new())
        }
        None => row(
            tk,
            medium,
            t("Not summarized yet"),
            Some(
                t("A day is summarized once it is over, and today when you open the Diary.").into(),
            ),
            Vec::new(),
        ),
    }];
    let shown = look
        .browser
        .settings_fields
        .pick(SHOWN, "day")
        .is_some_and(|open| open.as_ref() == day.day);
    let toggle = {
        let value: SharedString = if shown {
            "".into()
        } else {
            day.day.clone().into()
        };
        cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.pick_settings_value(SHOWN.into(), "day", value.clone(), cx);
        })
    };
    rows.push(link_row(
        tk,
        medium,
        ("diary-words", index),
        (t("Your words, as you gave them").into(), None),
        None,
        toggle,
    ));
    if shown {
        for order in &day.orders {
            let view = match order.view {
                View::Panel => t("Agent Panel"),
                View::FullAgent => t("Full Agent"),
                View::Phone => t("iPhone"),
            };
            rows.push(row(
                tk,
                medium,
                order.text.clone(),
                Some(format!("{} · {view}", order.time).into()),
                Vec::new(),
            ));
        }
    }
    let delete = button(
        tk,
        medium,
        ("diary-delete", index),
        t("Delete"),
        open_sheet(cx, format!("{DELETE}{}", day.day)),
    );
    rows.push(row(
        tk,
        medium,
        t("Delete this day"),
        None,
        vec![delete.into_any_element()],
    ));
    group(
        tk,
        SharedString::from(day.day.clone()),
        counted,
        card(tk, rows),
    )
    .into_any_element()
}

/// The question before a day's orders are deleted, when it is the sheet open.
pub(super) fn sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    let day = open.strip_prefix(DELETE)?;
    Some(confirm_sheet(
        look,
        cx,
        ("diary-delete", day.to_owned()),
        ("Delete", "Delete this day’s orders?"),
    ))
}
