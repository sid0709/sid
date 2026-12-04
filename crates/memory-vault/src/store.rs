//! The memory vault's store: what the Settings page shows and a run reads. Notes and files are
//! `Book`'s; this keeps them in `vault.json`, keeps the private notes' words in the keychain,
//! copies files in, has a model write a memo for each file, and moves a vault of version 1 into
//! the new one the first time it finds one. Where the keychain is, how a file is read for the
//! model and which model writes are handed in, so that the store can be tried without the app.
//!
//! The long work (looking through folders, copying, reading files, asking the model) runs on its
//! own thread and reports back; `pump` takes those reports in on the thread that owns the store.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use sid_harness::ports::Model;
use unicode_segmentation::UnicodeSegmentation as _;

use crate::{
    analyze::{self, AnalysisModel, DescribeEvent, Reader, Reading},
    book::{Book, MergePlan},
    disk::Disk,
    entry::{self, Document, Entry, whole},
    import::{self, ImportEvent, Limits},
    legacy,
    names::{clean_path, name_of, normalized_memo, random_id},
};

/// Where the words of the private notes are kept. In the app it is the keychain.
pub trait SecretStore {
    /// Whether there is a value, without reading it.
    fn has(&self, key: &str) -> bool;
    fn get(&self, key: &str) -> Option<String>;
    /// Says whether it was kept.
    fn set(&self, key: &str, value: &str) -> bool;
    fn delete(&self, key: &str);
}

/// The model that writes the memos, and a way to ask it.
pub trait Analysis {
    fn model(&self) -> AnalysisModel;
    /// A client of the model, or why there is none (no key).
    fn client(&self, model: &AnalysisModel) -> Result<Box<dyn Model + Send + Sync>, String>;
}

/// What the page shows while the store works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Activity {
    #[default]
    Idle,
    /// Looking through the folders to say how much an import would bring in.
    Looking,
    /// Copying; `total` is not known until the folders have been looked through.
    Importing { done: usize, total: usize },
    /// Reading the files that are to be described.
    Reading { done: usize, total: usize },
    /// The model is writing the memos.
    Describing { done: usize, total: usize },
}

/// An import held back for the person's yes because it is big.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingImport {
    pub sources: Vec<PathBuf>,
    pub files: usize,
    pub notes: usize,
    pub bytes: u64,
    pub skipped: usize,
}

/// A description of many files held back for the person's yes because it costs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingDescribe {
    jobs: Vec<analyze::Job>,
    pub calls: usize,
    /// What it comes to, in words.
    pub question: String,
}

impl PendingDescribe {
    /// How many files wait to be described.
    pub fn files(&self) -> usize {
        self.jobs.len()
    }
}

/// How long typing in a memo may wait before it is written.
const SAVE_AFTER: Duration = Duration::from_millis(400);
/// An import of this many files and notes waits for the person's yes.
pub const CONFIRM_ABOVE: usize = 500;
/// The most characters of a note.
const LONGEST_NOTE: usize = 100_000;

const WAIT: &str = "Wait for what is going on, or stop it.";
const NO_PATH: &str = "That name leaves no path to keep the note under. Use letters or digits.";
const NOT_KEPT: &str = "The Keychain would not keep that value.";

pub struct Store {
    directory: PathBuf,
    book: Book,
    stored_secrets: HashSet<String>,
    notice: String,
    activity: Activity,
    pending: Option<PendingImport>,
    pending_describe: Option<PendingDescribe>,
    report: Vec<String>,
    revision: u64,
    confirm_above: usize,
    secrets: Box<dyn SecretStore>,
    reader: Option<Arc<dyn Reader>>,
    analysis: Option<Box<dyn Analysis>>,
    dirty: bool,
    /// Why the file must not be written (it is from a newer Sid, or the move into this version
    /// failed): what is in memory is then not saved, and the file is left as it is.
    blocked: Option<String>,
    save_due: Option<Instant>,
    job: Option<Job>,
    importing: ImportRun,
    describing: DescribeRun,
}

/// Work going on on its own thread.
struct Job {
    kind: JobKind,
    cancelled: Arc<AtomicBool>,
    inbox: Receiver<Message>,
}

#[derive(Clone, Debug)]
enum JobKind {
    Looking(Vec<PathBuf>),
    Importing,
    Reading,
    Describing,
}

