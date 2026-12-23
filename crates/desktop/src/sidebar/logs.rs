//! The log a person can take away from the agent's panel to find out what went wrong: a folder
//! in Downloads with the conversation in words, the thread the agent was told of, and the
//! folders its runs kept (what it saw and answered at each step).

#[path = "log_summary.rs"]
mod summary;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use gpui::AppContext as _;

use super::{Entry, Sidebar, saved};
use crate::{agent_settings::AgentHub, window::BrowserWindow};

/// What is written, handed to a thread of its own: copying the pictures of runs can take a while.
pub(super) struct Export {
    /// The folder the log's own folder is made in.
    pub(super) parent: PathBuf,
    pub(super) runs: PathBuf,
    /// Runs begun at this time or later belong to the chat even when its thread does not name
    /// them yet (a run that is still on, or ended in a failure).
    pub(super) since: u64,
    pub(super) conversation: String,
    pub(super) thread: String,
    pub(super) run_names: Vec<String>,
    pub(super) info: String,
}

impl Sidebar {
    /// The chat as words, line by line, with what the panel shows only as a card said in a line.
    pub(super) fn conversation_text(&self) -> String {
        let mut text = String::from("# Sid agent conversation\n\n");
        for entry in &self.transcript {
            let line = match entry {
                Entry::User(message) => format!("**You:** {message}"),
                Entry::Reply(message) => format!("**Sid:** {message}"),
                Entry::Activity(message) | Entry::Worked { text: message, .. } => {
                    format!("- {message}")
                }
                Entry::Note { text, detail } if detail.is_empty() => format!("- {text}"),
                Entry::Note { text, detail } => {
                    format!("- {text}\n    {}", detail.replace('\n', "\n    "))
                }
                Entry::Draft(draft) => format!("- {}", draft.kept_text()),
                Entry::Picture(picture) => {
                    format!("- A picture was made: {}", picture.path.display())
                }
                Entry::Given { files, .. } => format!("**Files:** {}", saved::names(files)),
                Entry::File(file) => format!("- Made the file {}", file.name),
                Entry::NeedsKey { task } => format!("- Waiting for a model key to do: {task}"),
                Entry::Ask(ask) => format!("- {}", ask.log_text()),
                Entry::Offer(offer) => format!("- {}", offer.log_text()),
                Entry::Fact(fact) => format!("- {}", fact.log_text()),
                Entry::Crew { crew, .. } => format!("- {}", super::crew::log_text(crew)),
                Entry::Remembered(memories) => {
                    format!("- {}", super::remembered::log_text(memories))
                }
                Entry::Sources(pages) => {
                    let mut lines = String::from("Sources:");
                    for (label, address) in pages {
                        lines.push_str(&format!("\n- {label} {address}"));
                    }
                    lines
                }
                Entry::Took {
                    millis, how, cost, ..
                } if *cost > 0. => format!(
                    "- Task {how:?} in {:.1} s, {}",
                    *millis as f64 / 1000.,
                    crate::agent_settings::spend::dollars(*cost)
                ),
                Entry::Took { millis, how, .. } => {
                    format!("- Task {how:?} in {:.1} s", *millis as f64 / 1000.)
                }
            };
            text.push_str(&line);
            text.push_str("\n\n");
        }
        text
    }

    /// The thread the agent keeps of the chat, one line of JSON each.
    fn thread_text(&self) -> String {
        let mut text = String::new();
        for line in self.chat.snapshot() {
            if let Ok(json) = serde_json::to_string(&saved::KeptLine::from(&line)) {
                text.push_str(&json);
                text.push('\n');
            }
        }
        text
    }

    pub(super) fn run_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for line in self.chat.snapshot() {
            if !line.run.is_empty() && !names.contains(&line.run) {
                names.push(line.run);
            }
        }
        names
    }
}

