//! Where the Pythons of a Mac are. `/usr/bin/python3` is not one: it stands in for the one in Apple's
//! developer tools, and opens a window to install those when they are missing. So the tools are looked
//! into themselves, and that name, or a link to it, is never started.

use std::path::{Path, PathBuf};

/// Under the folder of Apple's developer tools.
const IN_TOOLS: &str = "Library/Frameworks/Python3.framework/Versions/3.*/bin/python3.*";

/// Homebrew's, python.org's, MacPorts' and what a package manager for the whole Mac installs.
const ON_THE_MAC: [&str; 10] = [
    "/opt/homebrew/opt/python@3.*/bin/python3.*",
    "/opt/homebrew/bin/python3.*",
    "/opt/homebrew/Caskroom/mini*/base/bin/python3.*",
    "/usr/local/opt/python@3.*/bin/python3.*",
    "/usr/local/bin/python3.*",
    "/Library/Frameworks/Python.framework/Versions/3.*/bin/python3.*",
    "/opt/local/Library/Frameworks/Python.framework/Versions/3.*/bin/python3.*",
    "/opt/miniconda3/bin/python3.*",
    "/opt/miniforge3/bin/python3.*",
    "/opt/anaconda3/bin/python3.*",
];

/// Those a person installs for themselves. A project's own environment is not among them: it is that
/// project's.
const IN_THE_HOME: [&str; 9] = [
    "miniconda3/bin/python3.*",
    "miniforge3/bin/python3.*",
    "mambaforge/bin/python3.*",
    "anaconda3/bin/python3.*",
    "opt/*conda3/bin/python3.*",
    ".pyenv/versions/3.*/bin/python3.*",
    ".local/share/uv/python/cpython-3.*/bin/python3.*",
    ".local/share/mise/installs/python/3.*/bin/python3.*",
    ".asdf/installs/python/3.*/bin/python3.*",
];

/// Every Python there is, each once and by its own name, with the links to it followed.
pub(super) fn pythons(tools: &[PathBuf], home: Option<&Path>) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in tools {
        found.extend(matching(folder, IN_TOOLS));
    }
    for place in ON_THE_MAC {
        found.extend(matching(Path::new("/"), place.trim_start_matches('/')));
    }
    if let Some(home) = home {
        for place in IN_THE_HOME {
            found.extend(matching(home, place));
        }
    }
    let mut all: Vec<PathBuf> = Vec::new();
    for path in found.into_iter().filter(|path| is_python(path)) {
        let Ok(path) = path.canonicalize() else {
            continue;
        };
        if path.is_file() && !path.starts_with("/usr/bin") && !all.contains(&path) {
            all.push(path);
        }
    }
    all
}

/// Whether the name is a Python's and not that of a tool beside it, such as `python3.12-config`.
fn is_python(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str()?.strip_prefix("python3."))
        .is_some_and(|minor| !minor.is_empty() && minor.bytes().all(|sign| sign.is_ascii_digit()))
}

/// The paths under `folder` that fit `pattern`, in which a `*` in a name stands for any part of it.
fn matching(folder: &Path, pattern: &str) -> Vec<PathBuf> {
    let (name, rest) = pattern.split_once('/').unwrap_or((pattern, ""));
    let here: Vec<PathBuf> = if name.contains('*') {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let mut fit: Vec<PathBuf> = entries
            .filter(|entry| fits(&entry.file_name().to_string_lossy(), name))
            .map(|entry| entry.path())
            .collect();
        fit.sort();
        fit
    } else {
        Some(folder.join(name))
            .filter(|path| path.exists())
            .into_iter()
            .collect()
    };
    if rest.is_empty() {
        return here;
    }
    here.iter().flat_map(|path| matching(path, rest)).collect()
}

/// Whether a name fits a pattern with one `*` in it.
fn fits(name: &str, pattern: &str) -> bool {
    pattern.split_once('*').is_some_and(|(before, after)| {
        name.len() >= before.len() + after.len()
            && name.starts_with(before)
            && name.ends_with(after)
    })
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::symlink};

    use super::*;

    /// A folder with files at these places.
    fn with(files: &[&str]) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        (folder, root)
    }

    #[test]
    fn the_pythons_are_found_each_once_and_no_tool_beside_them() {
        let framework = "Library/Frameworks/Python3.framework/Versions";
        let (_folder, root) = with(&[
            &format!("tools/{framework}/3.9/bin/python3.9"),
            &format!("tools/{framework}/3.9/bin/python3.9-config"),
            &format!("tools/{framework}/3.9/bin/pip3.9"),
            "home/.pyenv/versions/3.12.4/bin/python3.12",
            "home/.pyenv/versions/2.7.18/bin/python2.7",
            "home/miniconda3/bin/python3.11",
            "home/opt/miniconda3/bin/python3.10",
            "home/projects/one/.venv/bin/python3.13",
        ]);
        let versions = root.join("tools").join(framework);
        symlink(versions.join("3.9"), versions.join("3.x")).unwrap();
        symlink(
            root.join("home/miniconda3/bin/python3.11"),
            root.join("home/miniconda3/bin/python3.1"),
        )
        .unwrap();
        let tools = [root.join("tools"), root.join("no tools")];
        let found = pythons(&tools, Some(&root.join("home")));
        let ours: Vec<_> = found
            .iter()
            .filter_map(|path| path.strip_prefix(&root).ok()?.to_str())
            .collect();
        assert_eq!(
            ours,
            [
                "tools/Library/Frameworks/Python3.framework/Versions/3.9/bin/python3.9",
                "home/miniconda3/bin/python3.11",
                "home/opt/miniconda3/bin/python3.10",
                "home/.pyenv/versions/3.12.4/bin/python3.12",
            ]
        );
        assert_eq!(
            found.len(),
            pythons(&[], None).len() + ours.len(),
            "and those of this Mac"
        );
    }

    /// Only the folders that fit are looked into, in the order of their names.
    #[test]
    fn a_star_leads_into_the_folders_that_fit() {
        let (_folder, root) = with(&[
            "versions/3.9/bin/python3",
            "versions/2.7/bin/python3",
            "versions/3.12/bin/python3",
            "versions/3.10/lib/python3",
        ]);
        let found = matching(&root, "versions/3.*/bin/python3");
        let fit = ["versions/3.12/bin/python3", "versions/3.9/bin/python3"];
        assert_eq!(found, fit.map(|path| root.join(path)));
        assert!(matching(&root, "none/3.*/bin/python3").is_empty());
    }

    #[test]
    fn the_name_that_opens_a_window_is_never_taken_for_a_python() {
        let (_folder, root) = with(&["home/miniconda3/bin/x"]);
        symlink(
            "/usr/bin/python3",
            root.join("home/miniconda3/bin/python3.9"),
        )
        .unwrap();
        let found = pythons(&[], Some(&root.join("home")));
        assert!(
            found
                .iter()
                .all(|path| !path.starts_with("/usr/bin") && !path.starts_with(&root)),
            "{found:?}"
        );
    }

    #[test]
    fn a_star_stands_for_any_part_of_a_name() {
        assert!(fits("python3.12", "python3.*") && fits("miniconda3", "*conda3"));
        assert!(fits("cpython-3.12.1-macos", "cpython-3.*") && fits("3.", "3.*"));
        assert!(!fits("python2.7", "python3.*") && !fits("ab", "ab*b") && !fits("a", "b"));
        assert!(!fits("miniconda2", "mini*3"));
    }
}
