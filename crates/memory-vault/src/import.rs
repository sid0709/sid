//! Puts files and folders into the vault's folder, each under the path the person will read there.
//! A folder is imported with its own name and the folders under it, so a file keeps both its place
//! and its real name (`Resume - Stanley/Go + Rust/Stanley Wang.pdf`); that name is what an
//! employer's form is handed, so it is never changed to make room: a file with the same path and
//! the same content is already there, one with the same path and other content replaces it, and
//! the path is the identity.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

use crate::{hash::sha256_file, names::is_valid_path};

/// What an import takes and what it refuses.
#[derive(Clone, Debug)]
pub struct Limits {
    /// The biggest file taken.
    pub file_bytes: u64,
    /// The most files and notes in one import; more is refused, not cut.
    pub files: usize,
    /// The most bytes in one import.
    pub total_bytes: u64,
    /// The biggest text file that becomes a note, so that the agent can read it.
    pub note_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            file_bytes: 25 << 20,
            files: 2_000,
            total_bytes: 1 << 30,
            note_bytes: 50 << 10,
        }
    }
}

/// The extensions a folder is searched for: what a person has in a folder of documents to send. A
/// file picked by hand is taken whatever it is.
const FOLDER_EXTENSIONS: [&str; 12] = [
    "pdf", "docx", "doc", "rtf", "odt", "txt", "md", "hwp", "png", "jpg", "jpeg", "heic",
];

/// One file or note of an import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub source: PathBuf,
    /// Its path in the vault.
    pub path: String,
    pub size: u64,
    /// The text of a small text file, which becomes a note and is not copied.
    pub note: Option<String>,
}

/// What an import would do.
#[derive(Debug, Default)]
pub struct Plan {
    pub items: Vec<Item>,
    /// What was left out, with the vault path it would have had and why.
    pub skipped: Vec<(String, String)>,
    /// A hidden file is counted but not listed.
    pub hidden: usize,
}

impl Plan {
    pub fn notes(&self) -> usize {
        self.items.iter().filter(|item| item.note.is_some()).count()
    }

    pub fn bytes(&self) -> u64 {
        self.items.iter().map(|item| item.size).sum()
    }

    pub fn skipped_count(&self) -> usize {
        self.skipped.len() + self.hidden
    }

    pub fn summary(&self) -> ImportEvent {
        ImportEvent::Plan {
            files: self.items.len() - self.notes(),
            notes: self.notes(),
            bytes: self.bytes(),
            skipped: self.skipped_count(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    New,
    Replaced,
    Same,
}

/// What an import reports, as it goes.
#[derive(Clone, Debug, PartialEq)]
pub enum ImportEvent {
    Plan {
        files: usize,
        notes: usize,
        bytes: u64,
        skipped: usize,
    },
    Skipped {
        path: String,
        reason: String,
    },
    File {
        path: String,
        sha256: String,
        status: Status,
    },
    Note {
        path: String,
        text: String,
    },
    Done {
        new: usize,
        replaced: usize,
        same: usize,
        notes: usize,
        skipped: usize,
        seconds: f64,
    },
    Error(String),
}

fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

/// What an import of these files and folders would take: each folder under its own name, each file
/// picked by hand under its own name.
pub fn plan(sources: &[PathBuf], limits: &Limits) -> Result<Plan, String> {
    let mut plan = Plan::default();
    for source in sources {
        let meta = fs::metadata(source)
            .map_err(|error| format!("cannot read {}: {error}", source.display()))?;
        let name = source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty());
        if meta.is_dir() {
            let root = name.unwrap_or_else(|| "Imported".to_owned());
            walk(source, &root, limits, &mut plan, 0);
        } else {
            let name = name.ok_or_else(|| format!("{} has no name", source.display()))?;
            take(source, &name, meta.len(), true, limits, &mut plan);
        }
    }
    // The same path twice (two files of one name picked from two folders): the first stays.
    let mut seen = BTreeSet::new();
    let mut kept = Vec::with_capacity(plan.items.len());
    for item in std::mem::take(&mut plan.items) {
        if seen.insert(item.path.to_lowercase()) {
            kept.push(item);
        } else {
            plan.skipped.push((
                item.path,
                "another file of this import has the same path".to_owned(),
            ));
        }
    }
    kept.sort_by_key(|item| item.path.to_lowercase());
    plan.items = kept;
    if plan.items.len() > limits.files {
        return Err(format!(
            "{} files is more than one import takes ({}): import the folders one at a time.",
            plan.items.len(),
            limits.files
        ));
    }
    if plan.bytes() > limits.total_bytes {
        return Err(format!(
            "{} MB is more than one import takes ({} MB): import the folders one at a time.",
            plan.bytes() >> 20,
            limits.total_bytes >> 20
        ));
    }
    Ok(plan)
}

fn walk(folder: &Path, prefix: &str, limits: &Limits, plan: &mut Plan, depth: usize) {
    if depth > 32 {
        plan.skipped
            .push((prefix.to_owned(), "folders nested too deep".to_owned()));
        return;
    }
    let Ok(read) = fs::read_dir(folder) else {
        plan.skipped
            .push((prefix.to_owned(), "cannot be read".to_owned()));
        return;
    };
    let mut entries: Vec<_> = read.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}/{name}");
        // Hidden files, an editor's lock files and the system's litter are not documents.
        if name.starts_with('.')
            || name.starts_with("~$")
            || name == "Thumbs.db"
            || name == "desktop.ini"
        {
            plan.hidden += 1;
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            plan.skipped.push((path, "cannot be read".to_owned()));
            continue;
        };
        if kind.is_symlink() {
            plan.skipped.push((path, "a link".to_owned()));
        } else if kind.is_dir() {
            if name.ends_with(".app") || name.ends_with(".photoslibrary") {
                plan.skipped.push((path, "a package".to_owned()));
            } else {
                walk(&entry.path(), &path, limits, plan, depth + 1);
            }
        } else if kind.is_file() {
            match entry.metadata() {
                Ok(meta) => take(&entry.path(), &path, meta.len(), false, limits, plan),
                Err(_) => plan.skipped.push((path, "cannot be read".to_owned())),
            }
        }
    }
}

