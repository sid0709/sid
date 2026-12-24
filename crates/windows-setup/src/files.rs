//! What setup does with files: unpack the release zip it carries, put it where Sid lives, leave a small uninstaller
//! beside it, and remove them again. Nothing outside `%LOCALAPPDATA%\Programs` is touched here.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::payload;

/// How far an install is, as a percentage, and what it is doing.
pub(crate) type Report<'a> = &'a dyn Fn(u32, &'static str);

/// The folder the release zip holds, as packaging/build.py names it.
const PACKED: &str = "SID-windows";

/// Where Sid and its uninstaller go, below `%LOCALAPPDATA%\Programs`.
#[derive(Debug, Clone)]
pub(crate) struct Places {
    pub(crate) programs: PathBuf,
}

impl Places {
    /// The app. It replaces this folder itself when it updates.
    pub(crate) fn app(&self) -> PathBuf {
        self.programs.join("Sid")
    }

    /// The uninstaller's own folder, outside the app's, so that an update leaves it.
    pub(crate) fn setup(&self) -> PathBuf {
        self.programs.join("SidSetup")
    }

    fn scratch(&self, what: &str) -> PathBuf {
        self.programs
            .join(format!(".sid-{what}-{}", std::process::id()))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The installed Sid is running, so its files cannot be replaced or removed.
    Running,
    Other(String),
}

fn other(what: &str) -> impl Fn(io::Error) -> Failure + '_ {
    move |error| Failure::Other(format!("Setup could not {what}: {error}"))
}

/// Whether a program of the Sid in `app` is running: Windows lets no one open a running program's file for writing.
fn in_use(app: &Path) -> bool {
    ["SID.exe", "SID.dll"].iter().any(|name| {
        let file = app.join(name);
        file.is_file() && OpenOptions::new().write(true).open(file).is_err()
    })
}

/// Renaming a folder fails this way while something inside it is open.
fn is_held(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32))
}

/// Moves the folder at `app` aside to `aside`, unless Sid is running from it.
fn move_aside(app: &Path, aside: &Path) -> Result<(), Failure> {
    if in_use(app) {
        return Err(Failure::Running);
    }
    fs::rename(app, aside).map_err(|error| {
        if is_held(&error) {
            Failure::Running
        } else {
            other("move the old Sid aside")(error)
        }
    })
}

/// Unpacks a zip with the system's own tar (bsdtar, in Windows 10 and later), as the app's updater does, telling
/// `report` how much of `total` bytes is out.
fn unpack(zip: &Path, into: &Path, total: Option<u64>, report: Report<'_>) -> Result<(), Failure> {
    #[cfg(windows)]
    let mut tar = {
        use std::os::windows::process::CommandExt;
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut tar = Command::new(Path::new(&system).join(r"System32\tar.exe"));
        // Without this a console window would flash up.
        tar.creation_flags(0x0800_0000);
        tar
    };
    #[cfg(not(windows))]
    let mut tar = Command::new("tar");
    let mut unpacking = tar
        .arg("-xf")
        .arg(zip)
        .arg("-C")
        .arg(into)
        .spawn()
        .map_err(other("unpack Sid"))?;
    let status = loop {
        if let Some(status) = unpacking.try_wait().map_err(other("unpack Sid"))? {
            break status;
        }
        if let Some(total) = total {
            let out = bytes(&into.join(PACKED)).min(total);
            report(10 + u32::try_from(out * 85 / total).unwrap_or(0), "Copying the browser");
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    if status.success() {
        Ok(())
    } else {
        Err(Failure::Other(
            "Setup could not unpack Sid. The download may be damaged.".into(),
        ))
    }
}

/// The version of the unpacked app, once it is one.
fn packed_version(folder: &Path) -> Result<String, Failure> {
    let damaged =
        || Failure::Other("Setup does not hold a complete Sid. Download it again.".into());
    if !["SID.exe", "SID.dll"]
        .iter()
        .all(|name| folder.join(name).is_file())
    {
        return Err(damaged());
    }
    let marker = fs::read_to_string(folder.join(".sid-package")).map_err(|_| damaged())?;
    let version = marker.lines().next().unwrap_or_default().trim();
    if version.is_empty() {
        return Err(damaged());
    }
    Ok(version.to_owned())
}

fn put_in_place(
    program: &Path,
    places: &Places,
    staging: &Path,
    report: Report<'_>,
) -> Result<String, Failure> {
    report(0, "Reading Sid");
    let zip = staging.join("sid.zip");
    payload::copy_to(program, &zip).map_err(other("read the Sid it carries"))?;
    report(10, "Copying the browser");
    unpack(&zip, staging, payload::unpacked_size(program), report)?;
    report(95, "Finishing");
    let packed = staging.join(PACKED);
    let version = packed_version(&packed)?;

    let (app, old) = (places.app(), staging.join("old"));
    let replacing = app.exists();
    if replacing {
        move_aside(&app, &old)?;
    }
    if let Err(error) = fs::rename(&packed, &app) {
        if replacing {
            let _ = fs::rename(&old, &app);
        }
        return Err(other("put Sid in its folder")(error));
    }
    fs::create_dir_all(places.setup()).map_err(other("make the uninstaller's folder"))?;
    payload::program_only(program, &places.setup().join("uninstall.exe"))
        .map_err(other("write the uninstaller"))?;
    Ok(version)
}

/// Installs the Sid that `program` carries, over an earlier one if there is one, and returns its version.
pub(crate) fn install(
    program: &Path,
    places: &Places,
    report: Report<'_>,
) -> Result<String, Failure> {
    let staging = places.scratch("setup");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(other("make its working folder"))?;
    let done = put_in_place(program, places, &staging, report);
    let _ = fs::remove_dir_all(&staging);
    done
}

/// Removes the app. The uninstaller's folder stays: it is running from there.
pub(crate) fn remove(places: &Places) -> Result<(), Failure> {
    let app = places.app();
    if !app.exists() {
        return Ok(());
    }
    let aside = places.scratch("removing");
    move_aside(&app, &aside)?;
    fs::remove_dir_all(&aside).map_err(other("remove Sid's files"))
}

/// Removes the person's Sid data (profiles, history, passwords) in `folder`, once they asked for it.
pub(crate) fn delete_data(folder: &Path) -> Result<(), Failure> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(other("delete your Sid data")(error))
        }
        _ => Ok(()),
    }
}