enum Message {
    Looked(Result<ImportEvent, String>),
    Import(ImportEvent),
    Read(usize),
    ReadAll {
        jobs: Vec<analyze::Job>,
        unread: Vec<(String, String)>,
    },
    Describe(DescribeEvent),
    Ended,
}

/// What an import has seen so far.
#[derive(Default)]
struct ImportRun {
    total: usize,
    seen: usize,
    refused: usize,
    skipped: Vec<(String, String)>,
    finished: Option<ImportEvent>,
    error: Option<String>,
}

/// What a description has done so far.
#[derive(Default)]
struct DescribeRun {
    replacing: bool,
    model: Option<AnalysisModel>,
    /// Where the pictures are, until the job is over.
    folder: Option<PathBuf>,
    locked_skipped: usize,
    unread: Vec<(String, String)>,
    paths: HashMap<String, String>,
    total: usize,
    seen: usize,
    applied: usize,
    failures: Vec<(String, String)>,
    finished: Option<DescribeEvent>,
    error: Option<String>,
}

impl Store {
    /// The vault kept in `directory`, read from it now. Each profile has a directory of its own.
    pub fn open(directory: impl Into<PathBuf>, secrets: Box<dyn SecretStore>) -> Self {
        let mut store = Self {
            directory: directory.into(),
            book: Book::default(),
            stored_secrets: HashSet::new(),
            notice: String::new(),
            activity: Activity::Idle,
            pending: None,
            pending_describe: None,
            report: Vec::new(),
            revision: 0,
            confirm_above: CONFIRM_ABOVE,
            secrets,
            reader: None,
            analysis: None,
            dirty: false,
            blocked: None,
            save_due: None,
            job: None,
            importing: ImportRun::default(),
            describing: DescribeRun::default(),
        };
        store.load();
        store.refresh_secrets();
        store
    }

    /// What Analyze reads files with and which model writes the memos.
    pub fn with_analysis(mut self, reader: Arc<dyn Reader>, analysis: Box<dyn Analysis>) -> Self {
        self.reader = Some(reader);
        self.analysis = Some(analysis);
        self
    }

    pub fn with_confirm_above(mut self, files: usize) -> Self {
        self.confirm_above = files;
        self
    }

    // Reading the state.

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn path(&self) -> PathBuf {
        self.directory.join("vault.json")
    }

    pub fn disk(&self) -> Disk {
        Disk::of(&self.directory)
    }

    pub fn book(&self) -> &Book {
        &self.book
    }

    pub fn entries(&self) -> &[Entry] {
        self.book.entries()
    }

    /// Whether a private note has words in the keychain.
    pub fn has_secret(&self, id: &str) -> bool {
        self.stored_secrets.contains(id)
    }

    /// What went wrong, or needs saying, until the person clears it.
    pub fn notice(&self) -> &str {
        &self.notice
    }

    pub fn dismiss_notice(&mut self) {
        self.notice.clear();
        self.touch();
    }

    pub fn activity(&self) -> Activity {
        self.activity
    }

    pub fn is_busy(&self) -> bool {
        self.activity != Activity::Idle
    }

    pub fn pending(&self) -> Option<&PendingImport> {
        self.pending.as_ref()
    }

    pub fn pending_describe(&self) -> Option<&PendingDescribe> {
        self.pending_describe.as_ref()
    }

    /// What the last import or description did, line by line.
    pub fn report(&self) -> &[String] {
        &self.report
    }

    pub fn dismiss_report(&mut self) {
        self.report.clear();
        self.touch();
    }

    /// Grows with every change there is to show.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether `pump` has something to wait for.
    pub fn needs_pump(&self) -> bool {
        self.job.is_some() || self.save_due.is_some()
    }

    fn touch(&mut self) {
        self.revision += 1;
    }

    /// Says something to the person, until they clear it.
    pub fn say(&mut self, notice: impl Into<String>) {
        self.notice = notice.into();
        self.touch();
    }

    // Reading the file.

