use crate::private_data::RecordKind;

use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Memory Vault",
            "Saved notes belong to regular profiles.",
            "",
        ));
    }
    let share = row(
        "Share saved notes with the agent",
        "When enabled, the configured model receives the text of these notes on the next run.",
        &switch(
            "agent-share-vault",
            "memory",
            "Share saved notes with the agent",
            snap.preferences.agent.share_vault,
        ),
    );
    let mut notes: String = snap.private_rows.iter().filter(|entry| entry.kind == RecordKind::Note).map(|entry| {
        let remove = format!(
            r#"<details class="confirm"><summary class="button">Delete</summary><div>{}</div></details>"#,
            form("private-delete", "memory", &(hidden("id", &entry.id) + &hidden("kind", "note")), "Delete note")
        );
        let controls = submit("agent-view-note", &entry.id, "memory", "Read") + &remove;
        row(&entry.title, &entry.detail, &format!(r#"<div class="form-controls">{controls}</div>"#))
    }).collect();
    for note in &snap.preferences.agent.notes {
        notes.push_str(&row(
            &note.title,
            "Note saved by an earlier version",
            &confirm(
                "agent-note-remove",
                &note.title,
                "memory",
                "Delete",
                "Delete this note?",
            ),
        ));
    }
    let form_controls = hidden("kind", "note")
        + &input("title", "Note title", "", "Title")
        + r#"<textarea class="field" name="value" rows="3" maxlength="4000" aria-label="Note text" placeholder="A preference or detail for Sid"></textarea>"#;
    let add = row(
        "Add or update a note",
        "Use the same title to replace an existing vault note.",
        &form("private-save", "memory", &form_controls, "Save"),
    );
    let import = row(
        "Import a text file",
        "Save a UTF-8 text or Markdown file in the vault.",
        &submit("agent-import", "note", "memory", "Import…"),
    );
    group("Memory Vault", "", &(share + &notes + &add + &import))
}
