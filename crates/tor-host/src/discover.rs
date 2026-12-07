//! Finding a `tor` already on this computer: Sid's own copy (installed from the official bundle),
//! then the places systems keep one (Homebrew, a package, Tor Browser's folder).

use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// A `tor` that runs, and its version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub version: (u32, u32, u32),
}

/// The oldest Tor Sid starts: it must know the control commands and settings used here.
pub const OLDEST: (u32, u32, u32) = (0, 4, 5);

/// The version in `tor --version`'s first line: `Tor version 0.4.8.12.`
pub fn parse_version(output: &str) -> Option<(u32, u32, u32)> {
    let line = output
        .lines()
        .find(|line| line.starts_with("Tor version "))?;
    let text = line.trim_start_matches("Tor version ");
    let mut numbers = text
        .split(|character: char| !character.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u32>().ok());
    Some((numbers.next()??, numbers.next()??, numbers.next()??))
}

/// Where a `tor` may be, after the folders of Sid's own copies: the folders of `PATH`, then the
/// places each system keeps one.
pub fn candidates(own: &[PathBuf]) -> Vec<PathBuf> {
    let name = if cfg!(windows) { "tor.exe" } else { "tor" };
    let mut found: Vec<PathBuf> = own.to_vec();
    if let Some(path) = env::var_os("PATH") {
        found.extend(env::split_paths(&path).map(|folder| folder.join(name)));
    }
    if cfg!(target_os = "macos") {
        found.extend(
            [
                "/opt/homebrew/bin/tor",
                "/usr/local/bin/tor",
                "/opt/local/bin/tor",
            ]
            .map(PathBuf::from),
        );
    } else if cfg!(target_os = "linux") {
        found.extend(["/usr/bin/tor", "/usr/sbin/tor", "/usr/local/bin/tor"].map(PathBuf::from));
    } else if cfg!(windows) {
        for variable in ["ProgramFiles", "LOCALAPPDATA", "USERPROFILE"] {
            if let Some(base) = env::var_os(variable) {
                let base = PathBuf::from(base);
                found.push(base.join(r"Tor Browser\Browser\TorBrowser\Tor\tor.exe"));
                found.push(base.join(r"Desktop\Tor Browser\Browser\TorBrowser\Tor\tor.exe"));
                found.push(base.join(r"tor\tor.exe"));
            }
        }
    }
    let mut seen = Vec::new();
    found.retain(|path| {
        let fresh = !seen.contains(path);
        seen.push(path.clone());
        fresh
    });
    found
}

/// Asks a program for its version. None when it is not a Tor that runs.
pub fn version_of(path: &Path) -> Option<(u32, u32, u32)> {
    if !path.is_file() {
        return None;
    }
    let output = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_version(&String::from_utf8_lossy(&output.stdout))
}

/// The first of `candidates` that runs and is new enough.
pub fn find(own: &[PathBuf]) -> Option<Found> {
    candidates(own).into_iter().find_map(|path| {
        let version = version_of(&path)?;
        (version >= OLDEST).then_some(Found { path, version })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_read_from_the_first_line() {
        assert_eq!(
            parse_version(
                "Tor version 0.4.8.12.\nTor is running on Darwin with Libevent 2.1.12-stable.\n"
            ),
            Some((0, 4, 8))
        );
        assert_eq!(
            parse_version("Tor version 0.4.9.17 (git-abc123).\n"),
            Some((0, 4, 9))
        );
        assert_eq!(parse_version("tor: command not found"), None);
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("Tor version unknown"), None);
    }

    #[test]
    fn sids_own_copies_come_first_and_nothing_is_listed_twice() {
        let own = [PathBuf::from("/data/tor/16.0.3/tor/tor")];
        let list = candidates(&own);
        assert_eq!(list[0], own[0]);
        let mut sorted = list.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), list.len());
    }

    #[test]
    fn a_missing_program_is_not_a_tor() {
        assert_eq!(version_of(Path::new("/nonexistent/tor")), None);
        assert!(OLDEST < (0, 4, 8));
    }
}
