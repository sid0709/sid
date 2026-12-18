//! Settings > Bookmarks in GPUI: exporting them, their folders (made at the top or inside one,
//! renamed, or deleted behind a question, in sheets), a bookmark given a new name and address or
//! moved to another folder (in sheets), and every bookmark, narrowed by what is typed and shown a
//! part at a time. Its rows, words and changes are the page's (`pages/settings/library.rs`).

use browser_core::{Bookmark, bookmark_tree};
use design_ui::Labeled;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{filter, found, limit, show_more};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    viewport::native_settings::{
        Look,
        forms::{primary_button, sheet as sheet_over},
        parts::{button, card, group, link_row, plain, row},
        wire::{
            button_row, close_sheet, confirm_sheet, form_field, go, open_sheet, pick_menu_of,
            send_form, set,
        },
    },
    window::{BrowserWindow, SettingsForm},
};

/// The sheets: a folder made inside the one after this (none for the top), a folder renamed or
/// deleted, and a bookmark edited or moved.
const ADD: &str = "bookmark-folder-add:";
const RENAME: &str = "bookmark-folder-rename:";
const DELETE: &str = "bookmark-folder-delete:";
const EDIT: &str = "bookmark-edit";
const MOVE: &str = "bookmark-move";

pub(in super::super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let mut cards = Vec::new();
    if !snap.guest && !snap.bookmarks.is_empty() {
        let export = button_row(
            look,
            "bookmarks-export",
            (
                "Export bookmarks",
                Some(t("An HTML file other browsers import.").into()),
            ),
            "Export…",
            set(cx, "bookmarks-export", "export"),
        );
        cards.push(card(tk, vec![export]).into_any_element());
    }
    if !snap.guest {
        cards.push(folders(&snap.bookmark_tree, look, cx));
    }
    if snap.bookmarks.is_empty() {
        cards.push(
            card(
                tk,
                vec![row(tk, medium, t("No bookmarks yet"), None, Vec::new())],
            )
            .into_any_element(),
        );
        return cards;
    }
    let (search, words) = filter(look, cx, "bookmarks", t("Search bookmarks"));
    let limit = limit(look, "bookmarks");
    let mut links = Vec::new();
    let mut more = false;
    for (index, (title, address)) in snap.bookmarks.iter().enumerate() {
        let Some(address) = browser_core::navigation_address(address) else {
            continue;
        };
        let title = if title.is_empty() {
            address.clone()
        } else {
            title.clone()
        };
        if !found(&words, &title, &address) {
            continue;
        }
        if links.len() == limit {
            more = true;
            break;
        }
        links.push(link_row(
            tk,
            medium,
            ("bookmark", index),
            (title.into(), Some(address.clone().into())),
            None,
            go(cx, address),
        ));
    }
    cards.push(search);
    if links.is_empty() {
        cards.push(
            card(
                tk,
                vec![row(tk, medium, t("No matching pages."), None, Vec::new())],
            )
            .into_any_element(),
        );
    } else {
        cards.push(card(tk, links).into_any_element());
    }
    if more {
        cards.push(show_more(look, cx, "bookmarks"));
    }
    cards
}

/// The folders, each to make a folder inside, rename or delete, and the bookmarks to edit or move.
fn folders(tree: &[Bookmark], look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let mut rows = vec![button_row(
        look,
        "bookmark-folder-add",
        ("New folder", Some(t("At the top of the bookmarks.").into())),
        "New Folder",
        open_sheet(cx, ADD),
    )];
    for (path, name) in bookmark_tree::folder_paths(tree) {
        let Some(Bookmark::Folder { pages, .. }) = bookmark_tree::folder(tree, &path) else {
            continue;
        };
        let at = bookmark_tree::path_text(&path);
        let count = pages.len();
        let id = |what: &str| SharedString::from(format!("bookmark-folder-{what}-{at}"));
        let controls = vec![
            button(
                tk,
                medium,
                id("inside"),
                t("New Folder Inside"),
                open_sheet(cx, format!("{ADD}{at}")),
            )
            .into_any_element(),
            button(
                tk,
                medium,
                id("rename"),
                t("Rename"),
                open_sheet(cx, format!("{RENAME}{at}")),
            )
            .into_any_element(),
            button(
                tk,
                medium,
                id("delete"),
                t("Delete"),
                open_sheet(cx, format!("{DELETE}{at}")),
            )
            .into_any_element(),
        ];
        let counted = phrase(
            if count == 1 {
                "{} bookmark"
            } else {
                "{} bookmarks"
            },
            &[&count],
        );
        rows.push(row(tk, medium, name, Some(counted.into()), controls));
    }
    if !places(tree).is_empty() {
        rows.push(button_row(
            look,
            "bookmark-edit",
            (
                "Edit a bookmark",
                Some(t("A new name and address for a bookmark in any folder.").into()),
            ),
            "Edit",
            open_sheet(cx, EDIT),
        ));
        rows.push(button_row(
            look,
            "bookmark-move",
            (
                "Move a bookmark",
                Some(t("Into another folder, or to the top.").into()),
            ),
            "Move",
            open_sheet(cx, MOVE),
        ));
    }
    group(tk, t("Folders"), "", card(tk, rows)).into_any_element()
}

