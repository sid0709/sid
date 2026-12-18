//! The agent's run history, read from the runs folder for the page of runs: each run kept there
//! with its task, and on its own page every step the model took (what it saw, what it said, what
//! it did) beside the screen it looked at. Screens are made small, as they are shown.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::RenderImage;
use serde_json::Value;

use crate::window::runs::SavedResult;

/// Runs listed, newest first.
const LISTED: usize = 50;
/// Steps shown on a run's page.
const STEPS: usize = 60;
/// How wide a screen is shown.
const THUMBNAIL_WIDTH: u32 = 480;

/// What the page shows: the list of runs, one run, or the name of a run that cannot be one.
pub(crate) enum View {
    List(List),
    Run(Run),
    Missing,
}

pub(crate) struct List {
    pub rows: Vec<Row>,
    /// Runs that kept no steps, which are counted and not listed.
    pub short: usize,
}

pub(crate) struct Row {
    pub name: String,
    pub task: String,
    pub started: String,
    /// How a scheduled or background run ended, in English.
    pub ending: Option<&'static str>,
    pub steps: usize,
}

pub(crate) struct Run {
    pub task: String,
    pub started: String,
    pub scheduled: Option<Scheduled>,
    pub finished: Option<Finished>,
    /// Empty for a run that kept no steps.
    pub steps: Vec<Step>,
    pub closing: Option<Arc<RenderImage>>,
}

/// How a run ended, and what it said.
pub(crate) struct Finished {
    pub ending: &'static str,
    pub summary: String,
}

/// What a scheduled task's run found, kept in its folder when it ended.
pub(crate) struct Scheduled {
    pub summary: String,
    pub links: Vec<String>,
}

pub(crate) struct Step {
    pub number: String,
    pub status: String,
    pub said: String,
    pub actions: String,
    pub screen: Option<Arc<RenderImage>>,
}

impl Run {
    /// Every picture of the run, which the window drops from its atlas when the run is left.
    pub(crate) fn pictures(&self) -> impl Iterator<Item = &Arc<RenderImage>> {
        self.steps
            .iter()
            .filter_map(|step| step.screen.as_ref())
            .chain(self.closing.as_ref())
    }
}

/// What the page shows for `chosen`, a run asked for by its folder's name, or the list.
pub(crate) fn read(runs: &Path, chosen: Option<&str>) -> View {
    match chosen {
        None => View::List(list(runs)),
        Some(name) if valid_name(name) => View::Run(run(runs, name)),
        Some(_) => View::Missing,
    }
}

/// A run folder's name: its start, `YYYYMMDD-HHMMSS-xxxx`.
fn valid_name(name: &str) -> bool {
    name.len() <= 32
        && !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
}

/// "2026-12-04 14:03" from a run folder's name.
fn started(name: &str) -> String {
    let digits: Vec<char> = name.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 12 {
        return name.to_owned();
    }
    let part = |range: std::ops::Range<usize>| digits[range].iter().collect::<String>();
    format!(
        "{}-{}-{} {}:{}",
        part(0..4),
        part(4..6),
        part(6..8),
        part(8..10),
        part(10..12)
    )
}

fn task(folder: &Path) -> String {
    let text = fs::read_to_string(folder.join("task.md")).unwrap_or_default();
    let first = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    let mut task: String = first.trim().chars().take(140).collect();
    if task.is_empty() {
        task = crate::locale::t("Untitled run").into();
    }
    task
}

/// The folder the model's steps were traced in: the run folder or one inside it.
fn trace(folder: &Path) -> Option<PathBuf> {
    if folder.join("timeline.txt").exists() {
        return Some(folder.to_path_buf());
    }
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.join("timeline.txt").exists())
}

/// The numbered step files of a trace, in order.
fn steps(trace: &Path) -> Vec<(String, Value)> {
    let mut steps: Vec<(String, Value)> = fs::read_dir(trace)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            let number = name.strip_suffix(".json")?;
            (number.len() == 3 && number.bytes().all(|byte| byte.is_ascii_digit())).then_some(())?;
            let value = serde_json::from_slice(&fs::read(entry.path()).ok()?).ok()?;
            Some((number.to_owned(), value))
        })
        .collect();
    steps.sort_by(|a, b| a.0.cmp(&b.0));
    steps
}

