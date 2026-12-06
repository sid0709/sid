//! `sid://tasks`: what each tab and part of Sid is using, the way a task manager shows it. The
//! window reads Chromium's task manager (on the thread that owns it) about once a second while a
//! tab shows this page and hands the rows to the page; `tasks.js` asks for the page again every
//! second and swaps the list. Nothing here is read from a private window, because Chromium's list
//! covers every window.

use engine_cef::BrowserTask;

use super::{PageSnapshot, controls::*};

/// The script that keeps the list current.
pub(super) const SCRIPT: &str = include_str!("tasks.js");

const BACK: &str = "system/tasks";

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "The task manager is not shown in a private window",
            "It lists the tabs of every window, which a private window keeps to itself.",
            "",
        ));
    }
    let mut tasks: Vec<&BrowserTask> = snap.tasks.iter().collect();
    // The ones that weigh most come first; the order of the rest does not jump about.
    tasks.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.id.cmp(&b.id)));
    let total: i64 = tasks.iter().map(|task| task.bytes.max(0)).sum();
    let mut rows = row(
        "Memory in use",
        "Everything Sid has running: its tabs, extensions and helper processes together.",
        &format!(
            r#"<span class="detail">{}</span>"#,
            super::esc(&megabytes(total))
        ),
    );
    if tasks.is_empty() {
        rows.push_str(&row(
            "Waiting for the list",
            "Chromium has not reported its tasks yet.",
            "",
        ));
    }
    for task in tasks {
        let usage = phrase(
            "Memory {} · CPU {}%",
            &[&megabytes(task.bytes), &format!("{:.1}", task.cpu.max(0.0))],
        );
        let end = if task.can_end {
            icon_submit(
                "end-task",
                &task.id.to_string(),
                BACK,
                "End process",
                "xmark",
                false,
            )
        } else {
            String::new()
        };
        rows.push_str(&row(data(&task.title), usage, &end));
    }
    format!(r#"<div id="tasks-list">{}</div>"#, card(&rows))
}

/// A size as the task manager shows it: whole megabytes below a gigabyte, one decimal above.
pub(super) fn megabytes(bytes: i64) -> String {
    let megabytes = bytes.max(0) as f64 / 1_048_576.0;
    if megabytes >= 1024.0 {
        format!("{:.1} GB", megabytes / 1024.0)
    } else {
        format!("{megabytes:.0} MB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: i64, title: &str, megabytes: i64, cpu: f64, can_end: bool) -> BrowserTask {
        BrowserTask {
            id,
            title: title.into(),
            cpu,
            bytes: megabytes * 1_048_576,
            can_end,
        }
    }

    fn snap() -> PageSnapshot {
        super::super::super::snapshot(
            &browser_core::Profile::default(),
            false,
            "",
            "",
            false,
            true,
        )
    }

    #[test]
    fn sizes_read_in_megabytes_and_then_gigabytes() {
        assert_eq!(megabytes(0), "0 MB");
        assert_eq!(megabytes(-5), "0 MB");
        assert_eq!(megabytes(150 * 1_048_576), "150 MB");
        assert_eq!(megabytes(1024 * 1_048_576), "1.0 GB");
        assert_eq!(megabytes(1536 * 1_048_576), "1.5 GB");
    }

    #[test]
    fn the_heaviest_task_comes_first_and_only_those_that_can_end_have_a_button() {
        let mut snap = snap();
        snap.tasks = vec![
            task(1, "Browser", 300, 1.5, false),
            task(2, "Tab: Example <b>", 800, 12.25, true),
            task(3, "GPU Process", 100, 0.0, true),
        ];
        let html = page(&snap);
        let tab = html.find("Tab: Example &lt;b&gt;").expect("the tab row");
        let browser = html.find(">Browser<").expect("the browser row");
        let gpu = html.find(">GPU Process<").expect("the gpu row");
        assert!(tab < browser && browser < gpu);
        // A title is the page's own, and is never taken as markup.
        assert!(!html.contains("<b>"));
        assert!(
            html.contains("Memory 800 MB · CPU 12.2%")
                || html.contains("Memory 800 MB · CPU 12.3%")
        );
        assert_eq!(html.matches("apply/end-task?back=system/tasks").count(), 2);
        assert!(html.contains(r#"value="2""#) && html.contains(r#"value="3""#));
        assert!(!html.contains(r#"value="1""#));
        // The total is the sum of the rows.
        assert!(html.contains("1.2 GB"));
    }

    #[test]
    fn an_empty_list_says_it_is_waiting_and_a_private_window_shows_nothing() {
        let mut snap = snap();
        assert!(page(&snap).contains("Waiting for the list"));
        snap.guest = true;
        snap.tasks = vec![task(2, "Tab: Secret", 800, 1.0, true)];
        let html = page(&snap);
        assert!(!html.contains("Secret"));
        assert!(html.contains("not shown in a private window"));
    }
}
