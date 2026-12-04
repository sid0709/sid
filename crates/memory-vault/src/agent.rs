//! What a run is given of the vault. The entries become the things the harness already knows how
//! to use, so that the harness learns no new format:
//!
//! - an open note is a detail, shown to the model whole whatever its length (a person who asks the
//!   agent what it knows of them must get what the note says, not its title); a private note is a
//!   detail held back, which the model may only name and the browser types after the person says
//!   yes;
//! - a file is a resource the model may upload by id.
//!
//! An entry that cannot be read is left out with a word on standard error, never the whole vault:
//! the person's details make a run better, not possible.
//!
//! The values of the private notes are kept apart (`Secrets`): the harness names a detail by key
//! and never has its value, the browser puts the value into the typing on the way out and takes it
//! out of what the page reports on the way back, so that no look the harness reads holds what the
//! run typed. A screenshot is a picture of the page and shows what the page shows.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde::Deserialize;
use serde_json::Value;
use sid_harness::{
    observe::{ActionResult, Observation},
    task::Resource,
    vault::{Answer, Field, Policy, Vault},
};

use crate::{
    disk::FILES_FOLDER,
    memo::clean_memo,
    names::{is_valid_id, is_valid_key, is_valid_path},
};

/// What a secret is replaced by in what the page reports.
pub const PRIVATE: &str = "[private]";
/// The fewest characters a value must have to be taken out of what the page reports: a shorter
/// one would tear words and numbers that only happen to contain it.
const MIN_SCRUBBED: usize = 4;

/// A file of the vault: where the person keeps it, and the copy a page is handed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultFile {
    /// How the model names it: stable, so that a run taken up again means the same file.
    pub id: String,
    /// Its path in the vault, folders and name, as the person reads it.
    pub path: String,
    /// The copy on disk.
    pub disk: PathBuf,
    pub sha256: String,
    pub memo: String,
    pub star: bool,
    pub lock: bool,
}

/// What the model is shown as one file: a pair of the same document in two formats (a résumé as
/// `.pdf` and as `.docx`) is one document, and so are two copies of the same file in two folders.
/// The file that is attached is the preferred format's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub file: VaultFile,
    /// The first memo among its files, in the order of preference.
    pub memo: String,
    /// The person starred one of its files: it is the file attached when a page does not say.
    pub star: bool,
    /// The person asked to be asked before one of its files is attached.
    pub lock: bool,
}

/// What a vault of version 2 holds, for the harness and for the browser.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub vault: Vault,
    pub documents: Vec<Document>,
}

#[derive(Deserialize)]
struct RawEntry {
    id: String,
    kind: String,
    path: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    memo: String,
    #[serde(default)]
    star: bool,
    #[serde(default)]
    lock: bool,
}

