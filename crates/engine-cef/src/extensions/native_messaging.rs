//! Native messaging: the way an extension talks to a program on the computer, as a password
//! manager's extension talks to its desktop app. Chromium finds the programs by manifests in a
//! `NativeMessagingHosts` folder, in its own profile folder or in the system's for Chromium. The
//! desktop apps put theirs where Chrome, Edge and Brave look, so Sid copies those manifests into
//! its own folder as it starts. A manifest names the extensions allowed to use its program
//! (`allowed_origins`), so a Web Store extension of Sid reaches the same program it reaches in
//! Chrome, and no other extension does.
//!
//! A desktop app that checks which browser asks (1Password does) may still refuse an unsigned
//! Sid.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

/// The folder of mirrored names: what Sid copied, so that a copy whose source is gone can go too,
/// and a manifest the person put there himself is never touched.
const LEDGER: &str = ".sid-mirrored";

/// The folders other Chromium browsers keep their native messaging manifests in on a Mac.
pub(crate) fn sources(home: &Path) -> Vec<PathBuf> {
    let support = home.join("Library/Application Support");
    [
        support.join("Google/Chrome"),
        support.join("Chromium"),
        support.join("Microsoft Edge"),
        support.join("BraveSoftware/Brave-Browser"),
        support.join("Vivaldi"),
    ]
    .into_iter()
    .map(|browser| browser.join("NativeMessagingHosts"))
    .chain(
        [
            "/Library/Google/Chrome/NativeMessagingHosts",
            "/Library/Application Support/Google/Chrome/NativeMessagingHosts",
            "/Library/Microsoft/Edge/NativeMessagingHosts",
            "/Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts",
        ]
        .into_iter()
        .map(PathBuf::from),
    )
    .collect()
}

/// Whether `text` is a native messaging host manifest for the host named `name`: it names the
/// program by an absolute path that is there, speaks over stdio, and says which extensions may
/// use it.
pub(crate) fn valid_manifest(name: &str, text: &str) -> bool {
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(text) else {
        return false;
    };
    let origins = manifest
        .get("allowed_origins")
        .and_then(serde_json::Value::as_array);
    manifest.get("name").and_then(|value| value.as_str()) == Some(name)
        && manifest.get("type").and_then(|value| value.as_str()) == Some("stdio")
        && manifest
            .get("path")
            .and_then(|value| value.as_str())
            .is_some_and(|path| Path::new(path).is_absolute() && Path::new(path).is_file())
        && origins.is_some_and(|origins| {
            !origins.is_empty()
                && origins.iter().all(|origin| {
                    origin
                        .as_str()
                        .is_some_and(|origin| origin.starts_with("chrome-extension://"))
                })
        })
}

/// A host's name is what its manifest file is called: letters, digits, dots, underscores.
fn host_name(file: &Path) -> Option<&str> {
    let name = file.file_name()?.to_str()?.strip_suffix(".json")?;
    (!name.is_empty()
        && name.len() <= 128
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_')
        }))
    .then_some(name)
}

/// Copies the valid manifests of `sources` into `target`, and takes out the copies of earlier
/// times whose source is gone. A manifest in `target` that Sid did not copy stays as it is, and
/// the first source that has a name wins. Returns the names now in `target` that Sid copied.
pub(crate) fn mirror(sources: &[PathBuf], target: &Path) -> io::Result<Vec<String>> {
    fs::create_dir_all(target)?;
    let ledger_path = target.join(LEDGER);
    let before: BTreeSet<String> = fs::read_to_string(&ledger_path)
        .ok()
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default();
    let mut copied = BTreeSet::new();
    for source in sources {
        let Ok(entries) = fs::read_dir(source) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        files.sort();
        for file in files {
            let Some(name) = host_name(&file) else {
                continue;
            };
            if copied.contains(name) {
                continue;
            }
            let destination = target.join(format!("{name}.json"));
            // The person's own manifest, or another program's, is not Sid's to replace.
            if destination.exists() && !before.contains(name) {
                continue;
            }
            let Some(text) = fs::read_to_string(&file)
                .ok()
                .filter(|text| text.len() < 64 * 1024 && valid_manifest(name, text))
            else {
                continue;
            };
            if fs::write(&destination, text).is_ok() {
                copied.insert(name.to_owned());
            }
        }
    }
    for gone in before.difference(&copied) {
        let _ = fs::remove_file(target.join(format!("{gone}.json")));
    }
    let names: Vec<String> = copied.into_iter().collect();
    fs::write(&ledger_path, names.join("\n"))?;
    Ok(names)
}

