//! Settings > Highlights in GPUI: every highlight written to a file or copied, and each page's
//! highlights in its colour, with its note and day, to go to, edit (its note and colour, in a
//! sheet) or delete, and all of a page's deleted behind a question. Its rows, words and changes are
//! the page's (`pages/settings/annotations.rs`).

use browser_core::{HighlightColor, collections};
use design_ui::{Dot, Labeled};
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    forms::{icon_button, primary_button, sheet as sheet_over},
    parts::{button, card, group, led_row, plain, row},
    wire::{close_sheet, confirm_sheet, form_field, go, open_sheet, pick_menu, send_form, set},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheets: a highlight edited, and every highlight of the page named after this deleted.
const EDIT: &str = "annotation-edit:";
const DELETE_PAGE: &str = "annotation-delete-page:";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let said = |title: &'static str, detail: &'static str| {
        vec![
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
            .into_any_element(),
        ]
    };
    if snap.guest {
        return said(
            "Highlights are not kept in a private window",
            "What is highlighted there would be lost when the window closes. Use a regular window.",
        );
    }
    let pages = &snap.annotations.pages;
    if pages.is_empty() {
        return said(
            "No highlights yet",
            "Select text on a page, right-click it and choose Highlight Selection.",
        );
    }
    let every = vec![
        button(
            tk,
            medium,
            "annotation-export",
            t("Export…"),
            set(cx, "annotation-export", "export"),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            "annotation-copy",
            t("Copy as Markdown"),
            set(cx, "annotation-copy", "copy"),
        )
        .into_any_element(),
    ];
    let mut cards = vec![
        card(
            tk,
            vec![row(
                tk,
                medium,
                t("Every highlight"),
                Some(t("Write them to a Markdown file, or copy them as text.").into()),
                every,
            )],
        )
        .into_any_element(),
    ];
    for (page_index, page) in pages.iter().enumerate() {
        let count = page.items.len();
        let title = if page.title.is_empty() {
            &page.url
        } else {
            &page.title
        };
        let delete_all = button(
            tk,
            medium,
            ("annotation-delete-page", page_index),
            t("Delete all"),
            open_sheet(cx, format!("{DELETE_PAGE}{}", page.url)),
        );
        let open_page = icon_button(
            tk,
            ("annotation-page", page_index),
            "arrow-up-right",
            go(cx, page.url.clone()),
        );
        let mut rows = vec![row(
            tk,
            medium,
            phrase(
                if count == 1 {
                    "{} highlight"
                } else {
                    "{} highlights"
                },
                &[&count],
            ),
            None,
            vec![open_page.into_any_element(), delete_all.into_any_element()],
        )];
        for item in &page.items {
            let id = item.id.to_string();
            let mut detail = item.note.trim().to_owned();
            if !detail.is_empty() {
                detail.push('\n');
            }
            detail.push_str(&collections::date_text(item.created_at));
            let controls = vec![
                icon_button(
                    tk,
                    SharedString::from(format!("annotation-goto-{id}")),
                    "arrow-up-right",
                    set(cx, "annotation-goto", id.clone()),
                )
                .into_any_element(),
                icon_button(
                    tk,
                    SharedString::from(format!("annotation-edit-{id}")),
                    "pencil",
                    open_sheet(cx, format!("{EDIT}{id}")),
                )
                .into_any_element(),
                icon_button(
                    tk,
                    SharedString::from(format!("annotation-delete-{id}")),
                    "trash",
                    set(cx, "annotation-delete", id.clone()),
                )
                .into_any_element(),
            ];
            rows.push(led_row(
                tk,
                medium,
                Dot::new(design_tokens::highlight::of(item.color.key())),
                item.exact.clone(),
                Some(detail.into()),
                controls,
            ));
        }
        cards.push(
            group(
                tk,
                SharedString::from(title.clone()),
                page.url.clone(),
                card(tk, rows),
            )
            .into_any_element(),
        );
    }
    cards
}

/// The sheet open over Highlights, if one is.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if let Some(url) = open.strip_prefix(DELETE_PAGE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("annotation-delete-page", url.to_owned()),
            ("Delete all", "Delete every highlight on this page?"),
        ));
    }
    let id = open.strip_prefix(EDIT)?;
    let item = snap
        .annotations
        .pages
        .iter()
        .flat_map(|page| page.items.iter())
        .find(|item| item.id.to_string() == id)?;
    let (tk, medium) = (look.tk, look.medium);
    let color = look
        .browser
        .settings_fields
        .pick(&open, "color")
        .map_or_else(|| item.color.key().to_owned(), |value| value.to_string());
    let form = SettingsForm {
        id: open.clone(),
        key: "annotation-edit",
        fixed: vec![
            ("id", id.to_owned().into()),
            ("color", color.clone().into()),
        ],
        fields: vec![("note", item.note.clone().into())],
    };
    let colors: Vec<(&'static str, &'static str)> = HighlightColor::OPTIONS
        .iter()
        .map(|(_, key, label)| (*key, *label))
        .collect();
    let body = vec![
        Labeled::new(
            plain(tk),
            t("Note"),
            form_field(look, cx, &form, ("note", t("Write a note"), px(384.))),
        )
        .into_any_element(),
        Labeled::new(
            plain(tk),
            t("Color"),
            pick_menu(
                look,
                cx,
                (
                    open.clone(),
                    "color",
                    SharedString::from(format!("{open}-color")),
                ),
                &colors,
                &color,
            ),
        )
        .into_any_element(),
    ];
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    Some(sheet_over(tk, (t("Edit this highlight").into(), None), body, actions).into_any_element())
}