/// Reads the entries of a vault, with its files looked for under `base`/`vault-files`.
pub fn load(entries: &[Value], base: &Path) -> Memory {
    let mut vault = Vault::default();
    let mut notes: Vec<(String, String, String)> = Vec::new();
    let mut files: Vec<VaultFile> = Vec::new();
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    let folder = base.join(FILES_FOLDER);
    for value in entries {
        let raw: RawEntry = match serde_json::from_value(value.clone()) {
            Ok(raw) => raw,
            Err(why) => {
                eprintln!("A vault entry could not be read and is left out: {why}");
                continue;
            }
        };
        if !is_valid_id(&raw.id) || !is_valid_path(&raw.path) {
            eprintln!(
                "The vault entry {:?} ({:?}) has an id or a path the vault does not allow; it is left out.",
                raw.id, raw.path
            );
            continue;
        }
        // Two entries of one path are one name to the person, however it is cased.
        if !ids.insert(raw.id.clone()) || !paths.insert(raw.path.to_lowercase()) {
            eprintln!(
                "The vault entry {:?} repeats an id or a path; it is left out.",
                raw.path
            );
            continue;
        }
        match (raw.kind.as_str(), raw.private) {
            // The value of a private note is in the keychain and in the run's memory, never here:
            // a text written to the file anyway is not read.
            ("note", true) => {
                if !is_valid_key(&raw.id) {
                    eprintln!(
                        "The private note {:?} has the id {:?}, which is not lowercase letters, digits and underscores; it is left out.",
                        raw.path, raw.id
                    );
                    continue;
                }
                vault
                    .fields
                    .push(Field::new(&raw.id, &raw.path, "", Policy::Ask, true));
            }
            ("note", false) => {
                let text = raw.text.trim().to_owned();
                if !text.is_empty() {
                    notes.push((raw.path, raw.id, text));
                }
            }
            ("file", _) => {
                let disk = folder.join(&raw.path);
                if !disk.is_file() {
                    eprintln!(
                        "The vault file {:?} is not at {}; it is left out.",
                        raw.path,
                        disk.display()
                    );
                    continue;
                }
                files.push(VaultFile {
                    id: raw.id,
                    path: raw.path,
                    disk,
                    sha256: raw.sha256.trim().to_lowercase(),
                    memo: clean_memo(&raw.memo),
                    star: raw.star,
                    lock: raw.lock,
                });
            }
            (other, _) => eprintln!(
                "The vault entry {:?} is a {other:?}, which this version does not know; it is left out.",
                raw.path
            ),
        }
    }
    // Every open note is a detail as it stands, in the order of its path.
    notes.sort_by_key(|(path, ..)| path.to_lowercase());
    for (path, id, text) in notes {
        vault
            .fields
            .push(Field::new(&id, &path, &text, Policy::Fill, false));
    }
    Memory {
        vault,
        documents: documents(files),
    }
}

/// How a format is preferred to attach: what a form most surely takes first, down to what only a
/// person would send.
fn format_rank(path: &str) -> u8 {
    match extension(path).as_str() {
        "pdf" => 0,
        "docx" => 1,
        "doc" => 2,
        "rtf" => 3,
        "odt" => 4,
        "txt" | "md" => 5,
        "png" | "jpg" | "jpeg" | "heic" | "webp" | "gif" => 6,
        _ => 7,
    }
}

fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

/// The folder and the name without its extension, lowercased: what makes two files one document.
fn document_key(path: &str) -> (String, String) {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    (dir.to_lowercase(), stem.to_lowercase())
}

/// Groups the files into the documents the model is shown, in the order it reads them: the
/// starred one first, then by path.
pub fn documents(files: Vec<VaultFile>) -> Vec<Document> {
    let mut groups: BTreeMap<(String, String), Vec<VaultFile>> = BTreeMap::new();
    for file in files {
        groups
            .entry(document_key(&file.path))
            .or_default()
            .push(file);
    }
    let mut documents: Vec<Document> = groups
        .into_values()
        .map(|mut group| {
            group.sort_by_key(|file| (format_rank(&file.path), file.path.to_lowercase()));
            let memo = group
                .iter()
                .map(|file| file.memo.as_str())
                .find(|memo| !memo.is_empty())
                .unwrap_or("")
                .to_owned();
            let star = group.iter().any(|file| file.star);
            let lock = group.iter().any(|file| file.lock);
            Document {
                file: group.swap_remove(0),
                memo,
                star,
                lock,
            }
        })
        .collect();
    // Two copies of one file (a folder copied under another name) are one document: the one with
    // the shorter path stays, and keeps what the other had that it lacks.
    documents.sort_by_key(|document| (document.file.path.len(), document.file.path.to_lowercase()));
    let mut kept: Vec<Document> = Vec::new();
    for document in documents {
        let same = (!document.file.sha256.is_empty())
            .then(|| {
                kept.iter_mut()
                    .find(|other| other.file.sha256 == document.file.sha256)
            })
            .flatten();
        match same {
            Some(first) => {
                if first.memo.is_empty() {
                    first.memo = document.memo;
                }
                first.star |= document.star;
                first.lock |= document.lock;
            }
            None => kept.push(document),
        }
    }
    kept.sort_by_key(|document| (!document.star, document.file.path.to_lowercase()));
    // One default: the first starred.
    let mut default_taken = false;
    for document in &mut kept {
        document.star &= !default_taken;
        default_taken |= document.star;
    }
    kept
}

