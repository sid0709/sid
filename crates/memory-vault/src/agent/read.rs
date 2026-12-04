use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use serde_json::Value;
use sid_harness::{
    task::Resource,
    vault::{Answer, Field, Policy, Vault},
};

use super::{load, media_type, resources};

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