/// Mirrors what other browsers' desktop-app integrations installed into the profile folder
/// `root`, as Sid starts. Nothing here is worth stopping Sid for.
pub(crate) fn mirror_for(root: &Path) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let Some(home) = dirs::home_dir() else {
        return;
    };
    if let Err(error) = mirror(&sources(&home), &root.join("NativeMessagingHosts")) {
        eprintln!("Sid: could not mirror the native messaging hosts: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(name: &str, program: &Path, origin: &str) -> String {
        format!(
            r#"{{"name":"{name}","description":"x","path":"{}","type":"stdio","allowed_origins":["{origin}"]}}"#,
            program.display()
        )
    }

    /// A made-up program and a folder with its manifests.
    fn setup() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("proxy");
        fs::write(&program, "#!/bin/sh\n").unwrap();
        (dir, program)
    }

    const ORIGIN: &str = "chrome-extension://nngceckbapebfimnlniiiahkandclblb/";

    #[test]
    fn a_manifest_needs_a_program_that_is_there_and_extensions_it_allows() {
        let (_dir, program) = setup();
        assert!(valid_manifest(
            "com.8bit.bitwarden",
            &manifest("com.8bit.bitwarden", &program, ORIGIN)
        ));
        // Another name than the file's.
        assert!(!valid_manifest(
            "com.other",
            &manifest("com.8bit.bitwarden", &program, ORIGIN)
        ));
        // A program that is not there, or not an absolute path.
        assert!(!valid_manifest(
            "a",
            &manifest("a", Path::new("/nonexistent/proxy"), ORIGIN)
        ));
        assert!(!valid_manifest(
            "a",
            &manifest("a", Path::new("proxy"), ORIGIN)
        ));
        // An origin that is not an extension's, no origins, a broken file.
        assert!(!valid_manifest(
            "a",
            &manifest("a", &program, "https://example.org/")
        ));
        assert!(!valid_manifest(
            "a",
            r#"{"name":"a","path":"/bin/sh","type":"stdio","allowed_origins":[]}"#
        ));
        assert!(!valid_manifest("a", "not json"));
    }

    #[test]
    fn manifests_are_copied_and_the_copies_of_vanished_ones_go() {
        let (dir, program) = setup();
        let chrome = dir.path().join("chrome");
        let edge = dir.path().join("edge");
        let sid = dir.path().join("sid/NativeMessagingHosts");
        fs::create_dir_all(&chrome).unwrap();
        fs::create_dir_all(&edge).unwrap();
        fs::write(
            chrome.join("com.8bit.bitwarden.json"),
            manifest("com.8bit.bitwarden", &program, ORIGIN),
        )
        .unwrap();
        fs::write(chrome.join("com.broken.json"), "nope").unwrap();
        fs::write(
            chrome.join("Not A Name.json"),
            manifest("Not A Name", &program, ORIGIN),
        )
        .unwrap();
        fs::write(
            edge.join("com.8bit.bitwarden.json"),
            manifest("com.8bit.bitwarden", &program, "chrome-extension://other/"),
        )
        .unwrap();
        fs::write(
            edge.join("com.edge.only.json"),
            manifest("com.edge.only", &program, ORIGIN),
        )
        .unwrap();

        let names = mirror(&[chrome.clone(), edge.clone()], &sid).unwrap();
        assert_eq!(names, ["com.8bit.bitwarden", "com.edge.only"]);
        // The first source that has a name wins.
        let text = fs::read_to_string(sid.join("com.8bit.bitwarden.json")).unwrap();
        assert!(text.contains("nngceckbapebfimnlniiiahkandclblb"));
        assert!(!sid.join("com.broken.json").exists());

        // The Edge-only host goes when Edge's manifest does.
        fs::remove_file(edge.join("com.edge.only.json")).unwrap();
        let names = mirror(&[chrome, edge], &sid).unwrap();
        assert_eq!(names, ["com.8bit.bitwarden"]);
        assert!(!sid.join("com.edge.only.json").exists());
    }

    #[test]
    fn a_manifest_sid_did_not_copy_is_left_alone() {
        let (dir, program) = setup();
        let chrome = dir.path().join("chrome");
        let sid = dir.path().join("sid/NativeMessagingHosts");
        fs::create_dir_all(&chrome).unwrap();
        fs::create_dir_all(&sid).unwrap();
        fs::write(
            chrome.join("com.mine.json"),
            manifest("com.mine", &program, ORIGIN),
        )
        .unwrap();
        fs::write(sid.join("com.mine.json"), "the person's own").unwrap();
        let names = mirror(&[chrome], &sid).unwrap();
        assert!(names.is_empty());
        assert_eq!(
            fs::read_to_string(sid.join("com.mine.json")).unwrap(),
            "the person's own"
        );
        // And what is not Sid's is not removed when nothing is mirrored.
        let names = mirror(&[], &sid).unwrap();
        assert!(names.is_empty());
        assert!(sid.join("com.mine.json").exists());
    }

    #[test]
    fn the_sources_are_the_browsers_a_desktop_app_installs_for() {
        let sources = sources(Path::new("/Users/me"));
        assert!(sources.contains(&PathBuf::from(
            "/Users/me/Library/Application Support/Google/Chrome/NativeMessagingHosts"
        )));
        assert!(sources.contains(&PathBuf::from(
            "/Library/Google/Chrome/NativeMessagingHosts"
        )));
    }
}
