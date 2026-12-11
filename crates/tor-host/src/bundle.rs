//! Unpacking a checked Tor Expert Bundle into a folder of Sid's own.
//!
//! The archive is data from the network that has passed its check, and is still unpacked as if it
//! had not: only files and folders are made, never a link, never outside the folder, never more than
//! a bundle holds.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use flate2::read::GzDecoder;
use tar::{Archive, EntryType};

/// The most files a bundle holds.
const MAX_ENTRIES: usize = 2_000;
/// The most bytes it unpacks to.
const MAX_TOTAL: u64 = 400 * 1024 * 1024;

/// What an installed bundle has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// The program.
    pub tor: PathBuf,
    pub geoip: Option<PathBuf>,
    pub geoip6: Option<PathBuf>,
}

fn program_name() -> &'static str {
    if cfg!(windows) { "tor.exe" } else { "tor" }
}

/// What a folder holds, when an unpacked bundle was put there: its program, and the geoip files.
pub fn installed_in(folder: &Path) -> Option<Installed> {
    let tor = folder.join("tor").join(program_name());
    tor.is_file().then(|| Installed {
        tor,
        geoip: Some(folder.join("data").join("geoip")).filter(|path| path.is_file()),
        geoip6: Some(folder.join("data").join("geoip6")).filter(|path| path.is_file()),
    })
}

/// Unpacks a bundle into `folder`, which it makes and fills whole or not at all.
pub fn install(bundle: &[u8], folder: &Path) -> io::Result<Installed> {
    let parent = folder
        .parent()
        .ok_or_else(|| io::Error::other("the folder has no parent"))?;
    fs::create_dir_all(parent)?;
    let working = parent.join(format!(
        ".installing-{}",
        folder
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("tor")
    ));
    if working.exists() {
        fs::remove_dir_all(&working)?;
    }
    fs::create_dir_all(&working)?;
    let result = unpack(bundle, &working).and_then(|()| {
        let installed = installed_in(&working)
            .ok_or_else(|| io::Error::other("the bundle holds no tor program"))?;
        // On a Mac the program would not run as it comes (see `codesign`).
        crate::codesign::prepare(&installed.tor)?;
        Ok(installed)
    });
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&working);
        return Err(error);
    }
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    fs::rename(&working, folder)?;
    installed_in(folder).ok_or_else(|| io::Error::other("the bundle holds no tor program"))
}

fn unpack(bundle: &[u8], into: &Path) -> io::Result<()> {
    let mut archive = Archive::new(GzDecoder::new(bundle));
    let (mut count, mut total) = (0usize, 0u64);
    for entry in archive.entries()? {
        let mut entry = entry?;
        count += 1;
        total = total.saturating_add(entry.header().size().unwrap_or(0));
        if count > MAX_ENTRIES || total > MAX_TOTAL {
            return Err(io::Error::other("the bundle is larger than a bundle is"));
        }
        match entry.header().entry_type() {
            EntryType::Regular | EntryType::Directory => {}
            // Links, devices and the rest are not part of what Tor needs.
            _ => continue,
        }
        // `unpack_in` refuses a path that leaves the folder (`..`, absolute).
        if !entry.unpack_in(into)? {
            return Err(io::Error::other(
                "the bundle names a file outside its folder",
            ));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let program = into.join("tor").join(program_name());
        if program.is_file() {
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};

    use super::*;

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (path, content) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            // `append_data` would refuse an unsafe path: write the name in by hand.
            let mut named = header.clone();
            named.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
            named.set_cksum();
            builder.append(&named, *content).unwrap();
        }
        let tarball = builder.into_inner().unwrap();
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(&tarball).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn a_bundle_is_unpacked_whole_with_its_program_ready_to_run() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("16.0.3");
        let bundle = archive(&[
            (&format!("tor/{}", program_name()), b"#!/bin/sh\n"),
            ("tor/libevent.so", b"lib"),
            ("data/geoip", b"geo"),
            ("data/geoip6", b"geo6"),
        ]);
        let installed = install(&bundle, &target).unwrap();
        assert_eq!(installed.tor, target.join("tor").join(program_name()));
        assert_eq!(installed.geoip, Some(target.join("data/geoip")));
        assert_eq!(installed.geoip6, Some(target.join("data/geoip6")));
        assert_eq!(fs::read(target.join("tor/libevent.so")).unwrap(), b"lib");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&installed.tor).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
        }
        // No half-made copy is left beside it.
        assert!(!folder.path().join(".installing-16.0.3").exists());
        // Installing again replaces it.
        install(&bundle, &target).unwrap();
        assert!(installed_in(&target).is_some());
    }

    #[test]
    fn a_path_that_leaves_the_folder_leaves_nothing_behind() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("v");
        let bundle = archive(&[
            (&format!("tor/{}", program_name()), b"x"),
            ("../escaped.txt", b"gotcha"),
        ]);
        assert!(install(&bundle, &target).is_err());
        assert!(!target.exists());
        assert!(!folder.path().join("escaped.txt").exists());
        assert!(!folder.path().join(".installing-v").exists());
    }

    #[test]
    fn a_bundle_with_no_program_or_that_is_not_an_archive_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("v");
        assert!(install(&archive(&[("data/geoip", b"x")]), &target).is_err());
        assert!(install(b"not gzip at all", &target).is_err());
        assert!(!target.exists());
    }
}