/// Whether a run folder has anything to show: steps the model took, or the result of a scheduled
/// or background run. Short tasks that answer in one go (rewriting a selection, a question about
/// the history) keep a folder with their task only, as does a run that ended before its first
/// step; those are counted, not listed.
fn has_steps(folder: &Path) -> bool {
    trace(folder).is_some_and(|trace| !steps(&trace).is_empty())
        || SavedResult::read(folder).is_some()
}

fn list(runs: &Path) -> List {
    let mut names: Vec<String> = fs::read_dir(runs)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .filter(|name| valid_name(name))
        .collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    let all = names.len();
    names.retain(|name| has_steps(&runs.join(name)));
    let short = all - names.len();
    let rows = names
        .into_iter()
        .take(LISTED)
        .map(|name| {
            let folder = runs.join(&name);
            Row {
                task: task(&folder),
                started: started(&name),
                ending: SavedResult::read(&folder).map(|run| run.ending.label()),
                steps: trace(&folder).map_or(0, |trace| steps(&trace).len()),
                name,
            }
        })
        .collect();
    List { rows, short }
}

fn run(runs: &Path, name: &str) -> Run {
    let folder = runs.join(name);
    let trace = trace(&folder).filter(|trace| !steps(trace).is_empty());
    let steps = trace.as_deref().map_or_else(Vec::new, |trace| {
        steps(trace)
            .into_iter()
            .take(STEPS)
            .map(|(number, step)| Step {
                status: step["status"].as_str().unwrap_or("").to_owned(),
                said: step["message"]
                    .as_str()
                    .or_else(|| step["observation"].as_str())
                    .unwrap_or("")
                    .to_owned(),
                actions: step["actions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(describe)
                    .collect::<Vec<_>>()
                    .join("; "),
                screen: ["marked.jpg", "jpg", "png"]
                    .iter()
                    .find_map(|kind| thumbnail(&trace.join(format!("{number}.{kind}")))),
                number: number.trim_start_matches('0').to_owned(),
            })
            .collect()
    });
    Run {
        task: task(&folder),
        started: started(name),
        scheduled: scheduled(&folder),
        finished: SavedResult::read(&folder).map(|result| Finished {
            ending: result.ending.label(),
            summary: result.ending.summary().to_owned(),
        }),
        closing: trace
            .as_deref()
            .and_then(|trace| thumbnail(&trace.join("closing.jpg"))),
        steps,
    }
}

/// What a scheduled task's run found, kept in its folder when it ended: what it answered, and the
/// pages it visited. Nothing for a run that is not one.
fn scheduled(folder: &Path) -> Option<Scheduled> {
    let note =
        serde_json::from_slice::<Value>(&fs::read(folder.join("schedule.json")).ok()?).ok()?;
    let summary = note["summary"].as_str().unwrap_or("");
    let links = note["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|link| link.starts_with("https://") || link.starts_with("http://"))
        .map(str::to_owned)
        .collect();
    Some(Scheduled {
        summary: crate::locale::message(summary.to_owned()),
        links,
    })
}

/// An action as the trace keeps it, in a few words.
fn describe(action: &Value) -> String {
    let kind = action["kind"].as_str().unwrap_or("act");
    let what = action["label"]
        .as_str()
        .or_else(|| action["text"].as_str())
        .or_else(|| action["url"].as_str())
        .unwrap_or("");
    if what.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind} {}", what.chars().take(80).collect::<String>())
    }
}

