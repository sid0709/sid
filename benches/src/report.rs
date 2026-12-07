//! The combined result of one `sid-bench` run.

use std::{fs, io, path::Path};

use serde_json::{Value, json};

use crate::Outcome;

pub fn write(
    directory: &Path,
    binary: &Path,
    refresh_hz: Option<u32>,
    suites: &[Outcome],
) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let report = json!({
        "browser": "sid",
        "binary": binary,
        "display_refresh_hz": refresh_hz,
        "suites": suites.iter().map(Outcome::to_json).collect::<Vec<_>>(),
    });
    let path = directory.join("report.json");
    fs::write(&path, serde_json::to_vec_pretty(&report)?)?;
    println!("\nWrote {}", path.display());
    println!("{:<16} {:<8} Summary", "Suite", "Result");
    for suite in suites {
        println!(
            "{:<16} {:<8} {}",
            suite.name,
            if suite.ok { "ok" } else { "failed" },
            suite.summary
        );
    }
    Ok(())
}

pub fn with_refresh(refresh_hz: Option<u32>, mut details: Value) -> Value {
    if let Some(object) = details.as_object_mut() {
        object.insert("display_refresh_hz".into(), json!(refresh_hz));
    }
    details
}
