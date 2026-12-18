//! Memory Vault's vault in GPUI, drawn from the state the window hands its pages
//! (`vault::view`): its notice, its head with Import, Add note and Analyze, what it is doing, its
//! report and the question that waits for a yes, and the list of folders, files and notes (searched
//! as typed, files dropped on it imported), each with its buttons; and the sheets they open. Its
//! requests are the page's (`vault::Request`), answered by the window as a page's are.

use design_ui::{IconButton, Progress};
use gpui::{AnyElement, ClickEvent, Context, ExternalPaths, SharedString, div, prelude::*, px};
use serde_json::Value;

mod sheets;

pub(super) use sheets::sheet;

use super::super::{
    Look,
    forms::primary_button,
    parts::{Press, button, card, plain, row},
    wire::{form_field, open_sheet},
};
use crate::{
    locale::{message, phrase, t},
    pages::PageSnapshot,
    vault::Request,
    window::{BrowserWindow, SettingsForm},
};

/// The sheets: importing, copying the vault of the profile named after this, a note (none after
/// it for a new one), a file's memo or more of it, and removing an entry or a folder.
pub(super) const IMPORT: &str = "vault-import";
pub(super) const COPY: &str = "vault-copy:";
pub(super) const NOTE: &str = "vault-note:";
pub(super) const MEMO: &str = "vault-memo:";
pub(super) const FILE: &str = "vault-file:";
pub(super) const REMOVE: &str = "vault-remove:";
pub(super) const REMOVE_FOLDER: &str = "vault-remove-folder:";
/// The search over the list, typed in a form of its own that is never sent.
const FILTER: &str = "vault-filter";

/// What a press asks of the vault.
fn ask(cx: &Context<BrowserWindow>, request: impl Fn() -> Request + 'static) -> Press {
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.vault_request(request(), window, cx)
    }))
}

/// The same, from a sheet, which then closes.
pub(super) fn ask_and_close(
    cx: &Context<BrowserWindow>,
    request: impl Fn() -> Request + 'static,
) -> Press {
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.vault_request(request(), window, cx);
        view.close_settings_sheet(window, cx);
    }))
}

/// A request's own name, as the page makes one.
pub(super) fn request_id() -> String {
    format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    )
}

pub(super) fn state_of(snap: &PageSnapshot) -> Option<Value> {
    snap.vault
        .as_deref()
        .and_then(|state| serde_json::from_str(state).ok())
}