/// Takes one file into the plan, or says why it is left out.
fn take(source: &Path, path: &str, size: u64, picked: bool, limits: &Limits, plan: &mut Plan) {
    let reason = if !is_valid_path(path) {
        Some("its name is not one the vault can keep".to_owned())
    } else if !picked && !FOLDER_EXTENSIONS.contains(&extension(path).as_str()) {
        Some("not a document or an image".to_owned())
    } else if size == 0 {
        Some("empty".to_owned())
    } else if size > limits.file_bytes {
        Some(format!("larger than {} MB", limits.file_bytes >> 20))
    } else {
        None
    };
    if let Some(reason) = reason {
        plan.skipped.push((path.to_owned(), reason));
        return;
    }
    // A small text file is the person's words: a note, which the agent can read.
    let note = (matches!(extension(path).as_str(), "txt" | "md") && size <= limits.note_bytes)
        .then(|| {
            fs::read(source)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
        })
        .flatten();
    plan.items.push(Item {
        source: source.to_path_buf(),
        path: path.to_owned(),
        size,
        note,
    });
}

/// Does the plan: copies each file under `into`, and reports each through `emit`. A copy is made
/// beside its place and renamed over it, so a file is never half there. Stops between files when
/// `cancelled`, and then reports no `Done`.
pub fn apply(plan: &Plan, into: &Path, cancelled: &AtomicBool, emit: &mut dyn FnMut(ImportEvent)) {
    let started = Instant::now();
    let (mut new, mut replaced, mut same, mut notes) = (0, 0, 0, 0);
    let mut skipped = plan.skipped_count();
    for (path, reason) in &plan.skipped {
        emit(ImportEvent::Skipped {
            path: path.clone(),
            reason: reason.clone(),
        });
    }
    for item in &plan.items {
        if cancelled.load(Ordering::Relaxed) {
            return;
        }
        if let Some(text) = &item.note {
            notes += 1;
            emit(ImportEvent::Note {
                path: item.path.clone(),
                text: text.clone(),
            });
            continue;
        }
        match copy_in(item, into) {
            Ok((sha256, status)) => {
                match status {
                    Status::New => new += 1,
                    Status::Replaced => replaced += 1,
                    Status::Same => same += 1,
                }
                emit(ImportEvent::File {
                    path: item.path.clone(),
                    sha256,
                    status,
                });
            }
            Err(reason) => {
                skipped += 1;
                emit(ImportEvent::Skipped {
                    path: item.path.clone(),
                    reason,
                });
            }
        }
    }
    emit(ImportEvent::Done {
        new,
        replaced,
        same,
        notes,
        skipped,
        seconds: started.elapsed().as_secs_f64(),
    });
}

