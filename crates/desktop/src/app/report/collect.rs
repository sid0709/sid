//! What a problem report holds, copied from Sid's data folder into a new folder beside the person's
//! downloads:
//! - `logs/`: Sid's diagnostics logs and Chromium's `debug.log` of this launch and the last ones
//!   (`engine-cef`, `diagnostics/files.rs`), each at most its last 8 MB, and `panic.log`;
//! - `crashes/`: the crash dumps of the last 14 days, five at most, and the crash reports' state;
//! - `agent-runs/`: the last three agent runs, each page's steps, timings, checks of the screen and
//!   what the agent said it saw. Never the task (the person may have typed a password in it), the
//!   model's input and output, page maps or screenshots, which hold what pages showed. What the
//!   task quoted or named as a password is also taken out of the files that go in, though they
//!   keep no secret by design;
//! - `system.txt`, `windows.txt` and `README.txt`.

use std::{
    fs,
    io::{self, Read as _, Seek as _, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// The agent runs in a report, the newest first.
const RUNS: usize = 3;
/// The files of each page of an agent run that go in.
const RUN_FILES: [&str; 5] = [
    "timeline.txt",
    "stalls.jsonl",
    "diagnostics.jsonl",
    "events.jsonl",
    "frames.jsonl",
];
const DUMPS: usize = 5;
const DUMP_AGE: Duration = Duration::from_secs(14 * 24 * 60 * 60);
/// The most of one log that goes in: its end, where the problem is.
const LOG_BYTES: u64 = 8 * 1024 * 1024;
/// What replaces a secret the task named.
const REMOVED: &str = "[removed]";

pub(super) struct Report<'a> {
    pub(super) root: &'a Path,
    pub(super) into: &'a Path,
    pub(super) label: &'a str,
    pub(super) version: &'a str,
    pub(super) windows: &'a [String],
    pub(super) system: &'a [String],
}

/// Makes the report's folder and fills it; answers where it is.
pub(super) fn build(report: &Report) -> io::Result<PathBuf> {
    let folder = free(report.into, &format!("Sid Report {}", report.label));
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("README.txt"), readme(report))?;
    fs::write(folder.join("system.txt"), lines(report.system))?;
    fs::write(folder.join("windows.txt"), lines(report.windows))?;
    logs(report.root, &folder.join("logs"))?;
    crashes(report.root, &folder.join("crashes"))?;
    runs(report.root, &folder.join("agent-runs"))?;
    Ok(folder)
}

/// `name`, or `name (2)` and on when a report of the same second is there.
fn free(into: &Path, name: &str) -> PathBuf {
    let mut path = into.join(name);
    let mut number = 2;
    while path.exists() || PathBuf::from(format!("{}.zip", path.display())).exists() {
        path = into.join(format!("{name} ({number})"));
        number += 1;
    }
    path
}

fn lines(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

fn readme(report: &Report) -> String {
    format!(
        "Sid problem report, made {label} by Sid {version}.\n\n\
         Nothing was sent anywhere: Sid gathered these files on your computer. Send this report to \
         whoever asked for it, or attach it to your own report of the problem.\n\n\
         What is in it\n\
         - system.txt: Sid's and Chromium's versions, macOS, the computer's model and memory, and \
         Sid's engine settings.\n\
         - windows.txt: Sid's windows and your screens with their Spaces, as they stood when the \
         report was made.\n\
         - logs/: Sid's diagnostics log and Chromium's debug.log of this launch and the last ones, \
         and panic.log. Chromium's log can name pages you visited and what their scripts wrote to \
         their console.\n\
         - crashes/: Sid's crash dumps of the last 14 days. A dump can hold pieces of memory, such \
         as page addresses or text.\n\
         - agent-runs/: the record of the last {RUNS} agent runs: their steps, timings and what the \
         agent said it saw. It can hold what the agent typed into pages, never a password.\n\n\
         What is left out\n\
         - What you asked the agent, the model's input and output, the agent's page maps and \
         screenshots.\n\
         - Your profiles, history, bookmarks, cookies, passwords, Key Vault and Memory Vault.\n",
        label = report.label,
        version = report.version,
    )
}

/// `diagnostics.log`, `diagnostics.3.log`, `debug.1.log`: the logs Sid keeps.
fn kept_log(name: &str) -> bool {
    ["diagnostics", "debug"].iter().any(|stem| {
        let Some(rest) = name.strip_prefix(stem) else {
            return false;
        };
        rest == ".log"
            || rest
                .strip_prefix('.')
                .and_then(|rest| rest.strip_suffix(".log"))
                .is_some_and(|number| {
                    !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
                })
    })
}

fn logs(root: &Path, into: &Path) -> io::Result<()> {
    fs::create_dir_all(into)?;
    for entry in fs::read_dir(root.join("chromium"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if kept_log(&name) && entry.path().is_file() {
            copy_end(&entry.path(), &into.join(&name), LOG_BYTES)?;
        }
    }
    let panics = root.join("panic.log");
    if panics.is_file() {
        copy_end(&panics, &into.join("panic.log"), LOG_BYTES)?;
    }
    Ok(())
}

/// Copies `from`, or its last `most` bytes with a first line saying what was left out.
fn copy_end(from: &Path, to: &Path, most: u64) -> io::Result<()> {
    let length = fs::metadata(from)?.len();
    if length <= most {
        fs::copy(from, to)?;
        return Ok(());
    }
    let mut file = fs::File::open(from)?;
    file.seek(SeekFrom::Start(length - most))?;
    let mut end = Vec::new();
    file.take(most).read_to_end(&mut end)?;
    let mut text = format!(
        "(the first {} bytes of this log are left out)\n",
        length - most
    )
    .into_bytes();
    text.extend(end);
    fs::write(to, text)
}

fn crashes(root: &Path, into: &Path) -> io::Result<()> {
    fs::create_dir_all(into)?;
    let now = SystemTime::now();
    let mut dumps: Vec<(SystemTime, PathBuf)> = ["pending", "completed", "new"]
        .iter()
        .flat_map(|folder| {
            fs::read_dir(root.join("chromium").join(folder))
                .into_iter()
                .flatten()
                .flatten()
        })
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|extension| extension == "dmp") && path.is_file()
        })
        .filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok()?, path)))
        .filter(|(made, _)| now.duration_since(*made).is_ok_and(|age| age <= DUMP_AGE))
        .collect();
    dumps.sort_by_key(|dump| std::cmp::Reverse(dump.0));
    for (_, dump) in dumps.into_iter().take(DUMPS) {
        if let Some(name) = dump.file_name() {
            fs::copy(&dump, into.join(name))?;
        }
    }
    let state = root.join("crash-reports.json");
    if state.is_file() {
        fs::copy(&state, into.join("crash-reports.json"))?;
    }
    Ok(())
}

