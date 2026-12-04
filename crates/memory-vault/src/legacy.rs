//! The vault of version 1 (details with a policy each, résumés with tags, answers), and its move
//! into the memory vault. The move runs once, the first time the store finds a `vault.json` of
//! version 1; it never deletes anything of the old vault.

use std::path::Path;

use serde_json::{Map, Value};

use crate::{
    book::Book,
    disk::Disk,
    entry::Entry,
    hash::sha256_file,
    names::{clean_path, normalized_memo, slug, split_name, unique_path},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    /// Typed whenever a page asks for it.
    Fill,
    /// The person is asked, each run, before it is typed.
    Ask,
    /// Never typed, whatever the page asks.
    Never,
}

/// One detail about the person. A detail that is sensitive, or whose policy is not `fill`, kept
/// its value in the keychain, under its key.
#[derive(Clone, Debug)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub value: Option<String>,
    pub policy: Policy,
    pub sensitive: bool,
}

/// A résumé: a file in the app's `resumes` folder (or anywhere, by its full path), with a title
/// and tags.
#[derive(Clone, Debug)]
pub struct Resume {
    pub id: String,
    pub file: String,
    pub title: String,
    pub tags: Vec<String>,
    pub default: bool,
}

/// An answer the person approved.
#[derive(Clone, Debug)]
pub struct Answer {
    pub id: String,
    pub title: String,
    pub text: String,
}

/// `vault.json` of version 1. An item that cannot be read is passed over, not the vault.
#[derive(Clone, Debug, Default)]
pub struct Vault {
    pub profile: Vec<Field>,
    pub resumes: Vec<Resume>,
    pub answers: Vec<Answer>,
}

/// A member that may be missing or `null`; `Err` when it is something else than `read` takes.
fn optional<T>(
    map: &Map<String, Value>,
    name: &str,
    read: impl Fn(&Value) -> Option<T>,
) -> Result<Option<T>, ()> {
    match map.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => read(value).map(Some).ok_or(()),
    }
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn required(map: &Map<String, Value>, name: &str) -> Result<String, ()> {
    map.get(name).and_then(text).ok_or(())
}

fn field(value: &Value) -> Result<Field, ()> {
    let map = value.as_object().ok_or(())?;
    let key = required(map, "key")?;
    Ok(Field {
        label: optional(map, "label", text)?.unwrap_or_else(|| key.clone()),
        value: optional(map, "value", text)?,
        policy: match map.get("policy").and_then(Value::as_str) {
            Some("fill") => Policy::Fill,
            Some("never") => Policy::Never,
            _ => Policy::Ask,
        },
        sensitive: optional(map, "sensitive", Value::as_bool)?.unwrap_or(false),
        key,
    })
}

fn resume(value: &Value) -> Result<Resume, ()> {
    let map = value.as_object().ok_or(())?;
    let id = required(map, "id")?;
    let tags = |value: &Value| {
        value
            .as_array()?
            .iter()
            .map(text)
            .collect::<Option<Vec<_>>>()
    };
    Ok(Resume {
        file: optional(map, "file", text)?.unwrap_or_default(),
        title: optional(map, "title", text)?.unwrap_or_else(|| id.clone()),
        tags: optional(map, "tags", tags)?.unwrap_or_default(),
        default: optional(map, "default", Value::as_bool)?.unwrap_or(false),
        id,
    })
}

fn answer(value: &Value) -> Result<Answer, ()> {
    let map = value.as_object().ok_or(())?;
    let id = required(map, "id")?;
    Ok(Answer {
        title: optional(map, "title", text)?.unwrap_or_else(|| id.clone()),
        text: optional(map, "text", text)?.unwrap_or_default(),
        id,
    })
}

