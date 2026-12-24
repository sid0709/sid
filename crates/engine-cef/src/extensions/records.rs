//! What Chromium keeps about each installed extension in the profile's preferences
//! (`extensions.settings.<id>`), as a list the toolbar and Settings can show. Chromium has no
//! client API for this (CEF has no extension interface), so the preferences are what is read.
//!
//! Reading is pure: `from_settings` takes the preferences as JSON and says where to find the
//! files an extension keeps, so that it is tested on made-up preferences.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::permissions;

/// One installed extension.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Record {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) version: String,
    /// The manifest's `version`, which the Web Store has; `version` may be its `version_name`,
    /// which is text to show and no version to install.
    pub(crate) install_version: String,
    pub(crate) description: String,
    pub(crate) enabled: bool,
    pub(crate) pinned: bool,
    /// Where it stands among the pinned ones, which is the order of the toolbar; 0 when it is
    /// not pinned.
    pub(crate) pin_position: usize,
    /// Allowed in private windows, which Chromium keeps off for every extension until asked.
    pub(crate) incognito: bool,
    /// Loaded from a folder on this computer rather than installed from the Web Store.
    pub(crate) unpacked: bool,
    /// What it may do, in plain words (`permissions::describe`).
    pub(crate) permissions: Vec<String>,
    /// It may read and change every site.
    pub(crate) all_sites: bool,
    /// The sites it may read and change, when not every site.
    pub(crate) sites: Vec<String>,
    /// The page its toolbar button opens, relative to the extension's folder.
    pub(crate) popup: Option<String>,
    /// It has a toolbar button (an action).
    pub(crate) has_action: bool,
    /// The file of its icon.
    pub(crate) icon: Option<PathBuf>,
    /// The folder its files are in.
    pub(crate) directory: Option<PathBuf>,
    /// Its site access waits for a click ("On click" in Chromium's manager): it reads a site
    /// only once its button is pressed there, or where `granted_sites` let it.
    pub(crate) withheld: bool,
    /// The sites the person let it read while its access waits for a click (`*` for all).
    pub(crate) granted_sites: Vec<String>,
    /// Its options page, relative to its folder.
    pub(crate) options: Option<String>,
    /// The page of its side panel (`side_panel.default_path`), relative to its folder, and
    /// whether its button opens the panel (`chrome.sidePanel.setPanelBehavior`).
    pub(crate) side_panel: Option<String>,
    pub(crate) panel_on_click: bool,
}

/// An extension's own files, as far as reading its preferences needs them.
pub(crate) trait Files {
    /// The text of a file in the extension's folder, `None` when it is not there.
    fn read(&self, directory: &Path, relative: &str) -> Option<String>;
    /// Whether a file is there.
    fn exists(&self, path: &Path) -> bool;
}

/// The disk.
pub(crate) struct Disk;

impl Files for Disk {
    fn read(&self, directory: &Path, relative: &str) -> Option<String> {
        if relative.split('/').any(|part| part == "..") {
            return None;
        }
        std::fs::read_to_string(directory.join(relative)).ok()
    }

    fn exists(&self, path: &Path) -> bool {
        path.is_file()
    }
}

/// Every extension in `settings` (the value of `extensions.settings`), sorted by name, with the
/// pinned ones marked. `roots` are the folders extensions are installed under (a path in the
/// preferences that is not absolute is relative to one of them).
pub(crate) fn from_settings(
    settings: &Value,
    pinned: &[String],
    roots: &[PathBuf],
    files: &dyn Files,
) -> Vec<Record> {
    let Some(entries) = settings.as_object() else {
        return Vec::new();
    };
    let mut records: Vec<Record> = entries
        .iter()
        .filter_map(|(id, entry)| {
            let position = pinned.iter().position(|pinned| pinned == id);
            let mut record = record(id, entry, position.is_some(), roots, files)?;
            record.pin_position = position.unwrap_or(0);
            Some(record)
        })
        .collect();
    records.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    records
}

