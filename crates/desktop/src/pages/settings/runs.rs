//! The agent's run history: each run kept in the runs folder, with its task, and on its own
//! page every step the model took (what it saw, what it said, what it did) beside the screen
//! it looked at. Screens are shown small, as JPEG thumbnails in the page.

use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;

use super::{controls::*, esc};

/// Runs listed, newest first.
const LISTED: usize = 50;
/// Steps shown on a run's page.
const STEPS: usize = 60;
const THUMBNAIL_WIDTH: u32 = 480;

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
        || crate::window::runs::SavedResult::read(folder).is_some()
}

pub(super) fn list(runs: &Path) -> String {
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
    let note = if short == 0 {
        String::new()
    } else {
        row(
            phrase(
                if short == 1 {
                    "{} short task kept no steps"
                } else {
                    "{} short tasks kept no steps"
                },
                &[&short],
            ),
            "Answers given in one go, such as rewriting a selection or a question about your history, and runs that ended before their first step, are not listed.",
            "",
        )
    };
    if names.is_empty() {
        return card(
            &(row(
                "No runs kept yet",
                "Each agent run's task, steps and screens appear here.",
                "",
            ) + &note),
        );
    }
    let rows: String = names
        .iter()
        .take(LISTED)
        .map(|name| {
            let folder = runs.join(name);
            let count = trace(&folder).map_or(0, |trace| steps(&trace).len());
            let detail = phrase(
                if count == 1 {
                    "{} · {} step"
                } else {
                    "{} · {} steps"
                },
                &[&started(name), &count],
            );
            let detail = crate::window::runs::SavedResult::read(&folder).map_or_else(
                || detail.plain().to_owned(),
                |run| {
                    format!(
                        "{} · {}",
                        crate::locale::t(run.ending.label()),
                        detail.plain()
                    )
                },
            );
            row_link(
                task(&folder),
                data(&detail),
                &format!("sid://settings/system/runs?run={name}"),
            )
        })
        .collect();
    card(&(rows + &note))
}

pub(super) fn detail(runs: &Path, name: &str) -> String {
    if !valid_name(name) {
        return card(&row("No such run", "", ""));
    }
    let folder = runs.join(name);
    let mut body = row(task(&folder), started(name), "");
    body.push_str(&scheduled_header(&folder));
    if let Some(result) = crate::window::runs::SavedResult::read(&folder) {
        body.push_str(&format!(
            r#"<div class="row" style="display:block"><strong>{}</strong><p>{}</p></div>"#,
            esc(crate::locale::t(result.ending.label())),
            esc(result.ending.summary()),
        ));
    }
    let Some(trace) = trace(&folder).filter(|trace| !steps(trace).is_empty()) else {
        return card(
            &(body
                + &row(
                    "This run kept no steps.",
                    "It was answered in one go, or it ended before its first step.",
                    "",
                )),
        );
    };
    for (number, step) in steps(&trace).into_iter().take(STEPS) {
        let status = step["status"].as_str().unwrap_or("");
        let said = step["message"]
            .as_str()
            .or_else(|| step["observation"].as_str())
            .unwrap_or("");
        let actions: Vec<String> = step["actions"]
            .as_array()
            .into_iter()
            .flatten()
            .map(describe)
            .collect();
        let screen = ["marked.jpg", "jpg", "png"]
            .iter()
            .find_map(|kind| thumbnail(&trace.join(format!("{number}.{kind}"))))
            .map(|data| {
                format!(
                    r#"<img class="run-shot" style="max-width:100%;border-radius:8px" alt="{}" src="{data}">"#,
                    phrase("Screen at step {}", &[&number]).html()
                )
            })
            .unwrap_or_default();
        let mut text = esc(said);
        if !actions.is_empty() {
            text.push_str("<br>");
            text.push_str(&esc(&actions.join("; ")));
        }
        body.push_str(&format!(
            r#"<div class="row" style="display:block"><strong>{}</strong><p>{text}</p>{screen}</div>"#,
            phrase("Step {} · {}", &[&number.trim_start_matches('0'), &status]).html(),
        ));
    }
    if let Some(data) = thumbnail(&trace.join("closing.jpg")) {
        body.push_str(&format!(
            r#"<div class="row" style="display:block"><strong>{}</strong><img class="run-shot" style="max-width:100%;border-radius:8px" alt="{}" src="{data}"></div>"#,
            Text::Words("Where the run ended").html(),
            Text::Words("Last screen").html(),
        ));
    }
    card(&body)
}

/// What a scheduled task's run found, kept in its folder when it ended: what it answered, and the
/// pages it visited. Nothing for a run that is not one.
fn scheduled_header(folder: &Path) -> String {
    let Some(note) = fs::read(folder.join("schedule.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return String::new();
    };
    let summary = note["summary"].as_str().unwrap_or("");
    let mut html = format!(
        r#"<div class="row" style="display:block"><strong>{}</strong><p>{}</p>"#,
        Text::Words("Result of the scheduled task").html(),
        esc(&crate::locale::message(summary.to_owned())),
    );
    let links: Vec<&str> = note["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|link| link.starts_with("https://") || link.starts_with("http://"))
        .collect();
    if !links.is_empty() {
        html.push_str(&format!(
            "<strong>{}</strong><p>",
            Text::Words("Pages it visited").html()
        ));
        for link in links {
            html.push_str(&format!(
                r#"<a href="{0}" target="_blank" rel="noopener">{0}</a><br>"#,
                esc(link)
            ));
        }
        html.push_str("</p>");
    }
    html.push_str("</div>");
    html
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

/// A small JPEG of a screen, as a data address.
fn thumbnail(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let image = image::load_from_memory(&bytes).ok()?;
    let small = if image.width() > THUMBNAIL_WIDTH {
        image.resize(
            THUMBNAIL_WIDTH,
            u32::MAX,
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    let mut out = Cursor::new(Vec::new());
    small
        .to_rgb8()
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .ok()?;
    Some(format!(
        "data:image/jpeg;base64,{}",
        STANDARD.encode(out.into_inner())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let listed = list(runs.path());
        assert!(listed.contains("Find a &lt;b&gt;flight&lt;/b&gt;"));
        assert!(listed.contains("2026-12-04 14:03 · 1 step"));
        assert!(listed.contains("sid://settings/system/runs?run=20261204-140312-a1b2"));
        let page = detail(runs.path(), "20261204-140312-a1b2");
        assert!(page.contains("Opening the site."));
        assert!(page.contains("click Search"));
        assert!(page.contains("data:image/jpeg;base64,"));
        assert!(detail(runs.path(), "../etc").contains("No such run"));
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
        let listed = list(runs.path());
        assert!(listed.contains("Find a flight"), "{listed}");
        assert!(!listed.contains("Rewrite the text below"), "{listed}");
        assert!(!listed.contains("Can you read my bookmarks?"), "{listed}");
        assert!(listed.contains("2 short tasks kept no steps"), "{listed}");
        let page = detail(runs.path(), "20261211-090411-0240");
        assert!(page.contains("This run kept no steps."), "{page}");
        assert!(page.contains("answered in one go"), "{page}");
        let only_short = tempfile::tempdir().unwrap();
        fs::create_dir_all(only_short.path().join("20261211-090411-0240")).unwrap();
        let listed = list(only_short.path());
        assert!(listed.contains("No runs kept yet"), "{listed}");
        assert!(listed.contains("1 short task kept no steps"), "{listed}");
    }
}