impl Vault {
    /// Nothing when one of the lists is not a list.
    pub fn decode(object: &Map<String, Value>) -> Option<Self> {
        fn list<T>(
            object: &Map<String, Value>,
            name: &str,
            read: fn(&Value) -> Result<T, ()>,
        ) -> Option<Vec<T>> {
            match object.get(name) {
                None | Some(Value::Null) => Some(Vec::new()),
                Some(Value::Array(items)) => {
                    Some(items.iter().filter_map(|item| read(item).ok()).collect())
                }
                Some(_) => None,
            }
        }
        Some(Self {
            profile: list(object, "profile", field)?,
            resumes: list(object, "resumes", resume)?,
            answers: list(object, "answers", answer)?,
        })
    }
}

/// What the move made, and what the person is to be told.
#[derive(Debug, Default)]
pub struct Outcome {
    pub entries: Vec<Entry>,
    pub notices: Vec<String>,
    /// Keychain items whose account had to change to be a valid id: from, to.
    pub keychain_moves: Vec<(String, String)>,
}

/// Moves a vault of version 1 into entries of version 2:
///
/// - the details that are not sensitive become one note, "Personal details";
/// - a sensitive detail, or one that asks first, with a value in the keychain becomes a private
///   note under `Private/` that keeps the detail's key as its id, so its keychain item is the
///   same one and nothing is read or copied; a detail marked "never use" is not moved;
/// - an answer becomes a note under `Answers/`;
/// - a résumé is copied to `Resumes/` in the vault's folder, with the same name, and its title
///   and tags become its memo (a title that is only its file's name is not one).
///
/// `has_secret` says whether the keychain holds a value for a key (without reading it). Fails
/// when a copy fails, before anything is written.
pub fn migrate(
    old: &Vault,
    directory: &Path,
    disk: &Disk,
    has_secret: &dyn Fn(&str) -> bool,
) -> std::io::Result<Outcome> {
    let mut out = Outcome::default();
    let mut book = Book::default();

    // The details that are not sensitive, as lines of one note.
    let mut lines = Vec::new();
    let mut never_used = Vec::new();
    let mut typed_before = Vec::new();
    for field in &old.profile {
        let label = field.label.trim();
        let shown = if label.is_empty() {
            field.key.as_str()
        } else {
            label
        };
        if field.policy == Policy::Never {
            never_used.push(shown.to_owned());
            continue;
        }
        if field.sensitive || field.policy != Policy::Fill {
            if !has_secret(&field.key) {
                continue;
            }
            let key = slug(&field.key, '_', "detail", 48);
            let Some(note) = book.add_note(&format!("Private/{shown}"), "", true, Some(&key))
            else {
                continue;
            };
            if note.id != field.key {
                out.keychain_moves.push((field.key.clone(), note.id));
            }
            if field.policy == Policy::Fill {
                typed_before.push(shown.to_owned());
            }
        } else if let Some(value) = field
            .value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            lines.push(format!("{shown}: {value}"));
        }
    }
    if !lines.is_empty() {
        book.add_note("Personal details", &lines.join("\n"), false, None);
    }
    if !never_used.is_empty() {
        out.notices.push(format!(
            "Not moved, because they were set to Never use: {}. Their values are still in the Keychain.",
            never_used.join(", ")
        ));
    }
    if !typed_before.is_empty() {
        out.notices.push(format!(
            "These sensitive details used to be typed without asking; they are private notes now, and the agent asks you first: {}.",
            typed_before.join(", ")
        ));
    }

    for answer in &old.answers {
        let text = answer.text.trim();
        if text.is_empty() {
            continue;
        }
        let title = answer.title.trim();
        let title = if title.is_empty() { &answer.id } else { title };
        book.add_note(&format!("Answers/{title}"), text, false, None);
    }

    for resume in old.resumes.iter().filter(|resume| !resume.file.is_empty()) {
        // An absolute path is its own; another is under the app's folder.
        let source = directory.join(&resume.file);
        if !source.exists() {
            out.notices.push(format!(
                "The résumé “{}” was left out: its file is not at {}.",
                resume.title, resume.file
            ));
            continue;
        }
        let Some(name) = source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        let Some(cleaned) = clean_path(&format!("Resumes/{name}")) else {
            continue;
        };
        let path = unique_path(&cleaned, &book.path_keys());
        let unreadable = format!(
            "The résumé “{}” was left out: its file could not be read.",
            resume.title
        );
        if source.is_dir() {
            out.notices.push(unreadable);
            continue;
        }
        disk.copy(&source, &path)?;
        let Ok(sha256) = sha256_file(&disk.path(&path)) else {
            disk.remove(&path);
            out.notices.push(unreadable);
            continue;
        };
        let memo = memo_of(resume, split_name(&name).0);
        book.add_file(&path, &sha256, &memo, resume.default, false, false);
    }

    out.entries = book.entries().to_vec();
    Ok(out)
}

