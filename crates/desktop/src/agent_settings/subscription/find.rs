//! Finding the plan's program. An app opened from the Dock or Finder is not given the `PATH` of
//! a terminal, so besides that one the places programs like it are put in are looked in, and last
//! the person's login shell is asked.

use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use super::Subscription;
#[cfg(unix)]
use super::process::{self, Call};

/// Where each was found, so that the next call does not look again.
static FOUND: Mutex<Vec<(Subscription, PathBuf)>> = Mutex::new(Vec::new());

/// The program of `subscription`, as `SID_CLAUDE_PATH` or `SID_CODEX_PATH` names it, else found
/// in the usual places.
pub(super) fn find(subscription: Subscription) -> Option<PathBuf> {
    {
        let found = FOUND.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((_, path)) = found.iter().find(|(kept, _)| *kept == subscription)
            && is_program(path)
        {
            return Some(path.clone());
        }
    }
    let path = look(subscription)?;
    let mut found = FOUND.lock().unwrap_or_else(|error| error.into_inner());
    found.retain(|(kept, _)| *kept != subscription);
    found.push((subscription, path.clone()));
    Some(path)
}

fn look(subscription: Subscription) -> Option<PathBuf> {
    let variable = format!("SID_{}_PATH", subscription.program().to_uppercase());
    if let Some(named) = env::var_os(variable).map(PathBuf::from)
        && is_program(&named)
    {
        return Some(named);
    }
    let names = names(subscription.program());
    search_dirs()
        .into_iter()
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|path| is_program(path))
        .or_else(|| from_shell(subscription.program()))
}

fn names(program: &str) -> Vec<String> {
    if cfg!(windows) {
        vec![
            format!("{program}.exe"),
            format!("{program}.cmd"),
            program.to_owned(),
        ]
    } else {
        vec![program.to_owned()]
    }
}

/// Whether `path` is a file the person's user can run.
fn is_program(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

/// The folders programs are looked for in: the `PATH` this app has, then the places an installer
/// or a package manager puts a program the person's terminal reaches.
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = dirs::home_dir() {
        for under in [
            ".local/bin",
            ".bun/bin",
            ".claude/local",
            ".npm-global/bin",
            ".volta/bin",
            ".cargo/bin",
            "bin",
            "AppData/Roaming/npm",
        ] {
            dirs.push(home.join(under));
        }
        if let Ok(versions) = fs::read_dir(home.join(".nvm/versions/node")) {
            dirs.extend(versions.flatten().map(|version| version.path().join("bin")));
        }
    }
    if cfg!(unix) {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    }
    let mut seen = Vec::new();
    dirs.retain(|dir| {
        let new = !dir.as_os_str().is_empty() && !seen.contains(dir);
        if new {
            seen.push(dir.clone());
        }
        new
    });
    dirs
}

/// The `PATH` a call of `program` runs with: the program's own folder (a program written for
/// Node finds its Node beside it), then every place it is looked for.
pub(super) fn path_for(program: &Path) -> OsString {
    let mut dirs: Vec<PathBuf> = program
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    dirs.extend(search_dirs());
    env::join_paths(dirs).unwrap_or_else(|_| env::var_os("PATH").unwrap_or_default())
}

/// What the person's login shell says `program` is, for an installer that changed the shell's
/// own startup files only.
#[cfg(unix)]
fn from_shell(program: &str) -> Option<PathBuf> {
    let shell = env::var_os("SHELL")
        .filter(|shell| !shell.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    let done = process::run(Call {
        program: Path::new(&shell),
        args: vec!["-lc".into(), format!("command -v {program}").into()],
        input: Vec::new(),
        folder: &env::temp_dir(),
        unset: &[],
        set: &[],
        answered: None,
        silence: None,
        timeout: std::time::Duration::from_secs(5),
    })
    .ok()?;
    let text = String::from_utf8_lossy(&done.stdout);
    let path = PathBuf::from(
        text.lines()
            .rev()
            .map(str::trim)
            .find(|line| line.starts_with('/'))?,
    );
    is_program(&path).then_some(path)
}

#[cfg(not(unix))]
fn from_shell(_program: &str) -> Option<PathBuf> {
    None
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_a_file_that_can_run_is_a_program() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("claude");
        fs::write(&file, "#!/bin/sh\n").unwrap();
        assert!(!is_program(&file), "no permission to run");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(is_program(&file));
        assert!(!is_program(temp.path()), "a folder is not one");
        assert!(!is_program(&temp.path().join("missing")));
    }

    #[test]
    fn the_places_looked_in_are_listed_once_and_include_the_usual_ones() {
        let dirs = search_dirs();
        assert!(dirs.contains(&PathBuf::from("/usr/local/bin")));
        let mut sorted = dirs.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), dirs.len());
    }

    #[test]
    fn the_programs_own_folder_comes_first_on_the_path_it_runs_with() {
        let path = path_for(Path::new("/some/where/claude"));
        let first = env::split_paths(&path).next().unwrap();
        assert_eq!(first, PathBuf::from("/some/where"));
    }
}