fn record(
    id: &str,
    entry: &Value,
    pinned: bool,
    roots: &[PathBuf],
    files: &dyn Files,
) -> Option<Record> {
    if !is_extension_id(id) {
        return None;
    }
    let manifest = entry.get("manifest")?;
    let location = entry.get("location").and_then(Value::as_i64).unwrap_or(0);
    // Chromium's own pieces (the PDF viewer, the Web Store app) are components, not extensions
    // anyone installed.
    if matches!(location, 5 | 10) {
        return None;
    }
    let directory = directory(entry, roots, files);
    let text = |key: &str| manifest.get(key).and_then(Value::as_str).unwrap_or("");
    let messages = Messages::of(manifest, directory.as_deref(), files);
    let localized = |value: &str| messages.resolve(value);
    let name = localized(text("name"));
    let state = entry.get("state").and_then(Value::as_i64).unwrap_or(1);
    let action = ["action", "browser_action", "page_action"]
        .into_iter()
        .find_map(|key| manifest.get(key));
    let popup = action
        .and_then(|action| action.get("default_popup"))
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty() && !path.contains("..") && !path.starts_with('/'))
        .map(str::to_owned);
    let (hosts, api) = split_permissions(manifest);
    let (all_sites, sites) = site_access(&hosts);
    let options = manifest
        .get("options_ui")
        .and_then(|ui| ui.get("page"))
        .or_else(|| manifest.get("options_page"))
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty() && !path.contains("..") && !path.starts_with('/'))
        .map(str::to_owned);
    let side_panel = manifest
        .get("side_panel")
        .and_then(|panel| panel.get("default_path"))
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty() && !path.contains("..") && !path.starts_with('/'))
        .map(str::to_owned);
    Some(Record {
        id: id.to_owned(),
        name: if name.is_empty() { id.to_owned() } else { name },
        version: manifest
            .get("version_name")
            .and_then(Value::as_str)
            .unwrap_or_else(|| text("version"))
            .to_owned(),
        install_version: text("version").to_owned(),
        description: localized(text("description")),
        enabled: state == 1 && !disabled(entry),
        pinned,
        pin_position: 0,
        incognito: entry
            .get("incognito")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        unpacked: matches!(location, 4 | 8),
        permissions: permissions::describe(&api),
        all_sites,
        sites,
        popup,
        has_action: action.is_some(),
        icon: icon(manifest, action, directory.as_deref(), files),
        directory,
        withheld: entry
            .get("withholding_permissions")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        granted_sites: granted_sites(entry),
        options,
        panel_on_click: side_panel.is_some()
            && entry
                .get("open_side_panel_on_icon_click")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        side_panel,
    })
}

/// An extension ID: 32 letters from `a` to `p`.
pub fn is_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

/// Whether Chromium keeps the extension off. It lists its reasons; an older profile has them as
/// the bits of a number.
fn disabled(entry: &Value) -> bool {
    match entry.get("disable_reasons") {
        Some(Value::Array(reasons)) => !reasons.is_empty(),
        Some(mask) => mask.as_i64().unwrap_or(0) != 0,
        None => false,
    }
}

/// The folder an extension's files are in: an unpacked one by the path it was loaded from, an
/// installed one by the path under the profile's `Extensions` folder.
fn directory(entry: &Value, roots: &[PathBuf], files: &dyn Files) -> Option<PathBuf> {
    let path = entry.get("path").and_then(Value::as_str)?;
    let path = Path::new(path);
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    roots
        .iter()
        .map(|root| root.join(path))
        .find(|candidate| files.exists(&candidate.join("manifest.json")))
        .or_else(|| roots.first().map(|root| root.join(path)))
}

