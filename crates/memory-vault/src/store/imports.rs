use std::path::PathBuf;

use crate::{
    book::MergePlan,
    import::{self, ImportEvent, Limits},
};

use super::{Activity, ImportRun, JobKind, Message, PendingImport, Store, counted};

impl Store {
    /// Brings files and folders into the vault. A folder is looked through first, and a big one
    /// waits for the person's yes (`pending`).
    pub fn import(&mut self, paths: &[PathBuf]) {
        if self.waiting() {
            return;
        }
        let sources: Vec<PathBuf> = paths.iter().filter(|path| path.exists()).cloned().collect();
        if sources.is_empty() {
            return;
        }
        if sources.iter().any(|source| source.is_dir()) {
            self.look(sources);
        } else {
            self.begin(sources);
        }
    }

    pub fn confirm_pending_import(&mut self) {
        if self.is_busy() {
            return;
        }
        if let Some(waiting) = self.pending.take() {
            self.begin(waiting.sources);
        }
    }

    /// Drops the import that waits for a yes. Does nothing when none does.
    pub fn cancel_pending_import(&mut self) {
        if self.pending.take().is_some() {
            self.touch();
        }
    }

    fn look(&mut self, sources: Vec<PathBuf>) {
        self.activity = Activity::Looking;
        let looked = sources.clone();
        self.start(JobKind::Looking(sources), move |outbox, _| {
            let plan = import::plan(&looked, &Limits::default()).map(|plan| plan.summary());
            let _ = outbox.send(Message::Looked(plan));
        });
    }

    pub(super) fn look_ended(
        &mut self,
        sources: Vec<PathBuf>,
        plan: Option<Result<ImportEvent, String>>,
    ) {
        self.job = None;
        self.activity = Activity::Idle;
        self.touch();
        match plan {
            Some(Err(message)) => self.say(message),
            Some(Ok(ImportEvent::Plan {
                files,
                notes,
                bytes,
                skipped,
            })) => {
                if files + notes == 0 {
                    self.say(if skipped > 0 {
                        format!("Nothing to import: all {skipped} items were left out (hidden files, links, or kinds the vault does not keep).")
                    } else {
                        "Nothing to import.".to_owned()
                    });
                } else if files + notes >= self.confirm_above {
                    self.pending = Some(PendingImport {
                        sources,
                        files,
                        notes,
                        bytes,
                        skipped,
                    });
                } else {
                    self.begin(sources);
                }
            }
            _ => self.say("The importer stopped unexpectedly."),
        }
    }

    fn begin(&mut self, sources: Vec<PathBuf>) {
        self.importing = ImportRun::default();
        self.report.clear();
        self.activity = Activity::Importing { done: 0, total: 0 };
        let into = self.disk().root;
        self.start(JobKind::Importing, move |outbox, cancelled| {
            let mut emit = |event: ImportEvent| {
                let _ = outbox.send(Message::Import(event));
            };
            match import::plan(&sources, &Limits::default()) {
                Ok(plan) => {
                    emit(plan.summary());
                    import::apply(&plan, &into, cancelled, &mut emit);
                }
                Err(why) => emit(ImportEvent::Error(why)),
            }
            let _ = outbox.send(Message::Ended);
        });
    }

    pub(super) fn import_events(&mut self, events: &[ImportEvent]) {
        if events.is_empty() {
            return;
        }
        let run = &mut self.importing;
        for event in events {
            match event {
                ImportEvent::Plan { files, notes, .. } => run.total = files + notes,
                ImportEvent::Skipped { path, reason } => {
                    run.skipped.push((path.clone(), reason.clone()));
                }
                ImportEvent::File { .. } | ImportEvent::Note { .. } => run.seen += 1,
                ImportEvent::Done { .. } => run.finished = Some(event.clone()),
                ImportEvent::Error(message) => run.error = Some(message.clone()),
            }
        }
        run.refused += self.book.apply(events);
        self.activity = Activity::Importing {
            done: self.importing.seen,
            total: self.importing.total,
        };
        self.changed(true);
    }

    pub(super) fn import_ended(&mut self, cancelled: bool) {
        self.job = None;
        self.activity = Activity::Idle;
        self.flush();
        self.touch();
        let run = std::mem::take(&mut self.importing);
        if let Some(message) = run.error {
            self.say(message);
        } else if cancelled {
            self.report = vec![format!(
                "Stopped. {} of {} were in before that.",
                run.seen, run.total
            )];
        } else if let Some(ImportEvent::Done {
            new,
            replaced,
            same,
            notes,
            skipped,
            ..
        }) = run.finished
        {
            let mut line = format!("Imported {}", counted(new, "new file"));
            if replaced > 0 {
                line.push_str(&format!(", {replaced} replaced"));
            }
            if same > 0 {
                line.push_str(&format!(", {same} already there"));
            }
            if notes > 0 {
                line.push_str(&format!(", {} as notes", counted(notes, "text file")));
            }
            let mut report = vec![line + "."];
            if skipped > 0 {
                report.push(format!("{skipped} left out:"));
                report.extend(
                    run.skipped
                        .iter()
                        .take(6)
                        .map(|(path, reason)| format!("{path} \u{2014} {reason}")),
                );
                if run.skipped.len() > 6 {
                    report.push(format!("and {} more", run.skipped.len() - 6));
                }
            }
            if run.refused > 0 {
                report.push(format!(
                    "{} could not be placed because a note or a private note has that name.",
                    run.refused
                ));
            }
            self.report = report;
        } else {
            self.say("The importer stopped unexpectedly.");
        }
    }