fn runs(root: &Path, into: &Path) -> io::Result<()> {
    let mut runs: Vec<PathBuf> = fs::read_dir(root.join("runs"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    // Their names begin with the time they started: `20261220-220727-8cd6`.
    runs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    for run in runs.into_iter().take(RUNS) {
        let Some(name) = run.file_name() else {
            continue;
        };
        let target = into.join(name);
        fs::create_dir_all(&target)?;
        let secrets = secrets(&fs::read_to_string(run.join("task.md")).unwrap_or_default());
        copy_without(
            &run.join("ending.json"),
            &target.join("ending.json"),
            &secrets,
        )?;
        for page in fs::read_dir(&run)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
        {
            let Some(page_name) = page.file_name().filter(|_| page.is_dir()) else {
                continue;
            };
            for file in RUN_FILES {
                copy_without(
                    &page.join(file),
                    &target.join(page_name).join(file),
                    &secrets,
                )?;
            }
        }
    }
    Ok(())
}

/// Copies a text file with each of `secrets` replaced; nothing when there is no such file.
fn copy_without(from: &Path, to: &Path, secrets: &[String]) -> io::Result<()> {
    let Ok(bytes) = fs::read(from) else {
        return Ok(());
    };
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    for secret in secrets {
        text = text.replace(secret.as_str(), REMOVED);
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(to, text)
}

/// What in a task may be secret: what it quotes (`…`, "…", “…”) and the word after "password" or
/// its kin, longest first so that no part of one is left behind.
pub(super) fn secrets(task: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (open, close) in [('`', '`'), ('"', '"'), ('“', '”')] {
        let mut rest = task;
        while let Some(start) = rest.find(open) {
            let after = &rest[start + open.len_utf8()..];
            let Some(end) = after.find(close) else {
                break;
            };
            found.push(after[..end].trim().to_owned());
            rest = &after[end + close.len_utf8()..];
        }
    }
    let words: Vec<&str> = task.split_whitespace().collect();
    for (index, word) in words.iter().enumerate() {
        let word = word.to_lowercase();
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        // `passwords`, `password:` and `비밀번호는` name one too; `pin` only as itself, not `ping`.
        let named = bare == "pin"
            || ["password", "passcode", "passphrase", "비밀번호", "암호"]
                .iter()
                .any(|kind| bare.starts_with(kind));
        if !named {
            continue;
        }
        let next = words[index + 1..].iter().find(|next| {
            !["of", "is", "as", "to", "be", "=", ":", "-", "는", "은"]
                .contains(&next.to_lowercase().as_str())
        });
        if let Some(next) = next {
            found.push(next.trim_matches(|c: char| "`\"'“”".contains(c)).to_owned());
        }
    }
    found.retain(|secret| secret.chars().count() >= 4);
    found.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
    found.dedup();
    found
}

#[cfg(test)]
mod tests;