pub fn media_type(name: &str) -> &'static str {
    match name.rsplit('.').next().map(str::to_lowercase).as_deref() {
        Some("pdf") => "application/pdf",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("txt" | "md") => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The documents as files the task may upload, in the order they are shown, each described for the
/// model by where it is kept and its memo; and, for the browser, the copy each id stands for. The
/// bytes are not read: a vault of hundreds of files is not held in memory, the browser is handed a
/// path.
pub fn resources(documents: &[Document]) -> (Vec<Resource>, Vec<(String, PathBuf)>) {
    documents
        .iter()
        .map(|document| {
            let name = document
                .file
                .path
                .rsplit('/')
                .next()
                .unwrap_or(&document.file.path)
                .to_owned();
            let resource = Resource {
                id: document.file.id.clone(),
                media_type: media_type(&name).to_owned(),
                name,
                description: document.file.path.clone(),
                memo: clean_memo(&document.memo),
                bytes: Vec::new(),
                default: document.star,
                ask: document.lock,
            };
            (
                resource,
                (document.file.id.clone(), document.file.disk.clone()),
            )
        })
        .unzip()
}

/// What a run is given of the vault in `directory`.
#[derive(Clone, Debug, Default)]
pub struct RunVault {
    pub vault: Vault,
    /// The files the task may upload, in the order they are shown.
    pub resources: Vec<Resource>,
    /// The copy on disk each file stands for, by id.
    pub files: Vec<(String, PathBuf)>,
}

impl RunVault {
    /// The copy an upload hands the page: the file it names, else the default, else the only one
    /// there is. Never the first of several: that is not a choice.
    pub fn file_for(&self, id: &str) -> Option<&Path> {
        let id = match id {
            "" => match self.resources.iter().find(|resource| resource.default) {
                Some(resource) => &resource.id,
                None if self.files.len() == 1 => &self.files[0].0,
                None => return None,
            },
            named => named,
        };
        self.files
            .iter()
            .find(|(known, _)| known == id)
            .map(|(_, path)| path.as_path())
    }

    /// Where the person keeps the file an upload attached: what its result says.
    pub fn label_of(&self, path: &Path) -> Option<&str> {
        let id = &self.files.iter().find(|(_, known)| known == path)?.0;
        self.resources
            .iter()
            .find(|resource| &resource.id == id)
            .map(|resource| resource.description.as_str())
            .filter(|description| !description.is_empty())
    }
}

#[derive(Deserialize, Default)]
struct RawVault {
    #[serde(default)]
    version: u32,
    /// Version 2: notes and files, each read on its own so that one bad entry is not the vault.
    #[serde(default)]
    entries: Vec<Value>,
    #[serde(default)]
    profile: Vec<RawField>,
    #[serde(default)]
    resumes: Vec<RawResume>,
    #[serde(default)]
    answers: Vec<RawAnswer>,
}

#[derive(Deserialize)]
struct RawField {
    key: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    policy: Option<String>,
    #[serde(default)]
    sensitive: Option<bool>,
}

#[derive(Deserialize)]
struct RawResume {
    id: String,
    file: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    default: bool,
}

#[derive(Deserialize)]
struct RawAnswer {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    text: String,
}

/// Reads the `vault.json` in `directory`, of version 2 or, when it has not been moved yet, of
/// version 1. A file that is missing or cannot be read is an empty vault: never a failed run.
pub fn read(directory: &Path) -> RunVault {
    let path = directory.join("vault.json");
    let Ok(text) = fs::read_to_string(&path) else {
        return RunVault::default();
    };
    let raw: RawVault = match serde_json::from_str(&text) {
        Ok(raw) => raw,
        Err(why) => {
            eprintln!(
                "The vault {} could not be read, so the run goes without it: {why}",
                path.display()
            );
            return RunVault::default();
        }
    };
    if raw.version >= 2 || !raw.entries.is_empty() {
        let memory = load(&raw.entries, directory);
        let (resources, files) = resources(&memory.documents);
        return RunVault {
            vault: memory.vault,
            resources,
            files,
        };
    }
    read_version_1(raw, directory)
}

/// The vault of version 1, read as it was: details with a policy each, answers and résumés.
fn read_version_1(raw: RawVault, directory: &Path) -> RunVault {
    let mut out = RunVault::default();
    for field in raw.profile {
        if !is_version_1_key(&field.key) {
            eprintln!(
                "A vault detail has the key {:?}, which is not lowercase letters, digits and underscores; it is left out.",
                field.key
            );
            continue;
        }
        if out.vault.fields.iter().any(|known| known.key == field.key) {
            continue;
        }
        let policy = match field.policy.as_deref() {
            Some("fill") => Policy::Fill,
            Some("never") => Policy::Never,
            // An unknown or missing policy is the careful one.
            _ => Policy::Ask,
        };
        let label = if field.label.trim().is_empty() {
            field.key.replace('_', " ")
        } else {
            field.label
        };
        out.vault.fields.push(Field::new(
            &field.key,
            &label,
            field.value.as_deref().unwrap_or(""),
            policy,
            field.sensitive.unwrap_or(false),
        ));
    }
    for answer in raw.answers {
        if !is_version_1_id(&answer.id)
            || answer.text.trim().is_empty()
            || out.vault.answers.iter().any(|known| known.id == answer.id)
        {
            continue;
        }
        let title = title_or_id(&answer.title, &answer.id);
        out.vault.answers.push(Answer {
            id: answer.id,
            title,
            text: answer.text.trim().to_owned(),
        });
    }
    let mut resumes: Vec<(Resource, PathBuf)> = Vec::new();
    for resume in raw.resumes {
        if !is_version_1_id(&resume.id) || resumes.iter().any(|(known, _)| known.id == resume.id) {
            continue;
        }
        let path = directory.join(&resume.file);
        if !path.is_file() {
            eprintln!(
                "The résumé {:?} is not at {}; it is left out.",
                resume.id,
                path.display()
            );
            continue;
        }
        let default = resume.default && !resumes.iter().any(|(known, _)| known.default);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let tags: Vec<&str> = resume
            .tags
            .iter()
            .map(|tag| tag.trim())
            .filter(|tag| !tag.is_empty())
            .collect();
        let mut description = title_or_id(&resume.title, &resume.id);
        if !tags.is_empty() {
            description.push_str(&format!(" (tags: {})", tags.join(", ")));
        }
        let resource = Resource {
            id: resume.id,
            media_type: media_type(&name).to_owned(),
            name,
            description,
            default,
            ..Resource::default()
        };
        resumes.push((resource, path));
    }
    // The default first: it is the file an upload that names none gets.
    resumes.sort_by_key(|(resource, _)| !resource.default);
    for (resource, path) in resumes {
        out.files.push((resource.id.clone(), path));
        out.resources.push(resource);
    }
    out
}

fn title_or_id(title: &str, id: &str) -> String {
    if title.trim().is_empty() {
        id.replace('-', " ")
    } else {
        title.trim().to_owned()
    }
}

fn is_version_1_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_version_1_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The values of the private notes, by key, in memory only. Shared between the run and the window
/// that hands it a detail the person gave privately.
#[derive(Clone, Default)]
pub struct Secrets {
    values: Arc<Mutex<BTreeMap<String, String>>>,
}

impl Secrets {
    /// Takes the values sent, for the keys sent; values from before stay for the other keys.
    pub fn set(&self, values: BTreeMap<String, String>) {
        self.held().extend(values);
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.held().get(key).cloned()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, String>> {
        self.values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Takes every value out of a text, leaving `[private]`.
    pub fn scrub_text(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for value in self
            .held()
            .values()
            .filter(|value| value.chars().count() >= MIN_SCRUBBED)
        {
            if out.contains(value.as_str()) {
                out = out.replace(value.as_str(), PRIVATE);
            }
        }
        out
    }

    /// Takes every value out of everything a look says in words: the page map, the focused field,
    /// the notes, the results of the actions. Pictures (data URLs) are left alone.
    pub fn scrub(&self, observation: &mut Observation) {
        if self
            .held()
            .values()
            .all(|value| value.chars().count() < MIN_SCRUBBED)
        {
            return;
        }
        let Ok(mut value) = serde_json::to_value(&*observation) else {
            return;
        };
        if self.scrub_value(&mut value)
            && let Ok(clean) = serde_json::from_value::<Observation>(value)
        {
            *observation = clean;
        }
    }

    /// Takes every value out of what became of the actions.
    pub fn scrub_results(&self, results: &mut [ActionResult]) {
        for result in results {
            result.detail = self.scrub_text(&result.detail);
            result.error = self.scrub_text(&result.error);
            // What an action did to the page names the controls it added or removed, which can
            // echo what was typed (a chip, an alert).
            result.effect = self.scrub_text(&result.effect);
        }
    }

    fn scrub_value(&self, value: &mut Value) -> bool {
        match value {
            Value::String(text) if !text.starts_with("data:") => {
                let clean = self.scrub_text(text);
                let changed = clean != *text;
                if changed {
                    *text = clean;
                }
                changed
            }
            Value::Array(items) => items
                .iter_mut()
                .fold(false, |changed, item| self.scrub_value(item) | changed),
            Value::Object(map) => map
                .values_mut()
                .fold(false, |changed, item| self.scrub_value(item) | changed),
            _ => false,
        }
    }
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Secrets({} held)", self.held().len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sid_harness::observe::Focus;
    use sid_harness::page::{PageMap, PageNode};

    fn put(base: &Path, path: &str, bytes: &[u8]) {
        let file = base.join(FILES_FOLDER).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }

    fn file(id: &str, path: &str, sha: &str, memo: &str) -> VaultFile {
        VaultFile {
            id: id.into(),
            path: path.into(),
            disk: PathBuf::from(format!("/vault/{path}")),
            sha256: sha.into(),
            memo: memo.into(),
            star: false,
            lock: false,
        }
    }

    #[test]
    fn a_bad_entry_is_left_out_and_never_the_whole_vault() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "Resume/Go/Jane Doe.pdf", b"%PDF go");
        let entries = [
            json!({"id": "n1", "kind": "note", "path": "Personal details", "text": "First name: Jane"}),
            json!({"kind": "note", "path": "No id", "text": "x"}),
            json!({"id": "n2", "kind": "note", "path": "../outside", "text": "x"}),
            json!({"id": "n3", "kind": "note", "path": "/absolute", "text": "x"}),
            json!({"id": "n4", "kind": "note", "path": "A//B", "text": "x"}),
            json!({"id": "n5", "kind": "note", "path": "personal DETAILS", "text": "cased otherwise"}),
            json!({"id": "n1", "kind": "note", "path": "Another", "text": "the same id"}),
            json!({"id": "n6", "kind": "video", "path": "Clip"}),
            json!({"id": "f1", "kind": "file", "path": "Resume/Go/Jane Doe.pdf", "sha256": "AA", "memo": "Go résumé"}),
            json!({"id": "f2", "kind": "file", "path": "Resume/Missing.pdf"}),
            json!({"id": "Bad Id", "kind": "note", "path": "Spaced", "text": "x"}),
            json!("not even an object"),
        ];
        let memory = load(&entries, dir.path());
        let labels: Vec<&str> = memory
            .vault
            .fields
            .iter()
            .map(|f| f.label.as_str())
            .collect();
        assert_eq!(labels, ["Personal details"]);
        assert_eq!(memory.documents.len(), 1);
        assert_eq!(memory.documents[0].file.id, "f1");
        assert_eq!(memory.documents[0].file.sha256, "aa");
    }

    /// The file 2.75.1 writes (`app/Tests/vault/golden/vault.json`) is read as the app means it.
    #[test]
    fn the_file_the_app_writes_is_read_as_the_app_means_it() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("vault.json"),
            include_str!("../tests/golden/vault.json"),
        )
        .unwrap();
        for path in [
            "Resume - Jane/Go + Rust/Jane Doe.pdf",
            "Resume - Jane/Go + Rust/Jane Doe.docx",
            "Resume - Jane/C# + Angular/Jane Doe.pdf",
        ] {
            put(dir.path(), path, b"%PDF");
        }
        let run = read(dir.path());
        let details = run
            .vault
            .fields
            .iter()
            .find(|f| f.label == "Personal details")
            .unwrap();
        assert_eq!(
            (details.value.as_str(), details.policy, details.sensitive),
            ("First name: Jane\nCity: Berlin", Policy::Fill, false)
        );
        let private = run
            .vault
            .fields
            .iter()
            .find(|f| f.key == "national_id")
            .unwrap();
        assert_eq!(
            (
                private.label.as_str(),
                private.policy,
                private.sensitive,
                private.value.as_str()
            ),
            ("Private/National ID", Policy::Ask, true, "")
        );
        assert_eq!(run.vault.fields.len(), 3);
        assert!(run.vault.answers.is_empty());
        assert_eq!(
            run.resources.len(),
            2,
            "a pdf and a docx of one name are one document"
        );
        let go = &run.resources[0];
        assert_eq!(
            (go.id.as_str(), go.description.as_str()),
            ("f000001", "Resume - Jane/Go + Rust/Jane Doe.pdf")
        );
        assert_eq!(
            (go.memo.as_str(), go.default, go.ask),
            ("Backend résumé: Go and Rust, 8 years.", true, false)
        );
        assert_eq!(
            (go.name.as_str(), go.media_type.as_str()),
            ("Jane Doe.pdf", "application/pdf")
        );
        let angular = &run.resources[1];
        assert_eq!(
            (
                angular.id.as_str(),
                angular.memo.as_str(),
                angular.default,
                angular.ask
            ),
            ("f000003", "", false, true)
        );
        let copy = run.file_for("").unwrap().to_owned();
        assert_eq!(
            copy,
            dir.path()
                .join(FILES_FOLDER)
                .join("Resume - Jane/Go + Rust/Jane Doe.pdf")
        );
        assert_eq!(
            run.label_of(&copy),
            Some("Resume - Jane/Go + Rust/Jane Doe.pdf")
        );
        assert!(
            run.file_for("f000002").is_none(),
            "the docx is not a document of its own"
        );
    }

    #[test]
    fn a_private_note_has_no_value_and_is_named_by_its_id() {
        let entries = [
            json!({"id": "national_id", "kind": "note", "path": "Private/National ID", "private": true, "text": "123-45-6789"}),
            json!({"id": "with-dash", "kind": "note", "path": "Private/Bad key", "private": true}),
        ];
        let memory = load(&entries, Path::new("/nowhere"));
        assert_eq!(memory.vault.fields.len(), 1);
        let field = &memory.vault.fields[0];
        assert_eq!(
            (field.key.as_str(), field.policy, field.sensitive),
            ("national_id", Policy::Ask, true)
        );
        assert!(field.value.is_empty());
        let block = memory.vault.prompt_block();
        assert!(
            block.contains(
                "- Private/National ID [national_id]: the person is asked first, each run"
            ),
            "{block}"
        );
        assert!(!block.contains("123-45-6789"));
    }

    #[test]
    fn every_open_note_is_shown_whole_in_the_order_of_its_path() {
        let long = "word ".repeat(1_000);
        let entries = [
            json!({"id": "b", "kind": "note", "path": "details/Phone", "text": "+1 415 555 0132"}),
            json!({"id": "a", "kind": "note", "path": "Cover letter", "text": long}),
            json!({"id": "j", "kind": "note", "path": "Empty", "text": "   "}),
        ];
        let memory = load(&entries, Path::new("/nowhere"));
        let shown: Vec<(&str, &str)> = memory
            .vault
            .fields
            .iter()
            .map(|f| (f.label.as_str(), f.value.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Cover letter", long.trim()),
                ("details/Phone", "+1 415 555 0132")
            ]
        );
    }

    #[test]
    fn copies_and_formats_of_one_document_are_one_and_one_star_stays() {
        let mut docx = file("f1", "Resume/Go/Jane Doe.docx", "d1", "Go résumé");
        docx.star = true;
        let pdf = file("f2", "Resume/Go/Jane Doe.pdf", "p1", "");
        let mut java = file("f3", "Resume/Java/Jane Doe.pdf", "p2", "Java résumé");
        java.star = true;
        let image = file("f4", "Resume/Java/Jane Doe.png", "i1", "");
        let mut copy = file("f5", "Resume copy/Java/Jane Doe.pdf", "p2", "");
        copy.lock = true;
        let documents = documents(vec![java, docx, copy, image, pdf]);
        let names: Vec<(&str, &str, bool, bool)> = documents
            .iter()
            .map(|d| (d.file.id.as_str(), d.memo.as_str(), d.star, d.lock))
            .collect();
        assert_eq!(
            names,
            [
                ("f2", "Go résumé", true, false),
                ("f3", "Java résumé", false, true)
            ]
        );
        let (resources, paths) = resources(&documents);
        assert_eq!(resources.iter().filter(|r| r.default).count(), 1);
        assert!(resources.iter().all(|r| r.bytes.is_empty()));
        assert_eq!(
            paths[0],
            (
                "f2".to_owned(),
                PathBuf::from("/vault/Resume/Go/Jane Doe.pdf")
            )
        );
    }

    /// Eighty stack folders, each with the same résumé as a pdf and as a docx: listed to the model
    /// within the budget, each file named by its path.
    #[test]
    fn eighty_documents_of_the_same_name_are_listed_within_the_budget() {
        let mut files = Vec::new();
        for i in 0..80 {
            let stack = format!("Stack {i:02} + Framework {}", (i * 7) % 13);
            for ext in ["docx", "pdf"] {
                let memo = if ext == "pdf" {
                    format!(
                        "Backend résumé for the {stack} stack: eight years, payments and infrastructure, English."
                    )
                } else {
                    String::new()
                };
                files.push(file(
                    &format!("f{i:02}{ext}"),
                    &format!("Resume - Stanley/{stack}/Stanley Wang.{ext}"),
                    &format!("{i}{ext}"),
                    &memo,
                ));
            }
        }
        let documents = documents(files);
        assert_eq!(documents.len(), 80);
        let (resources, paths) = resources(&documents);
        assert!(paths.iter().all(|(id, _)| id.ends_with("pdf")));
        let section = sid_harness::prompt::files_section(&resources);
        assert!(section.len() <= sid_harness::prompt::FILES_BUDGET);
        assert_eq!(section.lines().count(), 80);
        assert!(
            section.lines().all(|line| line.contains("eight years")),
            "{section}"
        );
    }

    #[test]
    fn a_vault_not_moved_yet_is_still_read() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("resumes")).unwrap();
        fs::write(dir.path().join("resumes/a.pdf"), b"%PDF a").unwrap();
        fs::write(dir.path().join("resumes/b.pdf"), b"%PDF b").unwrap();
        fs::write(
            dir.path().join("vault.json"),
            r#"{"version": 1,
            "profile": [
                {"key": "first_name", "label": "First name", "value": "Jane", "policy": "fill"},
                {"key": "national_id", "value": "should-not-be-here", "policy": "ask", "sensitive": true},
                {"key": "Bad Key", "value": "y"}
            ],
            "resumes": [
                {"id": "cv-b", "file": "resumes/b.pdf", "title": "Frontend", "tags": ["frontend", " english "]},
                {"id": "cv-a", "file": "resumes/a.pdf", "title": "Backend", "default": true},
                {"id": "cv-c", "file": "resumes/missing.pdf"}
            ],
            "answers": [{"id": "why-remote", "text": "  I focus best at home.  "}]}"#,
        )
        .unwrap();
        let run = read(dir.path());
        let keys: Vec<&str> = run.vault.fields.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["first_name", "national_id"]);
        assert_eq!(run.vault.fields[1].label, "national id");
        assert!(run.vault.fields[1].value.is_empty());
        assert_eq!(run.vault.answers[0].title, "why remote");
        let listed: Vec<(&str, &str)> = run
            .resources
            .iter()
            .map(|r| (r.id.as_str(), r.description.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                ("cv-a", "Backend"),
                ("cv-b", "Frontend (tags: frontend, english)")
            ]
        );
        assert_eq!(
            run.file_for(""),
            Some(dir.path().join("resumes/a.pdf").as_path())
        );
        assert!(read(&dir.path().join("nowhere")).vault.is_empty());
    }

    #[test]
    fn what_the_page_reports_of_a_typed_secret_is_taken_out_and_pictures_are_not_touched() {
        let secrets = Secrets::default();
        secrets.set(BTreeMap::from([
            ("national_id".to_owned(), "123-45-6789".to_owned()),
            ("short".to_owned(), "ab".to_owned()),
        ]));
        let mut observation = Observation {
            screenshot: "data:image/png;base64,MTIzLTQ1LTY3ODk=".into(),
            url: "https://jobs.test/apply?ref=123-45-6789".into(),
            focus: Some(Focus {
                tag: "input".into(),
                label: "National ID".into(),
                value: "123-45-6789".into(),
                ..Default::default()
            }),
            notes: vec!["The field shows 123-45-6789 now.".into()],
            page: Some(PageMap {
                nodes: vec![
                    PageNode {
                        id: 3,
                        role: "textbox".into(),
                        name: "National ID".into(),
                        value: "123-45-6789".into(),
                        ..Default::default()
                    },
                    PageNode {
                        id: 4,
                        role: "text".into(),
                        name: "A label about abc".into(),
                        ..Default::default()
                    },
                ],
            }),
            ..Default::default()
        };
        secrets.scrub(&mut observation);
        assert!(
            !serde_json::to_string(&observation)
                .unwrap()
                .contains("123-45-6789")
        );
        assert_eq!(observation.focus.as_ref().unwrap().value, PRIVATE);
        assert_eq!(
            observation.page.as_ref().unwrap().nodes[1].name,
            "A label about abc"
        );
        assert_eq!(
            observation.screenshot,
            "data:image/png;base64,MTIzLTQ1LTY3ODk="
        );
        let mut results = [ActionResult {
            id: "s1".into(),
            ok: true,
            detail: "typed 11 characters: 123-45-6789".into(),
            ..Default::default()
        }];
        secrets.scrub_results(&mut results);
        assert_eq!(results[0].detail, "typed 11 characters: [private]");
        assert_eq!(format!("{secrets:?}"), "Secrets(2 held)");
    }
}
