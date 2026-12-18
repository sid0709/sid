//! You and the Agent's recorded routines: importing one pasted as text, and each routine to
//! replay, turn into a prompt, export (its text, copied in one press), rename or delete. As the
//! page draws them (`pages/settings/routines.rs`).

use browser_core::Routine;
use design_ui::{Labeled, Notice};
use gpui::{AnyElement, ClickEvent, ClipboardItem, Context, SharedString, prelude::*, px};

use super::super::{
    Look,
    forms::{icon_button, primary_button, sheet as sheet_over},
    parts::{button, card, group, plain, row},
    wire::{close_sheet, form_field, open_sheet, send_form, set},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheets: importing a routine, and exporting or renaming the routine named after these.
const IMPORT: &str = "routine-import";
const EXPORT: &str = "routine-export:";
const RENAME: &str = "routine-rename:";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    if snap.guest || snap.preferences.ai_off {
        return None;
    }
    let (tk, medium) = (look.tk, look.medium);
    let mut rows = vec![row(
        tk,
        medium,
        t("Import a routine"),
        Some(t("Paste a routine that was exported from Sid. Anything typed into a secret field is left out.").into()),
        vec![button(tk, medium, "routine-import", t("Import"), open_sheet(cx, IMPORT)).into_any_element()],
    )];
    for (index, routine) in snap.preferences.agent.routines.iter().enumerate() {
        rows.push(routine_row(index, routine, look, cx));
    }
    Some(
        group(
            tk,
            t("Recorded routines"),
            t("Record steps from a page's menu, then do them again here. A replay goes step by step in front of you, and waits where you must press or type yourself: payments, sign-ins, deletions, messages and secret fields. Passwords, card numbers and codes are never recorded. When a step cannot be done, the agent finishes the rest."),
            card(tk, rows),
        )
        .into_any_element(),
    )
}

fn routine_row(
    index: usize,
    routine: &Routine,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let host = browser_core::web_host(&routine.start).unwrap_or_default();
    let detail = phrase(
        if routine.steps.len() == 1 {
            "{} step · {}"
        } else {
            "{} steps · {}"
        },
        &[&routine.steps.len(), &host],
    );
    let id = &routine.id;
    let controls = vec![
        button(
            tk,
            medium,
            ("routine-replay", index),
            t("Replay"),
            set(cx, "routine-replay", id.clone()),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            ("routine-prompt", index),
            t("Turn into a prompt"),
            set(cx, "routine-prompt", id.clone()),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            ("routine-export", index),
            t("Export"),
            open_sheet(cx, format!("{EXPORT}{id}")),
        )
        .into_any_element(),
        icon_button(
            tk,
            ("routine-rename", index),
            "pencil",
            open_sheet(cx, format!("{RENAME}{id}")),
        )
        .into_any_element(),
        icon_button(
            tk,
            ("routine-delete", index),
            "trash",
            set(cx, "routine-delete", id.clone()),
        )
        .into_any_element(),
    ];
    row(
        tk,
        medium,
        routine.name.clone(),
        Some(detail.into()),
        controls,
    )
}

/// The sheet open over the routines, if one is.
pub(super) fn sheet(
    open: &SharedString,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let cancel =
        || button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element();
    if open.as_ref() == IMPORT {
        let form = SettingsForm {
            id: IMPORT.into(),
            key: "routine-import",
            fixed: Vec::new(),
            fields: vec![("text", SharedString::default())],
        };
        let body = vec![
            Labeled::new(
                plain(tk),
                t("Routine as text"),
                form_field(
                    look,
                    cx,
                    &form,
                    ("text", t("Paste the routine here"), px(384.)),
                ),
            )
            .into_any_element(),
        ];
        let actions = vec![
            cancel(),
            primary_button(tk, medium, "sheet-save", t("Import"), send_form(cx, &form))
                .into_any_element(),
        ];
        return Some(
            sheet_over(tk, (t("Import a routine").into(), None), body, actions).into_any_element(),
        );
    }
    let routines = &snap.preferences.agent.routines;
    if let Some(id) = open.strip_prefix(EXPORT) {
        let routine = routines.iter().find(|routine| routine.id == id)?;
        let text = routine.export();
        let copied = text.clone();
        let copy = cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
        });
        let body = vec![Notice::new(plain(tk), text, false).into_any_element()];
        let actions = vec![
            cancel(),
            primary_button(tk, medium, "sheet-copy", t("Copy"), copy).into_any_element(),
        ];
        return Some(
            sheet_over(
                tk,
                (
                    t("Export a routine").into(),
                    Some(t("Copy this text to keep the routine or send it. It holds no password, card number or code.").into()),
                ),
                body,
                actions,
            )
            .into_any_element(),
        );
    }
    let id = open.strip_prefix(RENAME)?;
    let routine = routines.iter().find(|routine| routine.id == id)?;
    let form = SettingsForm {
        id: SharedString::from(format!("{RENAME}{id}")),
        key: "routine-rename",
        fixed: vec![("id", routine.id.clone().into())],
        fields: vec![("name", routine.name.clone().into())],
    };
    let body = vec![
        Labeled::new(
            plain(tk),
            t("Name"),
            form_field(look, cx, &form, ("name", t("Routine name"), px(384.))),
        )
        .into_any_element(),
    ];
    let actions = vec![
        cancel(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    Some(sheet_over(tk, (t("Rename a routine").into(), None), body, actions).into_any_element())
}
