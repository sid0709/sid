//! Making the bundle's program runnable on a Mac.
//!
//! A Mac with Apple silicon ends a program at once when its code does not match its signature, or
//! when it carries none ("Killed: 9", exit status 137). The `tor` of the Tor Project's macOS Expert
//! Bundle carries the ad-hoc signature its linker wrote and was changed after that, so it never
//! runs as it comes: Sid would find no Tor that runs, and offer the download again and again.
//!
//! Sid signs such a file again, ad hoc, with the system's own `codesign`. It does so only for the
//! files of a bundle whose download passed `release::check`, so the bytes are the ones the Tor
//! Project signed; an ad-hoc signature records the hashes of those bytes and vouches for nobody.
//! Elsewhere nothing is done.

use std::{io, path::Path};

/// Signs again the program and the libraries beside it whose signature this Mac would refuse.
/// Says whether any file was signed.
pub fn prepare(program: &Path) -> io::Result<bool> {
    #[cfg(target_os = "macos")]
    {
        mac::prepare(program)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = program;
        Ok(false)
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::{
        fs, io,
        path::{Path, PathBuf},
        process::{Command, Stdio},
    };

    /// The system's own tool, named whole so that nothing on `PATH` stands in for it.
    const CODESIGN: &str = "/usr/bin/codesign";

    pub(super) fn prepare(program: &Path) -> io::Result<bool> {
        let mut signed = false;
        // The libraries first: the program loads them.
        for file in libraries(program).into_iter().chain([program.to_owned()]) {
            if is_program(&file) && !verifies(&file) {
                sign(&file)?;
                signed = true;
            }
        }
        Ok(signed)
    }

    /// Whether the file is a Mac program or library (`codesign` would sign any file, in its
    /// extended attributes, and the system checks those of no other kind before it runs them).
    fn is_program(file: &Path) -> bool {
        let mut magic = [0u8; 4];
        fs::File::open(file)
            .and_then(|mut opened| io::Read::read_exact(&mut opened, &mut magic))
            .is_ok_and(|()| {
                matches!(
                    magic,
                    // 64-bit and 32-bit, as written on a little-endian Mac; universal, 32 and 64.
                    [0xcf, 0xfa, 0xed, 0xfe]
                        | [0xce, 0xfa, 0xed, 0xfe]
                        | [0xca, 0xfe, 0xba, 0xbe]
                        | [0xca, 0xfe, 0xba, 0xbf]
                )
            })
    }

    /// The libraries in the program's folder.
    fn libraries(program: &Path) -> Vec<PathBuf> {
        let Some(folder) = program.parent() else {
            return Vec::new();
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "dylib")
            })
            .collect();
        found.sort();
        found
    }

    /// Whether the file's signature matches its code.
    pub(super) fn verifies(file: &Path) -> bool {
        Command::new(CODESIGN)
            .arg("--verify")
            .arg(file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    /// Signs the file ad hoc. The signed copy is a new file put in the old one's place: the
    /// system may remember that it refused the old one.
    fn sign(file: &Path) -> io::Result<()> {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| io::Error::other("the file has no name"))?;
        let fresh = file.with_file_name(format!(".{name}.signing"));
        let _ = fs::remove_file(&fresh);
        fs::copy(file, &fresh)?;
        let output = Command::new(CODESIGN)
            .args(["--force", "--sign", "-"])
            .arg(&fresh)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output();
        let signed = match output {
            Ok(output) if output.status.success() => Ok(()),
            Ok(output) => Err(io::Error::other(format!(
                "codesign refused {name}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))),
            Err(error) => Err(error),
        };
        if let Err(error) = signed {
            let _ = fs::remove_file(&fresh);
            return Err(error);
        }
        fs::rename(&fresh, file)
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::{fs, process::Command};

    use super::*;

    /// A copy of this test program without its signature, as a bundle's program.
    fn unsigned_program(folder: &Path) -> std::path::PathBuf {
        let program = folder.join("tor");
        fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        let removed = Command::new("/usr/bin/codesign")
            .arg("--remove-signature")
            .arg(&program)
            .status()
            .unwrap();
        assert!(removed.success());
        program
    }

    #[test]
    fn a_program_this_mac_would_refuse_is_signed_again_and_then_runs() {
        let folder = tempfile::tempdir().unwrap();
        let program = unsigned_program(folder.path());
        assert!(!mac::verifies(&program));
        assert!(prepare(&program).unwrap());
        assert!(mac::verifies(&program));
        // It runs: the copy of a test program lists its tests.
        let listed = Command::new(&program).arg("--list").output().unwrap();
        assert!(listed.status.success(), "{listed:?}");
        // Nothing is left beside it, and a program that verifies is left as it is.
        assert!(!folder.path().join(".tor.signing").exists());
        assert!(!prepare(&program).unwrap());
    }

    #[test]
    fn a_library_beside_the_program_is_signed_too() {
        let folder = tempfile::tempdir().unwrap();
        let program = unsigned_program(folder.path());
        let library = folder.path().join("libevent-2.1.7.dylib");
        fs::copy(&program, &library).unwrap();
        assert!(prepare(&program).unwrap());
        assert!(mac::verifies(&library));
        assert!(mac::verifies(&program));
    }

    #[test]
    fn a_file_that_is_no_program_is_left_as_it_was() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("tor");
        fs::write(&program, b"#!/bin/sh\n").unwrap();
        assert!(!prepare(&program).unwrap());
        assert_eq!(fs::read(&program).unwrap(), b"#!/bin/sh\n");
        assert!(!mac::verifies(&program));
        assert!(!folder.path().join(".tor.signing").exists());
        // A folder with no program in it is no error either.
        assert!(!prepare(&folder.path().join("missing")).unwrap());
    }
}