    /// Copies what another profile's vault (`source`) has into this one, and leaves that one as
    /// it was. Notes come as notes; a private note comes with its words, read from the other
    /// vault's keychain item and kept in this one's under an id of its own; a file comes as a copy
    /// in this vault's folder, with its memo, its lock and, when this vault has no starred file,
    /// its star. What this vault has under the same name is not touched. `label` names the other
    /// vault in the report.
    pub fn import_vault(&mut self, source: &mut Store, label: &str) {
        if self.waiting() {
            return;
        }
        if let Some(reason) = &self.blocked {
            let notice = format!("What you change in the vault is not saved: {reason}.");
            self.say(notice);
            return;
        }
        source.flush();
        let plan = self.book.plan_merging(source.entries());
        let (mut open_notes, mut private_notes, mut files) = (0, 0, 0);
        let mut failures: Vec<(String, String)> = Vec::new();
        let mut fail = |path: &str, why: &str| failures.push((path.to_owned(), why.to_owned()));
        const NO_NAME: &str = "the name leaves no path to keep the note under";
        for entry in &plan.additions {
            if entry.is_note() && !entry.private {
                if self
                    .book
                    .add_note(&entry.path, &entry.text, false, None)
                    .is_some()
                {
                    open_notes += 1;
                } else {
                    fail(&entry.path, NO_NAME);
                }
            } else if entry.is_note() {
                let Some(note) = self.book.add_note(&entry.path, "", true, Some(&entry.id)) else {
                    fail(&entry.path, NO_NAME);
                    continue;
                };
                // A private note with nothing saved yet comes as it is: open it to type the value.
                if let Some(value) = source
                    .secrets
                    .get(&entry.id)
                    .filter(|value| !value.is_empty())
                {
                    if !self.secrets.set(&note.id, &value) {
                        self.book.remove(&note.id);
                        fail(&entry.path, "the Keychain would not keep its value");
                        continue;
                    }
                    self.stored_secrets.insert(note.id);
                }
                private_notes += 1;
            } else {
                if !source.disk().exists(&entry.path) {
                    fail(
                        &entry.path,
                        "its copy is missing from the other vault\u{2019}s folder",
                    );
                    continue;
                }
                if let Err(error) = self
                    .disk()
                    .copy(&source.disk().path(&entry.path), &entry.path)
                {
                    fail(&entry.path, &error.to_string());
                    continue;
                }
                let star = entry.star && !self.book.entries().iter().any(|mine| mine.star);
                if self
                    .book
                    .add_file(
                        &entry.path,
                        &entry.sha256,
                        &entry.memo,
                        star,
                        entry.lock,
                        entry.analyzed,
                    )
                    .is_some()
                {
                    files += 1;
                } else {
                    self.disk().remove(&entry.path);
                    fail(&entry.path, "the name is taken here");
                }
            }
        }
        if open_notes + private_notes + files > 0 {
            self.changed(false);
        }
        self.report = copy_report(label, &plan, open_notes, private_notes, files, &failures);
        self.touch();
    }
}

fn copy_report(
    label: &str,
    plan: &MergePlan,
    notes: usize,
    private_notes: usize,
    files: usize,
    failures: &[(String, String)],
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut brought = Vec::new();
    if notes + private_notes > 0 {
        let mut part = counted(notes + private_notes, "note");
        if private_notes > 0 {
            part.push_str(&format!(" ({private_notes} private)"));
        }
        brought.push(part);
    }
    if files > 0 {
        brought.push(counted(files, "file"));
    }
    lines.push(if !brought.is_empty() {
        format!("Brought in {} from {label}.", brought.join(" and "))
    } else if plan.additions.is_empty() && plan.same.is_empty() && plan.clashes.is_empty() {
        format!("The vault of {label} has nothing in it to bring in.")
    } else {
        format!("Nothing new came from {label}.")
    });
    match plan.same.len() {
        0 => {}
        1 => lines.push("1 was here already.".to_owned()),
        n => lines.push(format!("{n} were here already.")),
    }
    if !plan.clashes.is_empty() {
        let one = plan.clashes.len() == 1;
        let mut named = plan
            .clashes
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if plan.clashes.len() > 4 {
            named.push_str(&format!(" and {} more", plan.clashes.len() - 4));
        }
        lines.push(format!(
            "{} kept as {} here, since this vault has something else under {}: {named}",
            plan.clashes.len(),
            if one { "it is" } else { "they are" },
            if one { "that name" } else { "those names" },
        ));
    }
    lines.extend(
        failures
            .iter()
            .take(5)
            .map(|(path, why)| format!("{path} \u{2014} {why}")),
    );
    if failures.len() > 5 {
        lines.push(format!(
            "and {} more could not be brought in",
            failures.len() - 5
        ));
    }
    lines
}