impl BrowserWindow {
    /// Writes the log of the chat on screen to a folder in Downloads and shows it. The chat says
    /// where it went, or why it could not.
    pub(crate) fn download_agent_logs(&mut self, cx: &mut gpui::Context<Self>) {
        let export = self.agent_log_export(
            dirs::download_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_else(|| PathBuf::from(".")),
            cx,
        );
        self.sidebar.append(Entry::Activity(
            crate::locale::t("Saving the agent’s logs to Downloads…").into(),
        ));
        cx.notify();
        let work = cx.background_spawn(async move { write(&export) });
        cx.spawn(async move |view, cx| {
            let result = work.await;
            let _ = view.update(cx, |browser, cx| {
                match result {
                    Ok(folder) => {
                        browser
                            .sidebar
                            .append(Entry::Activity(crate::locale::phrase(
                                "Logs saved to {}",
                                &[&folder.display()],
                            )));
                        cx.reveal_path(&folder);
                    }
                    Err(error) => browser
                        .sidebar
                        .append(Entry::Activity(crate::locale::phrase(
                            "The logs could not be saved: {}",
                            &[&error],
                        ))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// What the log of the chat on screen holds, to be written in a folder made in `parent`.
    pub(super) fn agent_log_export(&self, parent: PathBuf, cx: &gpui::App) -> Export {
        let hub = cx.global::<AgentHub>().clone();
        let settings = hub.settings();
        let info = format!(
            "Sid {}\nSystem: {} {}\nDriving model: {}\nCAPTCHA model: {}\nPlanning model: {}\nDecision model: {}\n\
             Decides on its own: {}\nRead only: {}\nRun in progress: {}\nPrivate window: {}\nView at export: {}\nRun diagnostics: diagnostics.jsonl (v1) and diagnostics-summary.json\n\n\
             The folder holds the page text and pictures the agent saw, so look it over before \
             you send it to anyone. Keys are never written to it.\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            settings.driving,
            settings.captcha_model(),
            settings.planning,
            settings.decider,
            settings.decides,
            settings.read_only,
            self.sidebar.has_run(),
            self.kind.is_private(),
            if self.shows_in_full_agent() {
                "full"
            } else {
                "sidebar"
            },
        );
        Export {
            parent,
            runs: hub.runs_folder(),
            since: self.sidebar.started,
            conversation: self.sidebar.conversation_text(),
            thread: self.sidebar.thread_text(),
            run_names: self.sidebar.run_names(),
            info,
        }
    }
}

/// Makes the log's folder and fills it. The folder it made.
pub(super) fn write(export: &Export) -> io::Result<PathBuf> {
    let now = crate::window::local_now();
    let stamp = format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    let folder = export.parent.join(format!("Sid agent logs {stamp}"));
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("conversation.md"), &export.conversation)?;
    fs::write(folder.join("thread.jsonl"), &export.thread)?;
    fs::write(folder.join("info.txt"), &export.info)?;
    let mut names = export.run_names.clone();
    names.extend(runs_since(&export.runs, export.since));
    names.sort();
    names.dedup();
    for name in names {
        // A name from the thread is a folder of the runs folder and nothing else.
        if name.contains(['/', '\\']) || name == ".." || name == "." {
            continue;
        }
        let from = export.runs.join(&name);
        if from.is_dir() {
            copy_folder(&from, &folder.join("runs").join(&name))?;
        }
    }
    Ok(folder)
}

/// The runs of the folder begun at `since` (seconds since 1970) or later.
fn runs_since(runs: &Path, since: u64) -> Vec<String> {
    fs::read_dir(runs)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            // A little before the chat began, for the clock of the folder and the chat's differ.
            let begun = entry
                .metadata()
                .ok()
                .and_then(|meta| meta.created().or_else(|_| meta.modified()).ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|since_epoch| since_epoch.as_secs());
            since > 0 && begun.is_some_and(|begun| begun + 5 >= since)
        })
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

/// Copies a folder and what is in it. A link is not followed.
fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    // A partially written stream must never prevent export of the original logs.
    if to.join("diagnostics.jsonl").is_file() {
        let _ = summary::write(to);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn export(parent: &Path, runs: &Path, names: &[&str]) -> Export {
        Export {
            parent: parent.to_owned(),
            runs: runs.to_owned(),
            since: 0,
            conversation: "# Sid agent conversation\n\n**You:** hi\n".into(),
            thread: "{\"v\":1}\n".into(),
            run_names: names.iter().map(|name| (*name).to_owned()).collect(),
            info: "Sid test\n".into(),
        }
    }

    #[test]
    fn the_log_holds_the_conversation_the_thread_and_the_runs_of_the_chat() {
        let downloads = tempfile::tempdir().unwrap();
        let runs = tempfile::tempdir().unwrap();
        let mine = runs.path().join("20261207-100000-abcd");
        fs::create_dir_all(mine.join("step")).unwrap();
        fs::write(mine.join("task.md"), "Find a flight").unwrap();
        fs::write(mine.join("step/001.json"), "{}").unwrap();
        let events = r#"{"phase":"browser.start","view":"full","timeMs":5}
{"phase":"research.open","requested":40,"timeMs":10}
{"phase":"research.wave.start","readers":5,"timeMs":15}
{"phase":"sheets.editor","reason":"selection_mismatch","timeMs":20}"#;
        fs::write(mine.join("step/diagnostics.jsonl"), events).unwrap();
        let other = runs.path().join("20261207-110000-ffff");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("task.md"), "Another chat's task").unwrap();

        let folder = write(&export(
            downloads.path(),
            runs.path(),
            &["20261207-100000-abcd"],
        ))
        .unwrap();
        assert!(folder.starts_with(downloads.path()));
        assert!(
            fs::read_to_string(folder.join("conversation.md"))
                .unwrap()
                .contains("**You:** hi")
        );
        assert_eq!(
            fs::read_to_string(folder.join("thread.jsonl")).unwrap(),
            "{\"v\":1}\n"
        );
        assert!(folder.join("info.txt").exists());
        let kept = folder.join("runs/20261207-100000-abcd");
        assert_eq!(
            fs::read_to_string(kept.join("step/diagnostics.jsonl")).unwrap(),
            events
        );
        let report: serde_json::Value =
            serde_json::from_slice(&fs::read(kept.join("step/diagnostics-summary.json")).unwrap())
                .unwrap();
        assert_eq!(report["view"], "full");
        assert_eq!(report["maxTabsRequested"], 40);
        assert_eq!(report["maxReadersScheduled"], 5);
        assert_eq!(
            report["failureCounts"]["sheets.editor.selection_mismatch"],
            1
        );
        assert_eq!(
            fs::read_to_string(kept.join("task.md")).unwrap(),
            "Find a flight"
        );
        assert!(kept.join("step/001.json").exists());
        assert!(
            !folder.join("runs/20261207-110000-ffff").exists(),
            "another chat's run stays out"
        );
    }

    #[test]
    fn a_run_name_cannot_reach_beyond_the_runs_folder() {
        let downloads = tempfile::tempdir().unwrap();
        let runs = tempfile::tempdir().unwrap();
        let secret = runs.path().parent().unwrap().join("secret-for-test");
        fs::create_dir_all(&secret).ok();
        let folder = write(&export(
            downloads.path(),
            runs.path(),
            &["../secret-for-test", ".."],
        ))
        .unwrap();
        assert!(!folder.join("runs").exists());
        let _ = fs::remove_dir_all(secret);
    }
}
