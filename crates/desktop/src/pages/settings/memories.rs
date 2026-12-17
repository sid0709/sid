//! The memories of Settings > Memory Vault (docs/diary-memory-keys.md §5.4): what the agent remembers for the person,
//! by kind, each with where it came from, to edit (which pins it), pin, delete or add; and the switch that lets the
//! Memory Vault's writer keep memories by itself after each task. The page reads the file as it is drawn, and its
//! forms change it before the page comes back (`operations/memories.rs`).

use sid_harness::memories::{self, By, Kind, Memory};

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

const BACK: &str = "memory";

/// The kinds a memory may be, as a list of choices.
const KINDS: [(&str, &str); 3] = [
    ("instruction", "Instruction"),
    ("preference", "Preference"),
    ("fact", "Fact"),
];

/// The memories' part of the page; nothing in a window that keeps none.
pub(super) fn section(snap: &PageSnapshot) -> String {
    let Some(folder) = snap.folder.as_ref().filter(|_| !snap.guest) else {
        return String::new();
    };
    let kept = memories::load(folder);
    let automatic = row(
        "Keep memories by themselves",
        "After each task, Sid keeps what will matter later from what you said: how it should work for you, what you like, and facts about you. It never keeps a password, a code, or a card or account number.",
        &switch("memory-automatic", BACK, "Keep memories by themselves", kept.automatic),
    );
    let fields = select("kind", "Kind", &KINDS, "preference")
        + &input("text", "Memory", "", "Aisle seats on flights.");
    let add = row("Add a memory", "", &form("memory-add", BACK, &fields, "Add"));
    let mut out = group(
        "Memories",
        "What the agent remembers for you, and keeps to in every task.",
        &(automatic + &add),
    );
    for (kind, title) in [
        (Kind::Instruction, "Instructions"),
        (Kind::Preference, "Preferences"),
        (Kind::Fact, "Facts"),
    ] {
        let rows: String = kept
            .memories
            .iter()
            .filter(|memory| memory.kind == kind)
            .map(memory_row)
            .collect();
        if !rows.is_empty() {
            out.push_str(&group(title, "", &rows));
        }
    }
    out
}

/// Where a memory came from, and how it holds.
fn source(memory: &Memory) -> String {
    let mut parts = vec![match memory.source.by {
        By::Ai if memory.source.day.is_empty() => t("Kept by Sid").to_owned(),
        By::Ai => phrase("Kept by Sid on {}", &[&memory.source.day]).plain().to_owned(),
        By::Person => t("Written by you").to_owned(),
        By::Moved => phrase("From your earlier vault: {}", &[&memory.source.words]).plain().to_owned(),
    }];
    if !memory.site.is_empty() {
        parts.push(phrase("On {} only", &[&memory.site]).plain().to_owned());
    }
    if memory.pinned {
        parts.push(t("Pinned").to_owned());
    }
    parts.join(" · ")
}

/// One memory: its words, where it came from, and what may be done with it.
fn memory_row(memory: &Memory) -> String {
    let id = &memory.id;
    let edit_form = format!(
        r#"<form class="annotation-edit" method="post" action="{}"><!--sid-form-token-->{}{}<textarea class="field" name="text" rows="4" maxlength="{}" aria-label="{}">{}</textarea><div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("memory-edit", BACK)),
        hidden("id", id),
        select("kind", "Kind", &KINDS, memory.kind.name()),
        memories::OWN_CHARS,
        esc(t("Memory")),
        esc(&memory.text),
        cancel_button(),
        esc(t("Save")),
    );
    let edit = sheet(
        "Edit",
        "Edit the memory",
        "A memory you edit is pinned: Sid keeps it as you wrote it.",
        &edit_form,
        None,
    );
    let pin = if memory.pinned {
        submit("memory-unpin", id, BACK, "Unpin")
    } else {
        submit("memory-pin", id, BACK, "Pin")
    };
    let delete = confirm("memory-delete", id, BACK, "Delete", "Delete this memory?");
    format!(
        r#"<div class="row"><div class="texts"><strong class="diary-text">{}</strong><span class="detail">{}</span></div><div class="form-controls">{edit}{pin}{delete}</div></div>"#,
        esc(&memory.text),
        esc(&source(memory)),
    )
}

#[cfg(test)]
mod tests {
    use sid_harness::memories::Source;

    use super::*;

    #[test]
    fn the_memories_are_drawn_by_kind_with_where_each_came_from() {
        let folder = tempfile::tempdir().unwrap();
        memories::change(folder.path(), |kept| {
            let by = |by| Source { by, day: "2026-12-17".into(), ..Source::default() };
            kept.add(Kind::Fact, "Lives in <Mapo-gu>.", "", by(By::Person), 1).unwrap();
            kept.add(Kind::Instruction, "Answer in Korean.", "", by(By::Ai), 1).unwrap();
            kept.add(Kind::Preference, "Fast delivery.", "shop.example", by(By::Ai), 1).unwrap();
        })
        .unwrap();
        let mut snap = crate::pages::snapshot(&browser_core::Profile::default(), false, "", "", false, true);
        snap.folder = Some(folder.path().to_path_buf());
        let html = section(&snap);
        let at = |part: &str| html.find(part).unwrap_or_else(|| panic!("{part}: {html}"));
        assert!(at("Instructions") < at("Preferences") && at("Preferences") < at("Facts"));
        assert!(html.contains("Lives in &lt;Mapo-gu&gt;.") && html.contains("Written by you · Pinned"), "{html}");
        assert!(html.contains("Kept by Sid on 2026-12-17 · On shop.example only"), "{html}");
        assert!(html.contains(r#"value="memory-automatic""#) || html.contains("memory-automatic"));
        snap.guest = true;
        assert_eq!(section(&snap), "", "a guest keeps no memories");
    }
}
