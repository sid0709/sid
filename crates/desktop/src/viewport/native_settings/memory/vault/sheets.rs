//! The sheets of Memory Vault's vault: importing (files, a folder, or another profile's vault,
//! asked first), a note new or edited, a file's memo or more of it, and removing an entry or a
//! folder.

use design_ui::{Checkbox, Labeled};
use gpui::{AnyElement, ClickEvent, Context, SharedString, prelude::*, px};

use super::{
    super::super::{
        Look,
        forms::{primary_button, sheet as sheet_over},
        parts::{button, link_row, plain, row},
        wire::{close_sheet, form_field, open_sheet},
    },
    COPY, FILE, IMPORT, MEMO, NOTE, REMOVE, REMOVE_FOLDER, ask_and_close, request_id, state_of,
    text,
};
use crate::{
    locale::{message, t},
    pages::PageSnapshot,
    vault::Request,
    window::{BrowserWindow, SettingsForm},
};

/// The sheet of the vault that is open, if one is.
pub(in super::super) fn sheet(
    open: &SharedString,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let state = state_of(snap)?;
    let cancel =
        || button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element();
    let entry_of = |id: &str| {
        state["rows"].as_array().and_then(|rows| {
            rows.iter()
                .find(|row| row["id"].as_str() == Some(id))
                .cloned()
        })
    };
    if open.as_ref() == IMPORT {
        let mut body = vec![
            link_row(
                tk,
                medium,
                "vault-import-files",
                (t("Files…").into(), None),
                None,
                ask_and_close(cx, || Request::Choose { folders: false }),
            ),
            link_row(
                tk,
                medium,
                "vault-import-folder",
                (t("Folder…").into(), None),
                None,
                ask_and_close(cx, || Request::Choose { folders: true }),
            ),
        ];
        let others = state["others"].as_array().cloned().unwrap_or_default();
        if !others.is_empty() {
            body.push(row(tk, medium, t("From Another Profile"), None, Vec::new()));
            for (index, other) in others.iter().enumerate() {
                let id = other["id"].as_u64().unwrap_or_default();
                let label = message(text(&other["label"]));
                if other["empty"].as_bool().unwrap_or(false) {
                    body.push(row(tk, medium, label, None, Vec::new()));
                } else {
                    body.push(link_row(
                        tk,
                        medium,
                        ("vault-import-other", index),
                        (label.into(), None),
                        None,
                        open_sheet(cx, format!("{COPY}{id}")),
                    ));
                }
            }
        }
        return Some(
            sheet_over(tk, (t("Import").into(), None), body, vec![cancel()]).into_any_element(),
        );
    }
    if let Some(id) = open
        .strip_prefix(COPY)
        .and_then(|id| id.parse::<u64>().ok())
    {
        let other = state["others"]
            .as_array()?
            .iter()
            .find(|other| other["id"].as_u64() == Some(id))?
            .clone();
        let yes = primary_button(
            tk,
            medium,
            "sheet-confirm",
            message(text(&other["yes"])),
            ask_and_close(cx, move || Request::CopyProfile(id)),
        );
        return Some(
            sheet_over(
                tk,
                (
                    message(text(&other["title"])).into(),
                    Some(message(text(&other["message"])).into()),
                ),
                Vec::new(),
                vec![cancel(), yes.into_any_element()],
            )
            .into_any_element(),
        );
    }
    if let Some(id) = open.strip_prefix(NOTE) {
        return Some(note_sheet(open, id, look, cx));
    }
    if let Some(id) = open.strip_prefix(MEMO) {
        let held = entry_of(id)
            .map(|entry| text(&entry["memo"]))
            .unwrap_or_default();
        let form = SettingsForm {
            id: open.clone(),
            key: "vault-memo",
            fixed: Vec::new(),
            fields: vec![("memo", held.into())],
        };
        let id = id.to_owned();
        let sent = form.clone();
        let save = cx.listener(move |view, _: &ClickEvent, window, cx| {
            let memo = view
                .settings_fields
                .values(&sent, cx)
                .into_iter()
                .find(|(name, _)| *name == "memo")
                .map(|(_, value)| value)
                .unwrap_or_default();
            view.vault_request(
                Request::Memo {
                    id: id.clone(),
                    memo,
                },
                window,
                cx,
            );
            view.close_settings_sheet(window, cx);
        });
        let body = vec![
            Labeled::new(
                plain(tk),
                t("Memo"),
                form_field(look, cx, &form, ("memo", "", px(384.))),
            )
            .into_any_element(),
        ];
        let actions = vec![
            cancel(),
            primary_button(tk, medium, "sheet-save", t("Save"), save).into_any_element(),
        ];
        return Some(sheet_over(tk, (t("Memo").into(), None), body, actions).into_any_element());
    }
    if let Some(id) = open.strip_prefix(FILE) {
        let entry = entry_of(id)?;
        let (open_id, reveal_id, again_id) = (id.to_owned(), id.to_owned(), id.to_owned());
        let reveal = t(if cfg!(target_os = "macos") {
            "Show in Finder"
        } else {
            "Show in Folder"
        });
        let body = vec![
            link_row(
                tk,
                medium,
                "vault-file-open",
                (t("Open").into(), None),
                None,
                ask_and_close(cx, move || Request::Open(open_id.clone())),
            ),
            link_row(
                tk,
                medium,
                "vault-file-reveal",
                (reveal.into(), None),
                None,
                ask_and_close(cx, move || Request::Reveal(reveal_id.clone())),
            ),
            link_row(
                tk,
                medium,
                "vault-file-again",
                (t("Analyze again").into(), None),
                None,
                ask_and_close(cx, move || Request::AnalyzeAgain(again_id.clone())),
            ),
            link_row(
                tk,
                medium,
                "vault-file-remove",
                (t("Remove from the vault").into(), None),
                None,
                open_sheet(cx, format!("{REMOVE}{id}")),
            ),
        ];
        return Some(
            sheet_over(
                tk,
                (text(&entry["name"]).into(), None),
                body,
                vec![cancel()],
            )
            .into_any_element(),
        );
    }
    if let Some(id) = open.strip_prefix(REMOVE) {
        let entry = entry_of(id)?;
        let id = id.to_owned();
        let remove = primary_button(
            tk,
            medium,
            "sheet-confirm",
            t("Remove"),
            ask_and_close(cx, move || Request::Remove(id.clone())),
        );
        return Some(
            sheet_over(
                tk,
                (
                    t("Remove from the vault").into(),
                    Some(text(&entry["name"]).into()),
                ),
                Vec::new(),
                vec![cancel(), remove.into_any_element()],
            )
            .into_any_element(),
        );
    }
    let key = open.strip_prefix(REMOVE_FOLDER)?.to_owned();
    let name = key.rsplit('/').next().unwrap_or(&key).to_owned();
    let remove = primary_button(
        tk,
        medium,
        "sheet-confirm",
        t("Remove"),
        ask_and_close(cx, move || Request::RemoveFolder(key.clone())),
    );
    Some(
        sheet_over(
            tk,
            (
                t("Remove this folder and everything in it from the vault").into(),
                Some(name.into()),
            ),
            Vec::new(),
            vec![cancel(), remove.into_any_element()],
        )
        .into_any_element(),
    )
}

