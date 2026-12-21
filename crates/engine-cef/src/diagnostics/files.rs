//! The logs of the last launches: a new launch moves `name.log` to `name.1.log`, that one to
//! `name.2.log` and so on, and drops the oldest past `keep`. A log that grows too large in one
//! launch is moved the same way.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// `name.log` for generation 0, the current one; `name.1.log` for the one before it.
pub(super) fn path(directory: &Path, stem: &str, generation: usize) -> PathBuf {
    if generation == 0 {
        directory.join(format!("{stem}.log"))
    } else {
        directory.join(format!("{stem}.{generation}.log"))
    }
}

/// Moves each kept log one generation older, so that `name.log` is free for a new one.
pub(super) fn rotate(directory: &Path, stem: &str, keep: usize) {
    let _ = fs::remove_file(path(directory, stem, keep));
    for generation in (0..keep).rev() {
        let from = path(directory, stem, generation);
        if from.exists() {
            let _ = fs::rename(&from, path(directory, stem, generation + 1));
        }
    }
}
