use std::{
    env, fs,
    io::{self, Write as _},
    path::Path,
    sync::Mutex,
};

use toml_edit::{DocumentMut, value};
use zeroize::Zeroizing;

use super::Provider;

pub(crate) enum Change {
    Inspect,
    Select(Provider),
    Save(Provider, Zeroizing<String>),
    Remove(Provider),
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Credentials {
    pub provider: Provider,
    pub file_key: bool,
    pub environment_key: bool,
}

static EDIT: Mutex<()> = Mutex::new(());

pub(crate) fn update_credentials(path: &Path, change: Change) -> Result<Credentials, String> {
    if let Change::Save(provider, key) = &change {
        super::key_check::verify(*provider, key)?;
    }
    let _edit = EDIT.lock().map_err(|_| "Could not lock agent.toml.")?;
    let mut document = read(path)?;
    match change {
        Change::Inspect => return Ok(status(&document)),
        Change::Select(provider) => document["provider"] = value(provider.key()),
        Change::Save(provider, key) => {
            document.remove(provider.variable());
            document[provider.field()] = value(key.as_str());
            document["provider"] = value(provider.key());
        }
        Change::Remove(provider) => {
            document.remove(provider.variable());
            document.remove(provider.field());
        }
    }
    write(path, &document).map_err(|error| format!("Could not save agent.toml. {error}"))?;
    Ok(status(&document))
}

fn read(path: &Path) -> Result<DocumentMut, String> {
    let source = match fs::read_to_string(path) {
        Ok(source) => Zeroizing::new(source),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(DocumentMut::new());
        }
        Err(error) => return Err(format!("Could not read agent.toml. {error}")),
    };
    source
        .parse()
        .map_err(|_| "Invalid agent.toml. Check the quotes and setting names.".into())
}

fn status(document: &DocumentMut) -> Credentials {
    let provider = document
        .get("provider")
        .and_then(|item| item.as_str())
        .and_then(Provider::from_key)
        .unwrap_or_else(|| {
            if has_file_key(document, Provider::OpenRouter)
                || has_environment_key(Provider::OpenRouter)
            {
                Provider::OpenRouter
            } else if has_file_key(document, Provider::OpenAi)
                || has_environment_key(Provider::OpenAi)
            {
                Provider::OpenAi
            } else {
                Provider::OpenRouter
            }
        });
    Credentials {
        provider,
        file_key: has_file_key(document, provider),
        environment_key: has_environment_key(provider),
    }
}

fn has_file_key(document: &DocumentMut, provider: Provider) -> bool {
    document
        .get(provider.field())
        .or_else(|| document.get(provider.variable()))
        .and_then(|item| item.as_str())
        .is_some_and(|key| !key.trim().is_empty())
}

fn has_environment_key(provider: Provider) -> bool {
    env::var(provider.variable()).is_ok_and(|key| !key.trim().is_empty())
}

fn write(path: &Path, document: &DocumentMut) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("No configuration directory."))?;
    let encoded = Zeroizing::new(document.to_string());
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(encoded.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
