//! Settings > Memory Vault in GPUI: the memories the agent keeps for the person (the switch that
//! lets it keep them by itself, adding one, and each by kind with where it came from, to edit,
//! pin or delete) and the vault of notes and files (`memory/vault.rs`). Its rows, words and
//! changes are the page's (`pages/settings/memories.rs`, `vault.rs` and its script).

mod vault;

use design_ui::Labeled;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};
use sid_harness::memories::{self, By, Kind, Memory};

use super::{
    Look,
    forms::{primary_button, sheet as sheet_over},
    parts::{button, card, group, plain, row},
    wire::{
        close_sheet, confirm_sheet, form_field, open_sheet, pick_menu, send_form, set, switch_row,
    },
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

const KINDS: [(&str, &str); 3] = [
    ("instruction", "Instruction"),
    ("preference", "Preference"),
    ("fact", "Fact"),
];
/// The sheets that edit or delete the memory named after these.
const EDIT: &str = "memory-edit:";
const DELETE: &str = "memory-delete:";
/// The form that adds a memory.
const ADD: &str = "memory-add";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    if snap.guest {
        return vec![
            card(
                look.tk,
                vec![row(
                    look.tk,
                    look.medium,
                    t("Memory vault"),
                    Some(t("The Memory Vault belongs to regular profiles.").into()),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
    }
    let mut groups = memories_part(snap, look, cx);
    groups.extend(vault::render(snap, look, cx));
    groups
}

/// The memories: kept by themselves or not, adding one, and each by its kind.
fn memories_part(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let Some(folder) = snap.folder.as_ref() else {
        return Vec::new();
    };
    let (tk, medium) = (look.tk, look.medium);
    let kept = memories::load(folder);
    let kind = look
        .browser
        .settings_fields
        .pick(ADD, "kind")
        .map_or_else(|| "preference".to_owned(), |value| value.to_string());
    let form = SettingsForm {
        id: ADD.into(),
        key: "memory-add",
        fixed: vec![("kind", kind.clone().into())],
        fields: vec![("text", SharedString::default())],
    };
    let add = vec![
        pick_menu(
            look,
            cx,
            (ADD.into(), "kind", "memory-add-kind".into()),
            &KINDS,
            &kind,
        )
        .into_any_element(),
        form_field(
            look,
            cx,
            &form,
            ("text", "Aisle seats on flights.", px(220.)),
        ),
        button(
            tk,
            medium,
            "memory-add-send",
            t("Add"),
            send_form(cx, &form),
        )
        .into_any_element(),
    ];
    let rows = vec![
        switch_row(
            look,
            cx,
            "memory-automatic",
            (
                "Keep memories by themselves",
                Some(t("After each task, Sid keeps what will matter later from what you said: how it should work for you, what you like, and facts about you. It never keeps a password, a code, or a card or account number.").into()),
            ),
            kept.automatic,
        ),
        row(tk, medium, t("Add a memory"), None, add),
    ];
    let mut groups = vec![
        group(
            tk,
            t("Memories"),
            t("What the agent remembers for you, and keeps to in every task."),
            card(tk, rows),
        )
        .into_any_element(),
    ];
    for (kind, title) in [
        (Kind::Instruction, "Instructions"),
        (Kind::Preference, "Preferences"),
        (Kind::Fact, "Facts"),
    ] {
        let rows: Vec<AnyElement> = kept
            .memories
            .iter()
            .filter(|memory| memory.kind == kind)
            .enumerate()
            .map(|(index, memory)| memory_row(index, memory, look, cx))
            .collect();
        if !rows.is_empty() {
            groups.push(group(tk, t(title), "", card(tk, rows)).into_any_element());
        }
    }
    groups
}

/// Where a memory came from, and how it holds.
fn source(memory: &Memory) -> String {
    let mut parts = vec![match memory.source.by {
        By::Ai if memory.source.day.is_empty() => t("Kept by Sid").to_owned(),
        By::Ai => phrase("Kept by Sid on {}", &[&memory.source.day]),
        By::Person => t("Written by you").to_owned(),
        By::Moved => phrase("From your earlier vault: {}", &[&memory.source.words]),
    }];
    if !memory.site.is_empty() {
        parts.push(phrase("On {} only", &[&memory.site]));
    }
    if memory.pinned {
        parts.push(t("Pinned").to_owned());
    }
    parts.join(" · ")
}

/// One memory: its words, where it came from, and Edit, Pin or Unpin, and Delete.
fn memory_row(
    index: usize,
    memory: &Memory,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let id = &memory.id;
    let name = |what: &str| SharedString::from(format!("{what}-{}-{index}", memory.kind.name()));
    let (pin_key, pin_label) = if memory.pinned {
        ("memory-unpin", "Unpin")
    } else {
        ("memory-pin", "Pin")
    };
    let controls = vec![
        button(
            tk,
            medium,
            name("memory-edit"),
            t("Edit"),
            open_sheet(cx, format!("{EDIT}{id}")),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            name(pin_key),
            t(pin_label),
            set(cx, pin_key, id.clone()),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            name("memory-delete"),
            t("Delete"),
            open_sheet(cx, format!("{DELETE}{id}")),
        )
        .into_any_element(),
    ];
    row(
        tk,
        medium,
        memory.text.clone(),
        Some(source(memory).into()),
        controls,
    )
}

/// The sheet open over Memory Vault, if one is.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if let Some(id) = open.strip_prefix(DELETE) {
        return Some(confirm_sheet(
            look,
            cx,
            ("memory-delete", id.to_owned()),
            ("Delete", "Delete this memory?"),
        ));
    }
    if let Some(id) = open.strip_prefix(EDIT) {
        let folder = snap.folder.as_ref()?;
        let kept = memories::load(folder);
        let memory = kept.memories.iter().find(|memory| memory.id == id)?;
        return Some(edit_sheet(memory, look, cx));
    }
    vault::sheet(&open, snap, look, cx)
}

/// The sheet that edits a memory, which pins it.
fn edit_sheet(memory: &Memory, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let form_id = format!("{EDIT}{}", memory.id);
    let kind = look
        .browser
        .settings_fields
        .pick(&form_id, "kind")
        .map_or_else(|| memory.kind.name().to_owned(), |value| value.to_string());
    let form = SettingsForm {
        id: form_id.clone().into(),
        key: "memory-edit",
        fixed: vec![
            ("id", memory.id.clone().into()),
            ("kind", kind.clone().into()),
        ],
        fields: vec![("text", memory.text.clone().into())],
    };
    let kinds = pick_menu(
        look,
        cx,
        (
            form_id.clone().into(),
            "kind",
            SharedString::from(format!("{form_id}-kind")),
        ),
        &KINDS,
        &kind,
    );
    let body = vec![
        Labeled::new(plain(tk), t("Kind"), kinds).into_any_element(),
        Labeled::new(
            plain(tk),
            t("Memory"),
            form_field(look, cx, &form, ("text", "", px(384.))),
        )
        .into_any_element(),
    ];
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    sheet_over(
        tk,
        (
            t("Edit the memory").into(),
            Some(t("A memory you edit is pinned: Sid keeps it as you wrote it.").into()),
        ),
        body,
        actions,
    )
    .into_any_element()
}