/// Puts one file in its place: new, replaced (other content under the same path) or the same.
fn copy_in(item: &Item, into: &Path) -> Result<(String, Status), String> {
    let target = into.join(&item.path);
    if target.is_dir() {
        return Err("a folder of the vault has this path".to_owned());
    }
    let parent = target
        .parent()
        .ok_or_else(|| "no place to put it".to_owned())?;
    // A file where a folder of the path must be.
    let mut inside = into.to_path_buf();
    for part in item.path.split('/').take(item.path.matches('/').count()) {
        inside.push(part);
        if inside.is_file() {
            return Err("a file of the vault is where this folder would be".to_owned());
        }
    }
    fs::create_dir_all(parent).map_err(|error| format!("cannot make the folder: {error}"))?;
    let beside = parent.join(format!(
        ".import-{}-{}",
        std::process::id(),
        item.path.len()
    ));
    fs::copy(&item.source, &beside).map_err(|error| format!("cannot copy it: {error}"))?;
    let finish = || -> Result<(String, Status), String> {
        let sha256 =
            sha256_file(&beside).map_err(|error| format!("cannot read the copy: {error}"))?;
        let status = if target.is_file() {
            let there = sha256_file(&target)
                .map_err(|error| format!("cannot read the file there: {error}"))?;
            if there == sha256 {
                Status::Same
            } else {
                Status::Replaced
            }
        } else {
            Status::New
        };
        if status != Status::Same {
            fs::rename(&beside, &target)
                .map_err(|error| format!("cannot put it in place: {error}"))?;
        }
        Ok((sha256, status))
    };
    let result = finish();
    // Whatever happened, the beside-copy is not left behind (a rename has moved it already).
    let _ = fs::remove_file(&beside);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::sha256_hex;

    fn write(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// A folder of stack folders, each holding the same name twice, and a hidden file.
    fn layout(root: &Path, stacks: usize) -> PathBuf {
        let top = root.join("Resume - Stanley");
        for i in 0..stacks {
            let stack = format!("Stack {i:03} + C# + Angular");
            write(
                &top.join(&stack).join("Stanley Wang.docx"),
                format!("docx of {stack}").as_bytes(),
            );
            write(
                &top.join(&stack).join("Stanley Wang.pdf"),
                format!("%PDF of {stack}").as_bytes(),
            );
        }
        write(&top.join(".DS_Store"), b"litter");
        top
    }

    fn run(plan: &Plan, into: &Path) -> (ImportEvent, Vec<ImportEvent>) {
        let mut events = Vec::new();
        apply(plan, into, &AtomicBool::new(false), &mut |event| {
            events.push(event)
        });
        (events.pop().unwrap(), events)
    }

    fn totals(done: &ImportEvent) -> (usize, usize, usize, usize, usize) {
        match done {
            ImportEvent::Done {
                new,
                replaced,
                same,
                notes,
                skipped,
                ..
            } => (*new, *replaced, *same, *notes, *skipped),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_folder_keeps_its_name_and_a_second_import_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let top = layout(root.path(), 3);
        let into = root.path().join("vault-files");
        let first = plan(std::slice::from_ref(&top), &Limits::default()).unwrap();
        assert_eq!(
            (first.items.len(), first.hidden, first.skipped.len()),
            (6, 1, 0)
        );
        let (done, events) = run(&first, &into);
        assert_eq!(totals(&done), (6, 0, 0, 0, 1));
        assert!(events.iter().any(|event| matches!(event, ImportEvent::File { path, sha256, status: Status::New }
            if path == "Resume - Stanley/Stack 001 + C# + Angular/Stanley Wang.docx" && *sha256 == sha256_hex(b"docx of Stack 001 + C# + Angular"))));
        assert_eq!(
            totals(
                &run(
                    &plan(std::slice::from_ref(&top), &Limits::default()).unwrap(),
                    &into
                )
                .0
            ),
            (0, 0, 6, 0, 1)
        );
        write(
            &top.join("Stack 001 + C# + Angular/Stanley Wang.pdf"),
            b"%PDF newer",
        );
        assert_eq!(
            totals(&run(&plan(&[top], &Limits::default()).unwrap(), &into).0),
            (0, 1, 5, 0, 1)
        );
        assert_eq!(
            fs::read_dir(into.join("Resume - Stanley/Stack 000 + C# + Angular"))
                .unwrap()
                .count(),
            2
        );
    }

    #[cfg(unix)]
    #[test]
    fn what_a_folder_leaves_out_is_said() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().join("Docs");
        write(&top.join("keep.pdf"), b"%PDF");
        write(&top.join("Sub/Cover Letter.DOCX"), b"docx");
        write(&top.join(".hidden.pdf"), b"hidden");
        write(&top.join("~$lock.docx"), b"lock");
        write(&top.join("empty.pdf"), b"");
        write(&top.join("archive.zip"), b"zip");
        write(&top.join("big.pdf"), &vec![0u8; 2048]);
        write(&top.join("Thing.app/Contents/x.pdf"), b"x");
        std::os::unix::fs::symlink(top.join("keep.pdf"), top.join("alias.pdf")).unwrap();
        let limits = Limits {
            file_bytes: 1024,
            ..Limits::default()
        };
        let plan = plan(&[top], &limits).unwrap();
        let taken: Vec<&str> = plan.items.iter().map(|item| item.path.as_str()).collect();
        assert_eq!(taken, ["Docs/keep.pdf", "Docs/Sub/Cover Letter.DOCX"]);
        let why: std::collections::BTreeMap<&str, &str> = plan
            .skipped
            .iter()
            .map(|(p, w)| (p.as_str(), w.as_str()))
            .collect();
        assert_eq!(why["Docs/alias.pdf"], "a link");
        assert_eq!(why["Docs/Thing.app"], "a package");
        assert_eq!(why["Docs/archive.zip"], "not a document or an image");
        assert_eq!(why["Docs/empty.pdf"], "empty");
        assert_eq!(why["Docs/big.pdf"], "larger than 0 MB");
        assert_eq!(plan.hidden, 2);
    }

    #[test]
    fn a_picked_file_is_taken_whatever_it_is_and_small_text_becomes_a_note() {
        let root = tempfile::tempdir().unwrap();
        write(&root.path().join("A/notes.pages"), b"pages");
        write(
            &root.path().join("A/about.txt"),
            "I work in the mornings.".as_bytes(),
        );
        write(&root.path().join("A/Jane.pdf"), b"%PDF");
        write(&root.path().join("B/Jane.pdf"), b"%PDF 2");
        let sources: Vec<PathBuf> = ["A/notes.pages", "A/about.txt", "A/Jane.pdf", "B/Jane.pdf"]
            .iter()
            .map(|p| root.path().join(p))
            .collect();
        let plan = plan(&sources, &Limits::default()).unwrap();
        let taken: Vec<(&str, bool)> = plan
            .items
            .iter()
            .map(|item| (item.path.as_str(), item.note.is_some()))
            .collect();
        assert_eq!(
            taken,
            [
                ("about.txt", true),
                ("Jane.pdf", false),
                ("notes.pages", false)
            ]
        );
        assert_eq!(
            plan.skipped,
            [(
                "Jane.pdf".to_owned(),
                "another file of this import has the same path".to_owned()
            )]
        );
        assert!(super::plan(&[root.path().join("nowhere")], &Limits::default()).is_err());
    }

    #[test]
    fn too_much_is_refused_and_a_clash_is_skipped() {
        let root = tempfile::tempdir().unwrap();
        let top = layout(root.path(), 5);
        let few = Limits {
            files: 9,
            ..Limits::default()
        };
        assert!(
            plan(std::slice::from_ref(&top), &few)
                .unwrap_err()
                .contains("10 files is more than one import takes (9)")
        );
        let into = root.path().join("vault-files");
        fs::create_dir_all(into.join("Resume - Stanley/Stack 000 + C# + Angular/Stanley Wang.pdf"))
            .unwrap();
        write(
            &into.join("Resume - Stanley/Stack 001 + C# + Angular"),
            b"a file",
        );
        let (done, events) = run(&plan(&[top], &Limits::default()).unwrap(), &into);
        assert_eq!(totals(&done), (7, 0, 0, 0, 4));
        assert!(events.iter().any(|e| matches!(e, ImportEvent::Skipped { reason, .. } if reason == "a folder of the vault has this path")));
        assert!(events.iter().any(|e| matches!(e, ImportEvent::Skipped { reason, .. } if reason == "a file of the vault is where this folder would be")));
    }
}