pub(super) fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// What the page says under the vault's name.
fn detail(profile: Option<&str>) -> String {
    let head = match profile {
        None => t("What the agent may draw on for you in this profile.").to_owned(),
        Some(name) => phrase(
            "What the agent may draw on for you in the \u{201C}{}\u{201D} profile.",
            &[&name],
        ),
    };
    let rest = t(
        "Every profile keeps a vault of its own, so what is kept here is never seen by the agent in another profile\u{2019}s windows. Paste text as a note, or import files and whole folders: a file keeps its folder and its name, so a form is handed \u{201C}Stanley Wang.pdf\u{201D}, not a renamed copy. The agent reads a note\u{2019}s words and each file\u{2019}s path and memo (one line on what the file is, which it chooses the file by). It never reads inside a file. Analyze writes the memos for you.",
    );
    format!("{head} {rest}")
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let Some(state) = state_of(snap) else {
        return vec![
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t("Memory vault"),
                    Some(t("Loading").into()),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
    };
    let mut cards = Vec::new();
    if let Some(notice) = state["notice"].as_str().filter(|notice| !notice.is_empty()) {
        let ok = button(
            tk,
            medium,
            "vault-notice-ok",
            t("OK"),
            ask(cx, || Request::DismissNotice),
        );
        cards.push(
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    message(notice.to_owned()),
                    None,
                    vec![ok.into_any_element()],
                )],
            )
            .into_any_element(),
        );
    }
    let busy = state["busy"].as_bool().unwrap_or(false);
    let undescribed = state["undescribed"].as_u64().unwrap_or(0);
    let head_controls = vec![
        button(
            tk,
            medium,
            "vault-import",
            t("Import"),
            open_sheet(cx, IMPORT),
        )
        .disabled(busy)
        .into_any_element(),
        button(
            tk,
            medium,
            "vault-add-note",
            t("Add note"),
            open_sheet(cx, NOTE),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            "vault-analyze",
            t("Analyze"),
            ask(cx, || Request::AnalyzeAll),
        )
        .disabled(busy || undescribed == 0)
        .into_any_element(),
    ];
    let mut head = vec![row(
        tk,
        medium,
        t("Memory vault"),
        Some(detail(state["profile"].as_str()).into()),
        head_controls,
    )];
    if let Some(activity) = state["activity"].as_object() {
        let stop = button(
            tk,
            medium,
            "vault-stop",
            t("Stop"),
            ask(cx, || Request::Stop),
        );
        let done = activity.get("done").and_then(Value::as_u64).unwrap_or(0);
        let total = activity.get("total").and_then(Value::as_u64).unwrap_or(0);
        let words = message(activity.get("text").map(text).unwrap_or_default());
        let mut slot = div().flex().flex_col().child(row(
            tk,
            medium,
            words,
            None,
            vec![stop.into_any_element()],
        ));
        if total > 0 {
            slot = slot.child(
                div()
                    .px(design_tokens::row::PAD_X)
                    .pb(design_tokens::row::PAD_Y)
                    .child(Progress::new(plain(tk), done as f32 / total as f32, tk.ink)),
            );
        }
        head.push(slot.into_any_element());
    }
    if let Some(report) = state["report"].as_str().filter(|report| !report.is_empty()) {
        let ok = button(
            tk,
            medium,
            "vault-report-ok",
            t("OK"),
            ask(cx, || Request::DismissReport),
        );
        head.push(row(
            tk,
            medium,
            message(report.to_owned()),
            None,
            vec![ok.into_any_element()],
        ));
    }
    if let Some(question) = state["ask"].as_object() {
        let import = question.get("kind").and_then(Value::as_str) == Some("import");
        let cancel = button(
            tk,
            medium,
            "vault-ask-cancel",
            t("Cancel"),
            ask(cx, move || {
                if import {
                    Request::CancelImport
                } else {
                    Request::CancelAnalyze
                }
            }),
        );
        let yes = primary_button(
            tk,
            medium,
            "vault-ask-yes",
            message(question.get("yes").map(text).unwrap_or_default()),
            ask(cx, move || {
                if import {
                    Request::ConfirmImport
                } else {
                    Request::ConfirmAnalyze
                }
            }),
        );
        head.push(row(
            tk,
            medium,
            message(question.get("title").map(text).unwrap_or_default()),
            Some(message(question.get("message").map(text).unwrap_or_default()).into()),
            vec![cancel.into_any_element(), yes.into_any_element()],
        ));
    }
    cards.push(card(tk, head).into_any_element());
    cards.push(list(&state, look, cx));
    cards
}