/// The sheet of a note, new when `id` is empty: its name, its words (a private note's value kept
/// in the Keychain and never shown), and whether it is private.
fn note_sheet(
    open: &SharedString,
    id: &str,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let (name, held, was_private, keeps) = look.browser.vault_note(id, cx).unwrap_or_default();
    let private = look
        .browser
        .settings_fields
        .pick(open, "private")
        .map_or(was_private, |value| value.as_ref() == "on");
    let form = SettingsForm {
        id: open.clone(),
        key: "vault-note",
        fixed: Vec::new(),
        fields: vec![("name", name.into()), ("text", held.into())],
    };
    let placeholder = if !private {
        t("Note")
    } else if keeps {
        t("Saved in the Keychain. Type to replace it.")
    } else {
        t("The value, kept in the macOS Keychain")
    };
    let toggle = {
        let open = open.clone();
        cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.pick_settings_value(
                open.clone(),
                "private",
                if private { "off" } else { "on" }.into(),
                cx,
            );
        })
    };
    let body = vec![
        form_field(
            look,
            cx,
            &form,
            (
                "name",
                t("Name. A / puts it in a folder, like Answers/Why remote"),
                px(384.),
            ),
        ),
        form_field(look, cx, &form, ("text", placeholder, px(384.))),
        row(
            tk,
            medium,
            t("Private: the agent never reads it, and asks you before it types it"),
            None,
            vec![
                Checkbox::new(plain(tk), "vault-note-private", private)
                    .on_click(toggle)
                    .into_any_element(),
            ],
        ),
    ];
    let id = id.to_owned();
    let sent = form.clone();
    let save = cx.listener(move |view, _: &ClickEvent, window, cx| {
        let values = view.settings_fields.values(&sent, cx);
        let value = |field: &str| {
            values
                .iter()
                .find(|(name, _)| *name == field)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        let typed = view.settings_fields.field(&sent.id, "text").is_some();
        let request = if id.is_empty() {
            Request::AddNote {
                request: request_id(),
                name: value("name"),
                text: value("text"),
                private,
            }
        } else {
            Request::UpdateNote {
                request: request_id(),
                id: id.clone(),
                name: value("name"),
                // A private note's value is sent only when it was typed again.
                text: (!private || typed).then(|| value("text")),
            }
        };
        view.vault_request(request, window, cx);
        view.forget_settings_picks(&sent.id);
        view.close_settings_sheet(window, cx);
    });
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), save).into_any_element(),
    ];
    let title = if form.fields[0].1.is_empty() && open.as_ref() == NOTE {
        "New note"
    } else {
        "Edit note"
    };
    sheet_over(tk, (t(title).into(), None), body, actions).into_any_element()
}