    fn load(&mut self) {
        let Ok(data) = fs::read(self.path()) else {
            return;
        };
        let object = match serde_json::from_slice::<Value>(&data) {
            Ok(Value::Object(object)) => object,
            _ => return self.set_aside("is not JSON"),
        };
        let version = object.get("version").and_then(whole).unwrap_or(1);
        if version > entry::VERSION {
            self.blocked = Some("vault.json is from a newer version of Sid".to_owned());
            self.say("vault.json was written by a newer version of Sid, so this one does not change it. Update Sid to use the vault.");
        } else if version == entry::VERSION || object.contains_key("entries") {
            match Document::decode(&object) {
                Some(document) => self.take(&data, &document),
                None => self.set_aside("could not be read"),
            }
        } else {
            self.migrate(&data, &object);
        }
    }

    fn take(&mut self, data: &[u8], document: &Document) {
        let (repaired, dropped) = Book::repaired(&document.entries);
        let lost = document.unreadable + dropped;
        if lost > 0 {
            // What cannot be read is kept as it is, aside, before the file is written again.
            let name = format!("vault.json.unreadable-{}", seconds_now());
            let _ = fs::write(self.directory.join(&name), data);
            self.say(format!(
                "{lost} entries of vault.json could not be read and were left out. The file as it was is kept as {name}."
            ));
            self.dirty = true;
        } else if repaired.entries() != document.entries {
            self.dirty = true;
        }
        self.book = repaired;
    }

    /// What cannot be read is kept as it is, aside, never written over, and the vault starts empty.
    fn set_aside(&mut self, why: &str) {
        let name = format!("vault.json.unreadable-{}", seconds_now());
        let _ = fs::rename(self.path(), self.directory.join(&name));
        self.say(format!(
            "vault.json {why}. It was kept as {name}, and the vault starts empty."
        ));
    }

    /// Moves a vault of version 1 into this one, once. The old file is copied to
    /// `vault.v1.json.bak` first and nothing of it is deleted; if anything fails, the old file
    /// stays as it is (a run still reads it) and is tried again next time.
    fn migrate(&mut self, data: &[u8], object: &serde_json::Map<String, Value>) {
        match self.moved(data, object) {
            Ok(notices) => {
                let mut lines = vec![format!(
                    "Your earlier vault was moved into the Memory Vault: {} notes and {} files. The old file is kept as vault.v1.json.bak, and the old résumés are still in the resumes folder.",
                    self.book.note_count(),
                    self.book.file_count()
                )];
                lines.extend(notices);
                self.say(lines.join("\n"));
            }
            Err(why) => {
                self.book = Book::default();
                self.blocked = Some("the earlier vault could not be moved".to_owned());
                self.say(format!(
                    "Your earlier vault could not be moved into the Memory Vault ({why}). It is left as it was and the agent still reads it; Sid tries again next time it starts."
                ));
            }
        }
    }

    fn moved(
        &mut self,
        data: &[u8],
        object: &serde_json::Map<String, Value>,
    ) -> Result<Vec<String>, String> {
        let old = legacy::Vault::decode(object)
            .ok_or("The data couldn’t be read because it isn’t in the correct format.")?;
        write_atomic(&self.directory.join("vault.v1.json.bak"), data)
            .map_err(|error| error.to_string())?;
        let secrets = &self.secrets;
        let outcome = legacy::migrate(&old, &self.directory, &self.disk(), &|key| secrets.has(key))
            .map_err(|error| error.to_string())?;
        for (from, to) in &outcome.keychain_moves {
            if let Some(value) = self.secrets.get(from)
                && self.secrets.set(to, &value)
            {
                self.secrets.delete(from);
            }
        }
        self.book = Book::repaired(&outcome.entries).0;
        self.write().map_err(|error| error.to_string())?;
        Ok(outcome.notices)
    }

    // Writing the file.