/// A screen made small, in the order of colours GPUI draws.
fn thumbnail(path: &Path) -> Option<Arc<RenderImage>> {
    let image = image::load_from_memory(&fs::read(path).ok()?).ok()?;
    let small = if image.width() > THUMBNAIL_WIDTH {
        image.resize(
            THUMBNAIL_WIDTH,
            u32::MAX,
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    let mut pixels = small.to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(view: View) -> Run {
        match view {
            View::Run(run) => run,
            _ => panic!("a run was expected"),
        }
    }

    #[test]
    fn a_run_shows_its_task_steps_and_screens() {
        let runs = tempfile::tempdir().unwrap();
        let folder = runs.path().join("20261204-140312-a1b2");
        let trace = folder.join("agent-1");
        fs::create_dir_all(&trace).unwrap();
        fs::write(folder.join("task.md"), "Find a <b>flight</b>\nmore").unwrap();
        fs::write(trace.join("timeline.txt"), "001 step 1 working").unwrap();
        fs::write(
            trace.join("001.json"),
            r#"{"status":"working","message":"Opening the site.","actions":[{"kind":"click","label":"Search"}]}"#,
        )
        .unwrap();
        let picture = image::RgbImage::from_pixel(960, 600, image::Rgb([200, 30, 30]));
        picture.save(trace.join("001.jpg")).unwrap();
        let View::List(listed) = read(runs.path(), None) else {
            panic!("the list was expected");
        };
        let row = &listed.rows[0];
        assert_eq!(row.task, "Find a <b>flight</b>");
        assert_eq!(
            (row.started.as_str(), row.steps, row.name.as_str()),
            ("2026-12-04 14:03", 1, "20261204-140312-a1b2")
        );
        let run = kept(read(runs.path(), Some("20261204-140312-a1b2")));
        let step = &run.steps[0];
        assert_eq!(
            (step.number.as_str(), step.status.as_str()),
            ("1", "working")
        );
        assert_eq!(step.said, "Opening the site.");
        assert_eq!(step.actions, "click Search");
        // The screen is made small: the width it is shown at, its height in proportion.
        let size = step.screen.as_ref().expect("the screen").size(0);
        assert_eq!((size.width.0, size.height.0), (480, 300));
        assert_eq!(run.pictures().count(), 1);
        assert!(matches!(read(runs.path(), Some("../etc")), View::Missing));
    }

    #[test]
    fn short_tasks_that_kept_no_steps_are_counted_not_listed() {
        let runs = tempfile::tempdir().unwrap();
        // An answer given in one go: its task only.
        let short = runs.path().join("20261211-090411-0240");
        fs::create_dir_all(&short).unwrap();
        fs::write(short.join("task.md"), "Rewrite the text below").unwrap();
        // A run that ended before its first step: a trace folder with no step.
        let early = runs.path().join("20261211-085552-814b");
        fs::create_dir_all(early.join("f3d3")).unwrap();
        fs::write(early.join("task.md"), "Can you read my bookmarks?").unwrap();
        fs::write(early.join("f3d3").join("timeline.txt"), "").unwrap();
        // A run with a step.
        let run = runs.path().join("20261211-134355-1646");
        fs::create_dir_all(run.join("ba90")).unwrap();
        fs::write(run.join("task.md"), "Find a flight").unwrap();
        fs::write(run.join("ba90").join("timeline.txt"), "001 step 1").unwrap();
        fs::write(
            run.join("ba90").join("001.json"),
            r#"{"status":"working","message":"Opening the site."}"#,
        )
        .unwrap();
        let View::List(listed) = read(runs.path(), None) else {
            panic!("the list was expected");
        };
        let tasks: Vec<&str> = listed.rows.iter().map(|row| row.task.as_str()).collect();
        assert_eq!(tasks, ["Find a flight"]);
        assert_eq!(listed.short, 2);
        // A short run still has its page, which says it kept no steps.
        let page = kept(read(runs.path(), Some("20261211-090411-0240")));
        assert!(page.steps.is_empty());
        assert_eq!(page.task, "Rewrite the text below");
        let only_short = tempfile::tempdir().unwrap();
        fs::create_dir_all(only_short.path().join("20261211-090411-0240")).unwrap();
        let View::List(listed) = read(only_short.path(), None) else {
            panic!("the list was expected");
        };
        assert!(listed.rows.is_empty());
        assert_eq!(listed.short, 1);
    }

    #[test]
    fn a_scheduled_run_keeps_what_it_found_and_only_the_links_of_the_web() {
        let runs = tempfile::tempdir().unwrap();
        let folder = runs.path().join("20261212-080000-aaaa");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("schedule.json"),
            r#"{"summary":"Three new posts.","links":["https://example.com/a","file:///etc/passwd","javascript:alert(1)","http://example.org/b"]}"#,
        )
        .unwrap();
        let run = kept(read(runs.path(), Some("20261212-080000-aaaa")));
        let found = run.scheduled.expect("what the run found");
        assert_eq!(found.summary, "Three new posts.");
        assert_eq!(
            found.links,
            ["https://example.com/a", "http://example.org/b"]
        );
    }
}