/// Every bookmark as the page's forms name it (`t:` at the top, `f:` in a folder), with its name.
fn places(tree: &[Bookmark]) -> Vec<(SharedString, SharedString)> {
    let mut places: Vec<(SharedString, SharedString)> = tree
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| match entry {
            Bookmark::Page(page) => Some((format!("t:{index}").into(), page.title.clone().into())),
            Bookmark::Folder { .. } => None,
        })
        .collect();
    for (path, name) in bookmark_tree::folder_paths(tree) {
        if let Some(Bookmark::Folder { pages, .. }) = bookmark_tree::folder(tree, &path) {
            let at = bookmark_tree::path_text(&path);
            places.extend(pages.iter().enumerate().map(|(index, page)| {
                (
                    format!("f:{at}:{index}").into(),
                    format!("{name} / {}", page.title).into(),
                )
            }));
        }
    }
    places
}

/// The sheet open over Bookmarks, if one is.
pub(in super::super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    let tree = &snap.bookmark_tree;
    let (tk, medium) = (look.tk, look.medium);
    if let Some(at) = open.strip_prefix(DELETE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("bookmark-folder-delete", at.to_owned()),
            (
                "Delete",
                "Delete this folder, the folders inside it and their bookmarks?",
            ),
        ));
    }
    let cancel =
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element();
    let folder_name = |form: &SettingsForm| {
        Labeled::new(
            plain(tk),
            t("Folder name"),
            form_field(look, cx, form, ("title", t("Folder name"), px(384.))),
        )
        .into_any_element()
    };
    if let Some(parent) = open.strip_prefix(ADD) {
        let form = SettingsForm {
            id: open.clone(),
            key: "bookmark-folder-add",
            fixed: vec![("parent", parent.to_owned().into())],
            fields: vec![("title", SharedString::default())],
        };
        let create = primary_button(tk, medium, "sheet-save", t("Create"), send_form(cx, &form))
            .into_any_element();
        let title = if parent.is_empty() {
            "New Folder"
        } else {
            "New Folder Inside"
        };
        return Some(
            sheet_over(
                tk,
                (t(title).into(), None),
                vec![folder_name(&form)],
                vec![cancel, create],
            )
            .into_any_element(),
        );
    }
    if let Some(at) = open.strip_prefix(RENAME) {
        let path: Vec<usize> = at.split('/').filter_map(|step| step.parse().ok()).collect();
        let Some(Bookmark::Folder { title, .. }) = bookmark_tree::folder(tree, &path) else {
            return None;
        };
        let form = SettingsForm {
            id: open.clone(),
            key: "bookmark-folder-rename",
            fixed: vec![("path", at.to_owned().into())],
            fields: vec![("title", title.clone().into())],
        };
        let save = primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element();
        return Some(
            sheet_over(
                tk,
                (t("Rename").into(), None),
                vec![folder_name(&form)],
                vec![cancel, save],
            )
            .into_any_element(),
        );
    }
    let places = places(tree);
    let picked = |name: &'static str, first: &str| {
        look.browser
            .settings_fields
            .pick(&open, name)
            .map_or_else(|| first.to_owned(), |value| value.to_string())
    };
    let page = picked(
        "page",
        places.first().map_or("", |(value, _)| value.as_ref()),
    );
    let pages = pick_menu_of(
        look,
        cx,
        (
            open.clone(),
            "page",
            SharedString::from(format!("{open}-page")),
        ),
        &places,
        &page,
    );
    let bookmark = Labeled::new(plain(tk), t("Bookmark"), pages).into_any_element();
    match open.as_ref() {
        EDIT => {
            let form = SettingsForm {
                id: open.clone(),
                key: "bookmark-edit",
                fixed: vec![("page", page.into())],
                fields: vec![
                    ("title", SharedString::default()),
                    ("url", SharedString::default()),
                ],
            };
            let body = vec![
                bookmark,
                Labeled::new(
                    plain(tk),
                    t("Name"),
                    form_field(look, cx, &form, ("title", t("Name"), px(384.))),
                )
                .into_any_element(),
                Labeled::new(
                    plain(tk),
                    t("Address"),
                    form_field(look, cx, &form, ("url", "https://example.com", px(384.))),
                )
                .into_any_element(),
            ];
            let save = primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
                .into_any_element();
            Some(
                sheet_over(
                    tk,
                    (t("Edit a bookmark").into(), None),
                    body,
                    vec![cancel, save],
                )
                .into_any_element(),
            )
        }
        MOVE => {
            let mut targets: Vec<(SharedString, SharedString)> =
                vec![("".into(), t("The top of the bookmarks").into())];
            targets.extend(
                bookmark_tree::folder_paths(tree)
                    .into_iter()
                    .map(|(path, name)| (bookmark_tree::path_text(&path).into(), name.into())),
            );
            let to = picked("to", "");
            let form = SettingsForm {
                id: open.clone(),
                key: "bookmark-move",
                fixed: vec![("page", page.into()), ("to", to.clone().into())],
                fields: Vec::new(),
            };
            let folders = pick_menu_of(
                look,
                cx,
                (open.clone(), "to", SharedString::from(format!("{open}-to"))),
                &targets,
                &to,
            );
            let body = vec![
                bookmark,
                Labeled::new(plain(tk), t("Folder"), folders).into_any_element(),
            ];
            let send = primary_button(tk, medium, "sheet-save", t("Move"), send_form(cx, &form))
                .into_any_element();
            Some(
                sheet_over(
                    tk,
                    (t("Move a bookmark").into(), None),
                    body,
                    vec![cancel, send],
                )
                .into_any_element(),
            )
        }
        _ => None,
    }
}
