//! The vault as the settings page draws it. The page filters and opens folders itself; everything
//! else it shows is said here.

use std::collections::HashSet;

use memory_vault::{
    Activity, Entry, Store,
    names::{name_of, split_name},
    text::fold,
    tree::{Row, rows},
};
use serde_json::{Value, json};

/// The most characters of a note's words the list shows.
const EXCERPT: usize = 200;

/// Another profile, whose vault may be copied into this one.
pub(crate) struct Other {
    pub id: u64,
    pub name: String,
    pub notes: usize,
    pub private_notes: usize,
    pub files: usize,
}

pub(crate) fn view(store: &Store, profile: &str, others: &[Other]) -> Value {
    let book = store.book();
    let list: Vec<Value> = rows(store.entries(), &HashSet::new(), true)
        .into_iter()
        .filter_map(|row| match row {
            Row::Folder {
                key, name, depth, ..
            } => Some(json!({
                "kind": "folder",
                "key": key,
                "name": name,
                "depth": depth,
                "analyzed": book.analyzed_under(&key),
            })),
            Row::Entry { id, name, depth } => book
                .entry(&id)
                .map(|entry| line(store, entry, &name, depth)),
        })
        .collect();
    json!({
        "profile": profile,
        "notice": store.notice(),
        "activity": activity(store.activity()),
        "busy": store.is_busy(),
        "report": store.report(),
        "ask": ask(store),
        "undescribed": store.undescribed_count(),
        "files": book.file_count(),
        "notes": book.note_count(),
        "rows": list,
        "others": others.iter().map(|other| copying(other, profile)).collect::<Vec<_>>(),
    })
}

fn line(store: &Store, entry: &Entry, name: &str, depth: usize) -> Value {
    let open = if entry.private { "" } else { &entry.text };
    let haystack = fold(&format!("{}\n{}\n{open}", entry.path, entry.memo));
    if entry.is_file() {
        return json!({
            "kind": "file",
            "id": entry.id,
            "name": name,
            "depth": depth,
            "icon": icon(name),
            "memo": entry.memo,
            "star": entry.star,
            "lock": entry.lock,
            "analyzed": entry.analyzed,
            "missing": !store.disk().exists(&entry.path),
            "find": haystack,
        });
    }
    json!({
        "kind": "note",
        "id": entry.id,
        "name": name,
        "path": entry.path,
        "depth": depth,
        "private": entry.private,
        "stored": entry.private && store.has_secret(&entry.id),
        "excerpt": excerpt(store, entry),
        "find": haystack,
    })
}

fn icon(name: &str) -> &'static str {
    match split_name(name_of(name)).1.to_lowercase().as_str() {
        ".pdf" => "doc.richtext",
        ".doc" | ".docx" | ".rtf" | ".odt" | ".pages" => "doc.text",
        ".png" | ".jpg" | ".jpeg" | ".heic" | ".gif" | ".webp" => "photo",
        ".txt" | ".md" => "doc.plaintext",
        _ => "doc",
    }
}

fn excerpt(store: &Store, note: &Entry) -> String {
    if note.private {
        return if store.has_secret(&note.id) {
            "Private. Saved in the Keychain; the agent asks you before it types it."
        } else {
            "Private. Nothing saved yet: open it to type the value."
        }
        .to_owned();
    }
    let text = note.text.trim();
    if text.is_empty() {
        "Empty".to_owned()
    } else {
        text.chars().take(EXCERPT).collect()
    }
}

fn activity(activity: Activity) -> Value {
    let progress = |word: &str, done: usize, total: usize| {
        let text = if total > 0 {
            format!("{word} {done} of {total}\u{2026}")
        } else {
            format!("{word}\u{2026}")
        };
        json!({ "text": text, "done": done.min(total), "total": total })
    };
    match activity {
        Activity::Idle => Value::Null,
        Activity::Looking => {
            json!({ "text": "Looking through what you chose\u{2026}", "done": 0, "total": 0 })
        }
        Activity::Importing { done, total } => progress("Importing", done, total),
        Activity::Reading { done, total } => progress("Reading", done, total),
        Activity::Describing { done, total } => progress("Writing memos:", done, total),
    }
}

/// The question that waits for the person's yes: a big import, or a description that costs.
fn ask(store: &Store) -> Value {
    if let Some(waiting) = store.pending() {
        return json!({
            "kind": "import",
            "title": format!("Import {} files?", waiting.files + waiting.notes),
            "message": format!(
                "That is about {} in all. {} more items will be left out (hidden files, links, and kinds the vault does not keep).",
                megabytes(waiting.bytes),
                waiting.skipped
            ),
            "yes": "Import",
        });
    }
    if let Some(waiting) = store.pending_describe() {
        return json!({
            "kind": "analyze",
            "title": format!("Write memos for {} files?", waiting.files()),
            "message": waiting.question,
            "yes": "Analyze",
        });
    }
    Value::Null
}

fn megabytes(bytes: u64) -> String {
    if bytes < 1_000_000 {
        format!("{} KB", (bytes / 1_000).max(1))
    } else {
        format!("{} MB", bytes / 1_000_000)
    }
}

/// Another profile in the Import menu, and what is asked before its vault is copied in.
fn copying(other: &Other, profile: &str) -> Value {
    let counted =
        |count: usize, word: &str| format!("{count} {word}{}", if count == 1 { "" } else { "s" });
    let empty = other.notes + other.files == 0;
    let label = if empty {
        format!("{} (empty)", other.name)
    } else {
        format!(
            "{} ({}, {})",
            other.name,
            counted(other.notes, "note"),
            counted(other.files, "file")
        )
    };
    let mut what = counted(other.notes, "note");
    if other.private_notes > 0 {
        what.push_str(&format!(" ({} private)", other.private_notes));
    }
    what.push_str(&format!(" and {}", counted(other.files, "file")));
    json!({
        "id": other.id,
        "label": label,
        "empty": empty,
        "title": format!("Copy the vault of \u{201C}{}\u{201D} into \u{201C}{profile}\u{201D}?", other.name),
        "message": format!(
            "Adds its {what} to this vault. A private note\u{2019}s words are copied through the Keychain. Whatever this vault has under the same name stays as it is, and the vault of \u{201C}{}\u{201D} is not changed.",
            other.name
        ),
        "yes": format!("Copy into \u{201C}{profile}\u{201D}"),
    })
}