/// The list of folders, files and notes, narrowed as a search is typed; files dropped on it are
/// imported.
fn list(state: &Value, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let typed = look
        .browser
        .settings_fields
        .field(FILTER, "q")
        .map(|field| field.read(cx).text().trim().to_lowercase())
        .unwrap_or_default();
    let words: Vec<&str> = typed.split_whitespace().collect();
    let filter = SettingsForm {
        id: FILTER.into(),
        key: FILTER,
        fixed: Vec::new(),
        fields: vec![("q", SharedString::default())],
    };
    let mut rows = vec![row(
        tk,
        medium,
        SharedString::default(),
        None,
        vec![form_field(
            look,
            cx,
            &filter,
            ("q", t("Filter by name, memo or words"), px(300.)),
        )],
    )];
    let entries = state["rows"].as_array().cloned().unwrap_or_default();
    let mut shown = 0;
    for (index, entry) in entries.iter().enumerate() {
        let kind = entry["kind"].as_str().unwrap_or_default();
        let found = entry["find"].as_str().unwrap_or_default();
        if !words.is_empty() && (kind == "folder" || !words.iter().all(|word| found.contains(word)))
        {
            continue;
        }
        let depth = entry["depth"].as_u64().unwrap_or(0) as usize;
        let name = format!("{}{}", "\u{2003}".repeat(depth), text(&entry["name"]));
        shown += 1;
        rows.push(match kind {
            "folder" => {
                let key = text(&entry["key"]);
                let remove = button(
                    tk,
                    medium,
                    ("vault-folder-remove", index),
                    t("Remove"),
                    open_sheet(cx, format!("{REMOVE_FOLDER}{key}")),
                );
                row(tk, medium, name, None, vec![remove.into_any_element()])
            }
            "file" => file_row(index, entry, name, look, cx),
            _ => {
                let id = text(&entry["id"]);
                let controls = vec![
                    button(
                        tk,
                        medium,
                        ("vault-note-edit", index),
                        t("Edit"),
                        open_sheet(cx, format!("{NOTE}{id}")),
                    )
                    .into_any_element(),
                    button(
                        tk,
                        medium,
                        ("vault-note-remove", index),
                        t("Remove"),
                        open_sheet(cx, format!("{REMOVE}{id}")),
                    )
                    .into_any_element(),
                ];
                row(
                    tk,
                    medium,
                    name,
                    Some(message(text(&entry["excerpt"])).into()),
                    controls,
                )
            }
        });
    }
    if shown == 0 && words.is_empty() {
        rows.push(row(
            tk,
            medium,
            SharedString::default(),
            Some(t("Nothing here yet. Add a note, import files or a folder, or drop them on this card.").into()),
            Vec::new(),
        ));
    }
    rows.push(row(
        tk,
        medium,
        SharedString::default(),
        Some(t("The agent never reads a private note: it asks you in the chat before it types one into a page. A locked file is attached only after you say yes there.").into()),
        Vec::new(),
    ));
    div()
        .id("vault-list")
        .on_drop(cx.listener(|view, paths: &ExternalPaths, _, cx| {
            view.import_into_vault(paths.paths().to_vec(), cx);
        }))
        .child(card(tk, rows))
        .into_any_element()
}

/// A file: its name, its memo or why it has none, whether the agent attaches it first or asks
/// first, and its memo and more.
fn file_row(
    index: usize,
    entry: &Value,
    name: String,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let id = text(&entry["id"]);
    let memo = text(&entry["memo"]);
    let detail = if entry["missing"].as_bool().unwrap_or(false) {
        t("The copy is missing from the vault’s folder. Remove this file and import it again.")
            .to_owned()
    } else if memo.is_empty() {
        t("No memo yet. Type one line on what this file is.").to_owned()
    } else if entry["analyzed"].as_bool().unwrap_or(false) {
        format!("{memo} · {}", t("Analyzed"))
    } else {
        memo
    };
    let star = entry["star"].as_bool().unwrap_or(false);
    let lock = entry["lock"].as_bool().unwrap_or(false);
    let (star_id, lock_id) = (id.clone(), id.clone());
    let controls = vec![
        IconButton::new(
            plain(tk),
            ("vault-star", index),
            if star { "ui/star-fill" } else { "ui/star" },
        )
        .on_click(ask(cx, move || Request::Star(star_id.clone())))
        .into_any_element(),
        IconButton::new(
            plain(tk),
            ("vault-lock", index),
            if lock { "ui/lock" } else { "ui/lock-open" },
        )
        .on_click(ask(cx, move || Request::Lock(lock_id.clone())))
        .into_any_element(),
        button(
            tk,
            medium,
            ("vault-memo", index),
            t("Memo"),
            open_sheet(cx, format!("{MEMO}{id}")),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            ("vault-more", index),
            t("More"),
            open_sheet(cx, format!("{FILE}{id}")),
        )
        .into_any_element(),
    ];
    row(tk, medium, name, Some(detail.into()), controls)
}
