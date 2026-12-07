//! Delete data on exit: once Chromium has shut down at quit, the profiles that ask for it lose
//! their cookies and other site data, their caches and their visit history. Their bookmarks,
//! saved entries, settings and open tabs stay.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use browser_core::Profile;
use gpui::App;

/// What Chromium keeps for a site, under a profile's engine folder: cookies, storage, caches.
/// HSTS (`Network/TransportSecurity`) stays, as it protects later visits.
const SITE_DATA: &[&str] = &[
    "Cookies",
    "Cookies-journal",
    "Network/Cookies",
    "Network/Cookies-journal",
    "Network/Trust Tokens",
    "Network/Trust Tokens-journal",
    "Network/Reporting and NEL",
    "Network/Reporting and NEL-journal",
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "Local Storage",
    "Session Storage",
    "IndexedDB",
    "Service Worker",
    "Shared Dictionary",
    "SharedStorage",
    "WebStorage",
    "blob_storage",
    "File System",
    "databases",
    "shared_proto_db",
    "Visited Links",
];

/// Clears the profiles whose preference asks for it. Called after Chromium shut down, so
/// nothing holds the files.
pub(super) fn clear(cx: &App) {
    let state = cx.global::<super::Profiles>();
    let engine = state.root.join("chromium");
    for identity in state.directory.profiles() {
        let id = identity.id;
        let data = super::profile_folder(id, cx);
        let asks = Profile::load(&data.join("browser.json"))
            .ok()
            .flatten()
            .is_some_and(|profile| profile.preferences.clear_on_exit);
        if !asks {
            continue;
        }
        let folder = if id == 0 {
            engine.clone()
        } else {
            engine.join(format!("profile-{id}"))
        };
        for path in site_data(&folder) {
            if let Err(error) = remove(&path) {
                eprintln!("Sid: could not delete {}: {error}", path.display());
            }
        }
        if let Err(error) = remove(&data.join("history.jsonl")) {
            eprintln!("Sid: could not delete the history of profile {id}: {error}");
        }
        for name in [
            crate::history_index::FILE_NAME,
            "history-text.sqlite3-journal",
        ] {
            if let Err(error) = remove(&data.join(name)) {
                eprintln!("Sid: could not delete the page text index of profile {id}: {error}");
            }
        }
    }
}

/// The site data of an engine folder and of its containers.
fn site_data(folder: &Path) -> Vec<PathBuf> {
    let mut folders = vec![folder.to_path_buf()];
    if let Ok(containers) = fs::read_dir(folder.join("containers")) {
        folders.extend(
            containers
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.path()),
        );
    }
    folders
        .iter()
        .flat_map(|folder| SITE_DATA.iter().map(|name| folder.join(name)))
        .filter(|path| path.symlink_metadata().is_ok())
        .collect()
}

fn remove(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_data_is_found_in_the_profile_and_its_containers() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path();
        for path in [
            "Network/Cookies",
            "Network/TransportSecurity",
            "Cache/data_0",
            "Preferences",
            "containers/work/Local Storage/leveldb",
            "profile-2/Cookies",
        ] {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "x").unwrap();
        }
        let mut found: Vec<_> = site_data(folder)
            .into_iter()
            .map(|path| path.strip_prefix(folder).unwrap().to_path_buf())
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                PathBuf::from("Cache"),
                PathBuf::from("Network/Cookies"),
                PathBuf::from("containers/work/Local Storage"),
            ]
        );
        for path in site_data(folder) {
            remove(&path).unwrap();
        }
        assert!(folder.join("Network/TransportSecurity").exists());
        assert!(folder.join("Preferences").exists());
        assert!(folder.join("profile-2/Cookies").exists());
        assert!(!folder.join("Cache").exists());
    }
}