    fn write(&self) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        write_atomic(&self.path(), entry::encode(self.book.entries()).as_bytes())
    }

    /// A change was made. A structural one is written at once; typing in a memo is written a
    /// moment later, so that it costs one write.
    fn changed(&mut self, soon: bool) {
        self.dirty = true;
        self.touch();
        if soon {
            self.save_due = Some(Instant::now() + SAVE_AFTER);
        } else {
            self.flush();
        }
    }

    /// Whether everything in the vault is in its file.
    pub fn is_saved(&self) -> bool {
        !self.dirty && self.blocked.is_none()
    }

    /// Writes the file now if anything changed since it was last written.
    pub fn flush(&mut self) {
        self.save_due = None;
        if !self.dirty {
            return;
        }
        if let Some(reason) = &self.blocked {
            let notice = format!("What you change in the vault is not saved: {reason}.");
            self.dirty = false;
            self.say(notice);
            return;
        }
        match self.write() {
            Ok(()) => self.dirty = false,
            Err(error) => self.say(format!("The vault could not be saved: {error}")),
        }
    }

    // Notes.

    /// Adds a note. A private note's words go to the keychain at once and are not kept here.
    /// Says whether it was added.
    pub fn add_note(&mut self, name: &str, text: &str, private: bool) -> bool {
        let body = prefix(text, LONGEST_NOTE);
        if private && body.trim().is_empty() {
            return false;
        }
        let Some(note) = self.book.add_note(name, body, private, None) else {
            self.say(NO_PATH);
            return false;
        };
        if private {
            if !self.secrets.set(&note.id, body) {
                self.book.remove(&note.id);
                self.say(NOT_KEPT);
                return false;
            }
            self.stored_secrets.insert(note.id);
        }
        if body.len() < text.len() {
            self.say("The note was cut at 100,000 characters.");
        }
        self.changed(false);
        true
    }

    /// Renames a note and changes its words; for a private note `text` is its new value, and
    /// nothing in it keeps the old one. Says whether it was saved.
    pub fn update_note(&mut self, id: &str, name: &str, text: Option<&str>) -> bool {
        let Some(note) = self.book.entry(id).filter(|entry| entry.is_note()) else {
            return false;
        };
        if note.private {
            if let Some(text) = text.filter(|text| !text.is_empty()) {
                if !self.secrets.set(id, text) {
                    self.say(NOT_KEPT);
                    return false;
                }
                self.stored_secrets.insert(id.to_owned());
                self.touch();
            }
            if !self.book.update_note(id, name, None) {
                return false;
            }
        } else if !self
            .book
            .update_note(id, name, text.map(|text| prefix(text, LONGEST_NOTE)))
        {
            self.say(NO_PATH);
            return false;
        }
        self.changed(false);
        true
    }

    // Files.

    /// What is typed in a file's memo. Written a moment later.
    pub fn set_memo(&mut self, id: &str, memo: &str) {
        self.book.set_memo(id, memo);
        self.changed(true);
    }

    pub fn toggle_star(&mut self, id: &str) {
        self.book.toggle_star(id);
        self.changed(false);
    }

    pub fn toggle_lock(&mut self, id: &str) {
        self.book.toggle_lock(id);
        self.changed(false);
    }

    // Removing.

    /// Takes an entry out of the vault: a file's copy is deleted from the vault's folder (the
    /// person's own file where it came from is not touched), a private note's words from the
    /// keychain.
    pub fn remove(&mut self, id: &str) {
        if let Some(gone) = self.book.remove(id) {
            self.discard(&gone);
            self.changed(false);
        }
    }

    /// Takes out everything in a folder (`key` is its path key).
    pub fn remove_folder(&mut self, key: &str) {
        let gone = self.book.remove_folder(key);
        for entry in &gone {
            self.discard(entry);
        }
        if !gone.is_empty() {
            self.changed(false);
        }
    }

    fn discard(&mut self, entry: &Entry) {
        if entry.is_file() {
            self.disk().remove(&entry.path);
        } else if entry.private {
            self.secrets.delete(&entry.id);
            self.stored_secrets.remove(&entry.id);
        }
    }

    // Secrets.

    fn refresh_secrets(&mut self) {
        self.stored_secrets = self
            .book
            .entries()
            .iter()
            .filter(|entry| entry.is_private_note() && self.secrets.has(&entry.id))
            .map(|entry| entry.id.clone())
            .collect();
    }

    /// What a run is handed when it starts: the keychain's words of every private note that has
    /// some. They go into the run's memory and nowhere else.
    pub fn allowed_secrets(&self) -> BTreeMap<String, String> {
        self.book
            .entries()
            .iter()
            .filter(|entry| entry.is_private_note())
            .filter_map(|entry| {
                let value = self
                    .secrets
                    .get(&entry.id)
                    .filter(|value| !value.is_empty())?;
                Some((entry.id.clone(), value))
            })
            .collect()
    }

    // Details and answers a run gave or proposed.

    /// Keeps a detail the person gave a run in answer to its question, under `Answers/<title>`:
    /// an open note, which every later run reads whole, or a private note, its words in the
    /// keychain, which a run types by its key without reading it. The same detail answered again
    /// is changed where it is kept, not kept twice. Nothing when it could not be kept.
    pub fn keep_detail(&mut self, title: &str, text: &str, private: bool) -> Option<Entry> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let name = answer_name(title);
        let same = clean_path(&name)
            .and_then(|path| self.book.entry_at(&path))
            .filter(|entry| entry.is_note() && entry.private == private)
            .cloned();
        if let Some(same) = same {
            if private {
                if !self.secrets.set(&same.id, text) {
                    self.say(NOT_KEPT);
                    return None;
                }
                self.stored_secrets.insert(same.id.clone());
            } else if same.text != text && !self.book.update_note(&same.id, &same.path, Some(text))
            {
                return None;
            }
            self.changed(false);
            return self.book.entry(&same.id).cloned();
        }
        let note = self.book.add_note(&name, text, private, None)?;
        if private {
            if !self.secrets.set(&note.id, text) {
                self.book.remove(&note.id);
                self.say(NOT_KEPT);
                return None;
            }
            self.stored_secrets.insert(note.id.clone());
        }
        self.changed(false);
        Some(note)
    }

    /// Keeps an answer the person approved, as a note under `Answers/`, and writes it at once. The
    /// same answer under the same title is not kept twice. Gives its id.
    pub fn add_answer(&mut self, title: &str, text: &str) -> Option<String> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let name = answer_name(title);
        if let Some(same) = clean_path(&name)
            .and_then(|path| self.book.entry_at(&path))
            .filter(|entry| entry.is_note() && !entry.private && entry.text == text)
        {
            return Some(same.id.clone());
        }
        let note = self.book.add_note(&name, text, false, None)?;
        self.changed(false);
        Some(note.id)
    }

    // Importing.

    fn waiting(&mut self) -> bool {
        let waiting = self.is_busy() || self.pending.is_some() || self.pending_describe.is_some();
        if waiting {
            self.say(WAIT);
        }
        waiting
    }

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

    /// Stops what the store is doing.
    pub fn cancel_activity(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        job.cancelled.store(true, Ordering::Relaxed);
        match job.kind {
            // Nothing of a look is kept.
            JobKind::Looking(_) => {
                self.job = None;
                self.activity = Activity::Idle;
                self.touch();
            }
            // The calls on their way are not waited for: what has come is kept.
            JobKind::Describing => {
                self.pump();
                if self.job.take().is_some() {
                    self.describe_ended(true);
                }
            }
            // The copy or the read under way is finished first; then the end is reported.
            JobKind::Importing | JobKind::Reading => {}
        }
    }

    fn start(
        &mut self,
        kind: JobKind,
        work: impl FnOnce(Sender<Message>, &AtomicBool) + Send + 'static,
    ) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (outbox, inbox) = mpsc::channel();
        let flag = cancelled.clone();
        let spawned = thread::Builder::new()
            .name("sid-vault".to_owned())
            .spawn(move || work(outbox, &flag));
        self.job = Some(Job {
            kind,
            cancelled,
            inbox,
        });
        // A thread that could not be started drops its sender: the next pump says it stopped.
        drop(spawned);
        self.touch();
    }

    fn look(&mut self, sources: Vec<PathBuf>) {
        self.activity = Activity::Looking;
        let looked = sources.clone();
        self.start(JobKind::Looking(sources), move |outbox, _| {
            let plan = import::plan(&looked, &Limits::default()).map(|plan| plan.summary());
            let _ = outbox.send(Message::Looked(plan));
        });
    }

    fn look_ended(&mut self, sources: Vec<PathBuf>, plan: Option<Result<ImportEvent, String>>) {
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

    fn import_events(&mut self, events: &[ImportEvent]) {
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

    fn import_ended(&mut self, cancelled: bool) {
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

    // Another profile's vault.

    /// Takes every private note's words out of the keychain, for a vault whose profile was
    /// deleted. Nothing is written to the folder again.
    pub fn erase_secrets(&mut self) {
        for entry in self
            .book
            .entries()
            .iter()
            .filter(|entry| entry.is_private_note())
        {
            self.secrets.delete(&entry.id);
        }
        self.stored_secrets.clear();
        self.save_due = None;
        self.dirty = false;
        self.blocked = Some("its profile was deleted".to_owned());
        self.touch();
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

    // Describing.

    /// Files that have no memo and are not locked: what Analyze would write one for.
    pub fn undescribed_count(&self) -> usize {
        self.book
            .entries()
            .iter()
            .filter(|entry| {
                entry.is_file() && !entry.lock && normalized_memo(&entry.memo).is_empty()
            })
            .count()
    }

    /// Writes a memo for every file that has none. A memo the person wrote is never written over,
    /// and a locked file is left alone.
    pub fn describe_all(&mut self) {
        let ids: Vec<String> = self
            .book
            .entries()
            .iter()
            .filter(|entry| entry.is_file())
            .map(|entry| entry.id.clone())
            .collect();
        self.describe(&ids, false);
    }

    /// Writes a new memo for one file, whatever it had: "analyze again" is the person's own word.
    pub fn describe_again(&mut self, id: &str) {
        self.describe(&[id.to_owned()], true);
    }

    fn describe(&mut self, ids: &[String], replacing: bool) {
        if self.waiting() {
            return;
        }
        let (Some(reader), Some(analysis)) = (self.reader.clone(), &self.analysis) else {
            self.say("Describing files is not available.");
            return;
        };
        let files: Vec<Entry> = ids
            .iter()
            .filter_map(|id| self.book.entry(id))
            .filter(|entry| entry.is_file())
            .cloned()
            .collect();
        let locked = files.iter().filter(|file| file.lock).count();
        let targets: Vec<Entry> = files
            .iter()
            .filter(|file| !file.lock && (replacing || normalized_memo(&file.memo).is_empty()))
            .cloned()
            .collect();
        if targets.is_empty() {
            self.report = vec![if files.is_empty() {
                "There are no files to describe.".to_owned()
            } else if locked == files.len() {
                "The files are locked, so they are left alone. Unlock one to describe it."
                    .to_owned()
            } else {
                "Every file that is not locked has a memo already. Choose Analyze again on a file to write it a new one.".to_owned()
            }];
            self.touch();
            return;
        }
        let model = analysis.model();
        let folder = std::env::temp_dir().join(random_id("sid-describe-", 16));
        let _ = private_folder(&folder);
        let reads_images = model.reads_images;
        self.describing = DescribeRun {
            replacing,
            model: Some(model),
            folder: Some(folder.clone()),
            locked_skipped: if replacing { 0 } else { locked },
            ..DescribeRun::default()
        };
        self.report.clear();
        self.activity = Activity::Reading {
            done: 0,
            total: targets.len(),
        };
        let disk = self.disk();
        self.start(JobKind::Reading, move |outbox, cancelled| {
            let mut jobs = Vec::new();
            let mut unread = Vec::new();
            for (index, file) in targets.into_iter().enumerate() {
                if cancelled.load(Ordering::Relaxed) {
                    break;
                }
                match reader.read(
                    &disk.path(&file.path),
                    name_of(&file.path),
                    &folder,
                    reads_images,
                ) {
                    Reading::Nothing(why) => unread.push((file.path, why)),
                    reading => jobs.push(analyze::Job {
                        id: file.id,
                        path: file.path,
                        sha256: file.sha256,
                        reading,
                    }),
                }
                let _ = outbox.send(Message::Read(index + 1));
            }
            let _ = outbox.send(Message::ReadAll { jobs, unread });
        });
    }

    fn reading_ended(
        &mut self,
        jobs: Vec<analyze::Job>,
        unread: Vec<(String, String)>,
        cancelled: bool,
    ) {
        self.job = None;
        self.activity = Activity::Idle;
        self.describing.unread = unread;
        self.touch();
        if cancelled {
            self.report = vec!["Stopped before anything was sent to the model.".to_owned()];
            return self.clean_up_describing();
        }
        let Some(model) = self.describing.model.clone().filter(|_| !jobs.is_empty()) else {
            let mut report = vec!["Nothing could be described.".to_owned()];
            report.extend(self.unread_lines());
            self.report = report;
            return self.clean_up_describing();
        };
        let (calls, tokens) = analyze::estimate(&jobs);
        if calls > analyze::ASK_ABOVE {
            self.pending_describe = Some(PendingDescribe {
                question: analyze::question(calls, tokens, &model),
                jobs,
                calls,
            });
        } else {
            self.start_describing(jobs);
        }
    }

    pub fn confirm_pending_describe(&mut self) {
        if self.is_busy() {
            return;
        }
        if let Some(waiting) = self.pending_describe.take() {
            self.start_describing(waiting.jobs);
        }
    }

    /// Drops the description that waits for a yes. Does nothing when none does.
    pub fn cancel_pending_describe(&mut self) {
        if self.pending_describe.take().is_some() {
            self.report = vec!["Not sent. Nothing was described.".to_owned()];
            self.clean_up_describing();
            self.touch();
        }
    }

    fn start_describing(&mut self, jobs: Vec<analyze::Job>) {
        let (Some(model), Some(analysis)) = (&self.describing.model, &self.analysis) else {
            return;
        };
        let client = analysis.client(model);
        self.describing.paths = jobs
            .iter()
            .map(|job| (job.id.clone(), job.path.clone()))
            .collect();
        self.describing.total = jobs.len();
        let client = match client {
            Ok(client) => client,
            Err(why) => {
                self.describing.error = Some(why);
                return self.describe_ended(false);
            }
        };
        self.activity = Activity::Describing {
            done: 0,
            total: jobs.len(),
        };
        self.start(JobKind::Describing, move |outbox, cancelled| {
            analyze::describe_all(&*client, &jobs, analyze::PARALLEL, cancelled, &|event| {
                let _ = outbox.send(Message::Describe(event));
            });
            let _ = outbox.send(Message::Ended);
        });
    }

    fn describe_events(&mut self, events: Vec<DescribeEvent>) {
        if events.is_empty() {
            return;
        }
        let mut memos = HashMap::new();
        let run = &mut self.describing;
        for event in events {
            match event {
                DescribeEvent::Start { files, .. } => run.total = files,
                DescribeEvent::Memo { id, memo } => {
                    memos.insert(id, memo);
                    run.seen += 1;
                }
                DescribeEvent::Failed { id, error } => {
                    run.seen += 1;
                    let path = run.paths.get(&id).cloned().unwrap_or(id);
                    run.failures.push((path, error));
                }
                done @ DescribeEvent::Done { .. } => run.finished = Some(done),
                DescribeEvent::Error(message) => run.error = Some(message),
            }
        }
        if !memos.is_empty() {
            if self.describing.replacing {
                for (id, memo) in &memos {
                    self.book.replace_memo(id, memo);
                }
                self.describing.applied += memos.len();
            } else {
                self.describing.applied += self.book.fill_empty_memos(&memos);
            }
            self.changed(true);
        }
        self.activity = Activity::Describing {
            done: self.describing.seen,
            total: self.describing.total,
        };
        self.touch();
    }

    fn describe_ended(&mut self, cancelled: bool) {
        self.job = None;
        self.activity = Activity::Idle;
        self.flush();
        let run = &self.describing;
        let mut lines = Vec::new();
        let mut notice = None;
        if let Some(message) = &run.error {
            notice = Some(message.clone());
        } else if cancelled {
            lines.push(format!(
                "Stopped. {} written before that.",
                counted(run.applied, "memo")
            ));
        } else if let Some(DescribeEvent::Done {
            count,
            failed,
            calls,
            seconds,
            cost,
            ..
        }) = &run.finished
        {
            let mut line = format!("Described {}", counted(*count, "file"));
            if *failed > 0 {
                line.push_str(&format!(", {failed} failed"));
            }
            line.push_str(&format!(
                " in {}, {} s",
                counted(*calls, "call"),
                seconds.round() as u64
            ));
            if *cost > 0.0 {
                line.push_str(&format!(", ${cost:.4}"));
            }
            lines.push(line + ".");
            if run.applied < *count {
                lines.push(format!(
                    "{} memos were not kept because the file has one now or is locked.",
                    count - run.applied
                ));
            }
        } else {
            notice = Some("The describing stopped unexpectedly.".to_owned());
        }
        lines.extend(
            run.failures
                .iter()
                .take(5)
                .map(|(path, why)| format!("{path} \u{2014} {why}")),
        );
        if run.failures.len() > 5 {
            lines.push(format!("and {} more failed", run.failures.len() - 5));
        }
        lines.extend(self.unread_lines());
        match self.describing.locked_skipped {
            0 => {}
            1 => lines.push("1 locked file was left alone.".to_owned()),
            n => lines.push(format!("{n} locked files were left alone.")),
        }
        self.report = lines;
        if let Some(notice) = notice {
            self.say(notice);
        }
        self.clean_up_describing();
        self.touch();
    }

    /// The files that could not be read, for the report.
    fn unread_lines(&self) -> Vec<String> {
        let unread = &self.describing.unread;
        let mut lines: Vec<String> = unread
            .iter()
            .take(5)
            .map(|(path, why)| format!("{path} \u{2014} {why}"))
            .collect();
        if unread.len() > 5 {
            lines.push(format!("and {} more could not be read", unread.len() - 5));
        }
        lines
    }

    fn clean_up_describing(&mut self) {
        if let Some(folder) = &self.describing.folder {
            let _ = fs::remove_dir_all(folder);
        }
        self.describing = DescribeRun::default();
    }

    // Taking in what the threads report.

    /// Takes in what has been reported since the last call, and writes what waited to be written.
    /// Says whether there is anything new to show.
    pub fn pump(&mut self) -> bool {
        let before = self.revision;
        if let Some(job) = &self.job {
            let kind = job.kind.clone();
            let mut messages = Vec::new();
            let gone = loop {
                match job.inbox.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty) => break false,
                    Err(TryRecvError::Disconnected) => break true,
                }
            };
            let cancelled = job.cancelled.load(Ordering::Relaxed);
            self.take_in(kind, messages, gone, cancelled);
        }
        if self.save_due.is_some_and(|due| Instant::now() >= due) {
            self.flush();
        }
        self.revision != before
    }

    fn take_in(&mut self, kind: JobKind, messages: Vec<Message>, gone: bool, cancelled: bool) {
        let mut imports = Vec::new();
        let mut describes = Vec::new();
        let mut ended = false;
        for message in messages {
            match message {
                Message::Looked(plan) => {
                    let JobKind::Looking(sources) = kind else {
                        return;
                    };
                    return self.look_ended(sources, Some(plan));
                }
                Message::Import(event) => imports.push(event),
                Message::Read(done) => {
                    if let Activity::Reading { total, .. } = self.activity {
                        self.activity = Activity::Reading { done, total };
                        self.touch();
                    }
                }
                Message::ReadAll { jobs, unread } => {
                    return self.reading_ended(jobs, unread, cancelled);
                }
                Message::Describe(event) => describes.push(event),
                Message::Ended => ended = true,
            }
        }
        self.import_events(&imports);
        self.describe_events(describes);
        match kind {
            JobKind::Looking(sources) if gone => self.look_ended(sources, None),
            JobKind::Importing if ended || gone => self.import_ended(cancelled),
            JobKind::Reading if gone => {
                self.job = None;
                self.activity = Activity::Idle;
                self.clean_up_describing();
                self.say("The describing stopped unexpectedly.");
            }
            JobKind::Describing if ended || gone => self.describe_ended(cancelled),
            _ => {}
        }
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            job.cancelled.store(true, Ordering::Relaxed);
        }
        self.flush();
        self.clean_up_describing();
    }
}

fn answer_name(title: &str) -> String {
    let title = title.trim();
    format!(
        "Answers/{}",
        if title.is_empty() { "Answer" } else { title }
    )
}

/// The first `count` characters, as the person counts them.
fn prefix(text: &str, count: usize) -> &str {
    text.grapheme_indices(true)
        .nth(count)
        .map_or(text, |(at, _)| &text[..at])
}

fn counted(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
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

fn seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default()
}

/// Writes the file beside its place and renames it over, readable by its owner only.
fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(format!(".{}.tmp", random_id("", 8)));
    let beside = PathBuf::from(beside);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let written = options
        .open(&beside)
        .and_then(|mut file| file.write_all(data).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&beside, path));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written
}

/// A folder of the person's own: what is read of their files passes through it.
fn private_folder(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(path)
}

#[cfg(test)]
mod tests;
