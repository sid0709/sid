//! The memory vault's store: what the Settings page shows and a run reads. Notes and files are
//! `Book`'s; this keeps them in `vault.json`, keeps the private notes' words in the keychain,
//! copies files in, has a model write a memo for each file, and moves a vault of version 1 into
//! the new one the first time it finds one. Where the keychain is, how a file is read for the
//! model and which model writes are handed in, so that the store can be tried without the app.
//!
//! The long work (looking through folders, copying, reading files, asking the model) runs on its
//! own thread and reports back; `pump` takes those reports in on the thread that owns the store.

mod describing;
mod entries;
mod imports;
mod persistence;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::Instant,
};

use sid_harness::ports::Model;

use crate::{
    analyze::{self, AnalysisModel, DescribeEvent, Reader},
    book::Book,
    disk::Disk,
    entry::Entry,
    import::ImportEvent,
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

/// An import of this many files and notes waits for the person's yes.
pub const CONFIRM_ABOVE: usize = 500;
const WAIT: &str = "Wait for what is going on, or stop it.";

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

    fn waiting(&mut self) -> bool {
        let waiting = self.is_busy() || self.pending.is_some() || self.pending_describe.is_some();
        if waiting {
            self.say(WAIT);
        }
        waiting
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

fn counted(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests;
