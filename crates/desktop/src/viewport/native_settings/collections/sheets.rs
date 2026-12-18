//! The sheets over Collections: renaming a collection, exporting it, the question before it is
//! deleted, and editing an item (its title, its note, and the collection it is in).

use browser_core::collections;
use design_ui::Labeled;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::{DELETE, EDIT, EXPORT, RENAME, export_buttons};
use crate::{
    locale::t,
    pages::PageSnapshot,
    viewport::native_settings::{
        Look,
        forms::{primary_button, sheet as sheet_over},
        parts::{button, plain},
        wire::{close_sheet, confirm_sheet, form_field, pick_menu_of, send_form},
    },
    window::{BrowserWindow, SettingsForm},
};

/// The sheet open over Collections, if one is.
pub(in super::super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    let (tk, medium) = (look.tk, look.medium);
    if let Some(index) = open.strip_prefix(DELETE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("collection-delete", index.to_owned()),
            ("Delete", "Delete this collection and everything in it?"),
        ));
    }
    let cancel =
        || button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element();
    if let Some(index) = open.strip_prefix(EXPORT) {
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(design_tokens::row::CONTROL_GAP)
            .children(export_buttons(look, cx, index, true));
        let title = (
            t("Export this collection").into(),
            Some(t("Write it to a file, or copy it as text.").into()),
        );
        return Some(
            sheet_over(tk, title, vec![buttons.into_any_element()], vec![cancel()])
                .into_any_element(),
        );
    }
    let list = collections::list(&snap.bookmark_tree);
    if let Some(index) = open.strip_prefix(RENAME) {
        let collection = list
            .iter()
            .find(|collection| collection.index.to_string() == index)?;
        let form = SettingsForm {
            id: open.clone(),
            key: "collection-rename",
            fixed: vec![("index", index.to_owned().into())],
            fields: vec![("name", collection.title.to_owned().into())],
        };
        let field = form_field(look, cx, &form, ("name", t("Collection name"), px(384.)));
        let body = vec![Labeled::new(plain(tk), t("Collection name"), field).into_any_element()];
        let save = primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element();
        return Some(
            sheet_over(
                tk,
                (t("Rename this collection").into(), None),
                body,
                vec![cancel(), save],
            )
            .into_any_element(),
        );
    }
    let (place, number) = open.strip_prefix(EDIT)?.split_once(':')?;
    let collection = list
        .iter()
        .find(|collection| collection.index.to_string() == place)?;
    let item = collection.items.get(number.parse::<usize>().ok()?)?;
    let clip = item.clip.clone().unwrap_or_default();
    let to = look
        .browser
        .settings_fields
        .pick(&open, "to")
        .map_or_else(String::new, |to| to.to_string());
    let form = SettingsForm {
        id: open.clone(),
        key: "collection-item-edit",
        fixed: vec![
            ("collection", place.to_owned().into()),
            ("item", number.to_owned().into()),
            ("url", item.url.clone().into()),
            ("to", to.clone().into()),
        ],
        fields: vec![
            ("title", item.title.clone().into()),
            ("note", clip.note.clone().into()),
        ],
    };
    let mut places: Vec<(SharedString, SharedString)> = vec![("".into(), t("Keep it here").into())];
    places.extend(
        list.iter()
            .filter(|other| other.index != collection.index)
            .map(|other| {
                (
                    other.index.to_string().into(),
                    other.title.to_owned().into(),
                )
            }),
    );
    let menu = pick_menu_of(
        look,
        cx,
        (open.clone(), "to", SharedString::from(format!("{open}-to"))),
        &places,
        &to,
    );
    let body = vec![
        Labeled::new(
            plain(tk),
            t("Title"),
            form_field(look, cx, &form, ("title", t("Title"), px(384.))),
        )
        .into_any_element(),
        Labeled::new(
            plain(tk),
            t("Note"),
            form_field(look, cx, &form, ("note", t("Write a note"), px(384.))),
        )
        .into_any_element(),
        Labeled::new(plain(tk), t("Move to another collection"), menu).into_any_element(),
    ];
    let save = primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
        .into_any_element();
    Some(
        sheet_over(
            tk,
            (t("Edit this item").into(), None),
            body,
            vec![cancel(), save],
        )
        .into_any_element(),
    )
}
