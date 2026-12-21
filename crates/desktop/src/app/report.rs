//! Report a Problem (the Help menu): what a person can send to say what went wrong, gathered into
//! one zip in Downloads and shown in Finder. Nothing leaves the computer: the person opens it,
//! reads it, and sends it to whom they choose.
//!
//! It holds Sid's logs of this launch and the last ones, the windows and screens as they stand, the
//! record of the last agent runs without what the person asked or the pages showed, the crash dumps
//! of the last two weeks, and the system (`collect.rs`, `system.rs`). Its README.txt says what is
//! in it and what is left out.

mod collect;
mod system;

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use gpui::{App, AppContext as _};

/// Gathers a report and shows it. The windows are read here, on the main thread; the files are
/// copied and zipped on a thread of the background.
pub(crate) fn save(cx: &mut App) {
    let root = match super::data_dir() {
        Ok(root) => root,
        Err(error) => {
            engine_cef::diagnostic(
                "report",
                &format!("no report: Sid's data folder is unknown ({error})"),
            );
            return;
        }
    };
    let into = dirs::download_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(env::temp_dir);
    engine_cef::diagnostic("report", "a problem report was asked for");
    let windows = engine_cef::window_snapshot();
    let label = engine_cef::report_time();
    cx.background_spawn(async move {
        let system = system::describe(&root);
        let report = collect::Report {
            root: &root,
            into: &into,
            label: &label,
            version: env!("CARGO_PKG_VERSION"),
            windows: &windows,
            system: &system,
        };
        match collect::build(&report).and_then(finish) {
            Ok(path) => {
                engine_cef::diagnostic(
                    "report",
                    &format!("the problem report is {}", path.display()),
                );
                reveal(&path);
            }
            Err(error) => engine_cef::diagnostic(
                "report",
                &format!("the problem report could not be made: {error}"),
            ),
        }
    })
    .detach();
}

/// On the Mac the folder is zipped beside itself and removed; elsewhere the folder stays.
fn finish(folder: PathBuf) -> io::Result<PathBuf> {
    if cfg!(target_os = "macos") {
        // The name holds dots (`22.40.12`), which `with_extension` would take for one.
        let zip = PathBuf::from(format!("{}.zip", folder.display()));
        let zipped = Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
            .arg(&folder)
            .arg(&zip)
            .status()?;
        if zipped.success() {
            fs::remove_dir_all(&folder)?;
            return Ok(zip);
        }
    }
    Ok(folder)
}

/// Shows the report in Finder, selected.
fn reveal(path: &Path) {
    if cfg!(target_os = "macos") {
        let _ = Command::new("/usr/bin/open").arg("-R").arg(path).status();
    }
}