/// The bytes of the files in `folder`.
fn bytes(folder: &Path) -> u64 {
    fs::read_dir(folder).map_or(0, |entries| {
        entries
            .flatten()
            .map(|entry| match entry.metadata() {
                Ok(held) if held.is_dir() => bytes(&entry.path()),
                Ok(held) => held.len(),
                Err(_) => 0,
            })
            .sum()
    })
}

/// What the folder holds, in KB, for Settings > Apps.
pub(crate) fn size_kb(folder: &Path) -> u32 {
    u32::try_from(bytes(folder) / 1024).unwrap_or(u32::MAX)
}

// Unpacking a zip needs Windows' tar, so these run there.
#[cfg(all(test, windows))]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;
    use crate::payload::tests::fake_setup;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sid-setup-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A setup program carrying a small Sid of `version`, zipped by the tar that will unpack it.
    fn setup_of(folder: &Path, version: &str) -> PathBuf {
        let source = folder.join(version);
        let packed = source.join(PACKED);
        fs::create_dir_all(packed.join("locales")).unwrap();
        fs::write(packed.join("SID.exe"), "exe").unwrap();
        fs::write(packed.join("SID.dll"), "dll").unwrap();
        fs::write(packed.join("locales/en-US.pak"), "pak").unwrap();
        fs::write(packed.join(".sid-package"), format!("{version}\r\n")).unwrap();
        let zip = folder.join(format!("{version}.zip"));
        let tar = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\tar.exe");
        let zipped = Command::new(tar)
            .args(["-a", "-cf"])
            .arg(&zip)
            .arg("-C")
            .arg(&source)
            .arg(PACKED)
            .status()
            .unwrap();
        assert!(zipped.success());
        let program = folder.join(format!("setup-{version}.exe"));
        fs::write(&program, fake_setup(&fs::read(zip).unwrap())).unwrap();
        program
    }

    #[test]
    fn the_bar_follows_the_unpacking_and_ends_near_the_end() {
        let folder = scratch("bar");
        let places = Places {
            programs: folder.join("Programs"),
        };
        fs::create_dir_all(&places.programs).unwrap();
        let program = setup_of(&folder, "1.0.0");
        // Three files of three bytes and the package marker.
        assert_eq!(payload::unpacked_size(&program), Some(9 + "1.0.0\r\n".len() as u64));
        let seen = std::cell::RefCell::new(Vec::new());
        install(&program, &places, &|percent, _| seen.borrow_mut().push(percent)).unwrap();
        let seen = seen.into_inner();
        assert_eq!((seen.first(), seen.last()), (Some(&0), Some(&95)));
        assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn install_upgrade_and_remove() {
        let folder = scratch("cycle");
        let places = Places {
            programs: folder.join("Programs"),
        };
        fs::create_dir_all(&places.programs).unwrap();

        assert_eq!(
            install(&setup_of(&folder, "1.0.0"), &places, &|_, _| {}),
            Ok("1.0.0".into())
        );
        assert!(places.app().join(".sid-package").is_file());
        assert!(places.app().join("locales/en-US.pak").is_file());
        assert!(places.setup().join("uninstall.exe").is_file());

        fs::write(places.app().join("left-by-the-old-one"), "x").unwrap();
        assert_eq!(
            install(&setup_of(&folder, "1.1.0"), &places, &|_, _| {}),
            Ok("1.1.0".into())
        );
        assert!(!places.app().join("left-by-the-old-one").exists());
        // Nothing of the working folder stays.
        assert_eq!(fs::read_dir(&places.programs).unwrap().count(), 2);
        assert!(size_kb(&places.app()) < 1024);

        assert_eq!(remove(&places), Ok(()));
        assert!(!places.app().exists());
        assert_eq!(remove(&places), Ok(()));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_running_sid_is_left_as_it_is() {
        let folder = scratch("running");
        let places = Places {
            programs: folder.join("Programs"),
        };
        fs::create_dir_all(&places.programs).unwrap();
        install(&setup_of(&folder, "1.0.0"), &places, &|_, _| {}).unwrap();

        // Held as a running program's file is: no one else may write to it.
        let held = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(places.app().join("SID.exe"))
            .unwrap();
        assert_eq!(
            install(&setup_of(&folder, "1.1.0"), &places, &|_, _| {}),
            Err(Failure::Running)
        );
        assert_eq!(remove(&places), Err(Failure::Running));
        assert_eq!(
            fs::read_to_string(places.app().join(".sid-package")).unwrap(),
            "1.0.0\r\n"
        );
        drop(held);
        fs::remove_dir_all(folder).unwrap();
    }
}
