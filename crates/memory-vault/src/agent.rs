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
//! The values of the private notes are kept apart (`Secrets`, the harness's): the model is told a
//! detail by key and never its value, the run's browser puts the value into the typing on the way
//! out and takes it out of what the page reports on the way back, so that no look the model reads
//! holds what the run typed. A screenshot is a picture of the page and shows what the page shows.

mod read;

pub use read::read;
// What a run is handed of the vault, and the words of its private notes kept apart, are the harness's
// (docs/agent-core.md H3.4 in the app).
pub use sid_harness::{
    handed::RunVault,
    secrets::{PRIVATE, Secrets},
};

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use serde::Deserialize;
use serde_json::Value;
use sid_harness::{
    task::Resource,
    vault::{Field, Policy, Vault},
};

use crate::{
    disk::FILES_FOLDER,
    memo::clean_memo,
    names::{is_valid_id, is_valid_key, is_valid_path},
};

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

#[cfg(test)]
mod tests;
