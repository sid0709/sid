//! The copies of Tor that are Sid's own: the one built into the app (`packaging/macos/bundle.py`)
//! and those the person let Sid download into its data folder.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use tor_host::{bundle, codesign, release};

use super::BUNDLES_FOLDER;

/// The folder of the Tor built into Sid's app: `SID.app/Contents/Resources/tor`. None when Sid
/// runs from no app, or from one built without Tor.
pub(super) fn built_in_folder() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let contents = program.parent()?.parent()?;
    let folder = contents.join("Resources").join(BUNDLES_FOLDER);
    folder.is_dir().then_some(folder)
}

/// The programs of the copies Sid installed and the one built into it, the newest first; of two
/// of the same version, the one built in, which was signed with the app.
pub(super) fn own_copies(root: &Path) -> Vec<PathBuf> {
    let folders = [built_in_folder(), Some(root.join(BUNDLES_FOLDER))];
    let mut versions: Vec<(Vec<u32>, PathBuf)> = folders
        .iter()
        .flatten()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flat_map(|entries| entries.flatten())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((release::parse_version(&name)?, entry.path()))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    versions
        .into_iter()
        .filter_map(|(_, folder)| bundle::installed_in(&folder))
        .map(|installed| installed.tor)
        .collect()
}

/// Sid's own copies, each made runnable on this computer the first time a run of Sid sees it: on a
/// Mac the bundle's `tor` does not run as it comes (`tor_host::codesign`), and copies installed by
/// an earlier Sid were never signed again.
pub(super) fn runnable_copies(root: &Path) -> Vec<PathBuf> {
    static PREPARED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    let copies = own_copies(root);
    let built_in = built_in_folder();
    let mut prepared = PREPARED.lock().unwrap_or_else(|error| error.into_inner());
    for program in &copies {
        // The app's own copy was signed with the app, and nothing in the app is written to.
        if prepared.contains(program)
            || built_in
                .as_ref()
                .is_some_and(|folder| program.starts_with(folder))
        {
            continue;
        }
        prepared.push(program.clone());
        if let Err(error) = codesign::prepare(program) {
            eprintln!(
                "Sid: Tor at {} could not be made to run: {error}",
                program.display()
            );
        }
    }
    copies
}