/// The host patterns and the API permissions of a manifest. A Manifest V2 extension lists hosts
/// among its permissions; a V3 one in `host_permissions` and, for its content scripts, in their
/// `matches`.
fn split_permissions(manifest: &Value) -> (Vec<String>, Vec<String>) {
    let strings = |key: &str| -> Vec<String> {
        manifest
            .get(key)
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut hosts = strings("host_permissions");
    let mut api = Vec::new();
    for permission in strings("permissions") {
        if is_host_pattern(&permission) {
            hosts.push(permission);
        } else {
            api.push(permission);
        }
    }
    if let Some(scripts) = manifest.get("content_scripts").and_then(Value::as_array) {
        for script in scripts {
            if let Some(matches) = script.get("matches").and_then(Value::as_array) {
                hosts.extend(matches.iter().filter_map(Value::as_str).map(str::to_owned));
            }
        }
    }
    hosts.sort();
    hosts.dedup();
    (hosts, api)
}

fn is_host_pattern(permission: &str) -> bool {
    permission == "<all_urls>" || permission.contains("://")
}

/// Whether the patterns reach every site, and the sites they name when they do not.
fn site_access(hosts: &[String]) -> (bool, Vec<String>) {
    let everywhere = |pattern: &str| {
        matches!(
            pattern,
            "<all_urls>" | "*://*/*" | "http://*/*" | "https://*/*" | "*://*/"
        )
    };
    if hosts.iter().any(|pattern| everywhere(pattern)) {
        return (true, Vec::new());
    }
    let sites = hosts
        .iter()
        .filter_map(|pattern| {
            let rest = pattern.split_once("://")?.1;
            let host = rest.split('/').next().unwrap_or(rest);
            (!host.is_empty()).then(|| host.to_owned())
        })
        .collect::<HashSet<_>>();
    let mut sites: Vec<String> = sites.into_iter().collect();
    sites.sort();
    (false, sites)
}

/// The sites the person let an extension read while its access waits for a click: the hosts of
/// Chromium's `runtime_granted_permissions`, `*` for every site.
fn granted_sites(entry: &Value) -> Vec<String> {
    let Some(granted) = entry.get("runtime_granted_permissions") else {
        return Vec::new();
    };
    let patterns: Vec<String> = ["explicit_host", "scriptable_host"]
        .into_iter()
        .filter_map(|key| granted.get(key).and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    match site_access(&patterns) {
        (true, _) => vec!["*".to_owned()],
        (false, sites) => sites,
    }
}

/// The icon file of an extension: the toolbar button's own, else the extension's. A size near
/// 32 pixels is the one to draw a button of 16 points on a screen of twice the pixels.
fn icon(
    manifest: &Value,
    action: Option<&Value>,
    directory: Option<&Path>,
    files: &dyn Files,
) -> Option<PathBuf> {
    let directory = directory?;
    let chosen = action
        .and_then(|action| action.get("default_icon"))
        .and_then(choose_icon)
        .or_else(|| manifest.get("icons").and_then(choose_icon))?;
    if chosen.contains("..") || chosen.starts_with('/') {
        return None;
    }
    let path = directory.join(chosen.trim_start_matches("./"));
    files.exists(&path).then_some(path)
}

/// An icon path from a manifest's `icons` or `default_icon`: a string, or sizes to paths. The
/// smallest size of 32 or more, else the largest.
fn choose_icon(value: &Value) -> Option<String> {
    if let Some(path) = value.as_str() {
        return Some(path.to_owned());
    }
    let sizes = value.as_object()?;
    let mut by_size: Vec<(u32, &str)> = sizes
        .iter()
        .filter_map(|(size, path)| Some((size.parse().ok()?, path.as_str()?)))
        .collect();
    by_size.sort_unstable();
    by_size
        .iter()
        .find(|(size, _)| *size >= 32)
        .or_else(|| by_size.last())
        .map(|(_, path)| (*path).to_owned())
}

/// The words of an extension's own languages (`_locales/<language>/messages.json`), for a name or
/// a description that says `__MSG_name__`.
struct Messages {
    table: Option<Value>,
}

impl Messages {
    fn of(manifest: &Value, directory: Option<&Path>, files: &dyn Files) -> Self {
        let table = directory.and_then(|directory| {
            let default = manifest
                .get("default_locale")
                .and_then(Value::as_str)
                .filter(|locale| {
                    locale
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
                })?;
            // The person's language first when the extension has it, else its default.
            [default]
                .into_iter()
                .find_map(|locale| {
                    files.read(directory, &format!("_locales/{locale}/messages.json"))
                })
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        });
        Self { table }
    }

    /// `__MSG_name__` as the extension's own word for it; any other text as it is.
    fn resolve(&self, value: &str) -> String {
        let Some(key) = value
            .strip_prefix("__MSG_")
            .and_then(|rest| rest.strip_suffix("__"))
        else {
            return value.to_owned();
        };
        let message = self.table.as_ref().and_then(|table| {
            // Message names are not case sensitive.
            table.as_object()?.iter().find_map(|(name, entry)| {
                name.eq_ignore_ascii_case(key)
                    .then(|| entry.get("message")?.as_str())
                    .flatten()
            })
        });
        message.map_or_else(String::new, str::to_owned)
    }
}

#[cfg(test)]
mod tests;