/// The old title and tags as one line, for the memo. A title that is only the file's name says
/// nothing the path does not.
fn memo_of(resume: &Resume, stem: &str) -> String {
    let mut parts = Vec::new();
    let title = resume.title.trim();
    if !title.is_empty() && title != stem && title != resume.id {
        parts.push(title.to_owned());
    }
    let tags: Vec<&str> = resume
        .tags
        .iter()
        .map(|tag| tag.trim())
        .filter(|tag| !tag.is_empty())
        .collect();
    if !tags.is_empty() {
        parts.push(tags.join(", "));
    }
    normalized_memo(&parts.join(" \u{2014} "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_vault_of_version_1_becomes_notes_and_files() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("resumes")).unwrap();
        fs::write(home.path().join("resumes/Jane Doe.pdf"), "%PDF").unwrap();
        let old: Value = serde_json::from_str(
            r#"{"version":1,
            "profile":[
                {"key":"first_name","label":"First name","value":" Jane ","policy":"fill","sensitive":false},
                {"key":"National-ID","label":"National ID","policy":"ask","sensitive":true},
                {"key":"salary","label":"Salary","policy":"fill","sensitive":true},
                {"key":"dob","label":"Date of birth","policy":"never","sensitive":true},
                {"key":"gone","policy":"ask"},
                {"label":"no key"}
            ],
            "resumes":[
                {"id":"cv","file":"resumes/Jane Doe.pdf","title":"Backend","tags":["Go"," english "],"default":true},
                {"id":"lost","file":"resumes/none.pdf","title":"Gone"}
            ],
            "answers":[{"id":"why","title":"Why remote?","text":" Because. "},{"id":"empty","text":" "}]}"#,
        )
        .unwrap();
        let old = Vault::decode(old.as_object().unwrap()).unwrap();
        assert_eq!(old.profile.len(), 5);
        let disk = Disk::of(home.path());
        let outcome = migrate(&old, home.path(), &disk, &|key| key != "gone").unwrap();
        let paths: Vec<(&str, &str)> = outcome
            .entries
            .iter()
            .map(|entry| (entry.path.as_str(), entry.text.as_str()))
            .collect();
        assert_eq!(
            paths,
            [
                ("Private/National ID", ""),
                ("Private/Salary", ""),
                ("Personal details", "First name: Jane"),
                ("Answers/Why remote?", "Because."),
                ("Resumes/Jane Doe.pdf", ""),
            ]
        );
        assert_eq!(outcome.entries[0].id, "national_id");
        assert_eq!(
            outcome.keychain_moves,
            [("National-ID".to_owned(), "national_id".to_owned())]
        );
        let file = &outcome.entries[4];
        assert!(file.star && !file.analyzed);
        assert_eq!(file.memo, "Backend \u{2014} Go, english");
        assert!(disk.exists("Resumes/Jane Doe.pdf"));
        assert_eq!(
            outcome.notices,
            [
                "Not moved, because they were set to Never use: Date of birth. Their values are still in the Keychain.",
                "These sensitive details used to be typed without asking; they are private notes now, and the agent asks you first: Salary.",
                "The résumé “Gone” was left out: its file is not at resumes/none.pdf.",
            ]
        );
        let broken: Value = serde_json::from_str(r#"{"profile":{}}"#).unwrap();
        assert!(Vault::decode(broken.as_object().unwrap()).is_none());
    }
}
