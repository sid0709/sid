//! The task manager: the memory Sid has in use, and each tab and part of it with what it takes,
//! to end where it can be ended. The rows are read about once a second while it is shown
//! (`window/tasks.rs`); a private window shows none, since the list covers every window.

use design_ui::Value;
use engine_cef::BrowserTask;
use gpui::{AnyElement, Context, prelude::*};

use super::super::{
    Look,
    forms::icon_button,
    parts::{card, plain, row},
    wire::set,
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::BrowserWindow,
};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.guest {
        return vec![
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t("The task manager is not shown in a private window"),
                    Some(
                        t("It lists the tabs of every window, which a private window keeps to itself.")
                            .into(),
                    ),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
    }
    let tasks = heaviest_first(&snap.tasks);
    let total: i64 = tasks.iter().map(|task| task.bytes.max(0)).sum();
    let mut rows = vec![row(
        tk,
        medium,
        t("Memory in use"),
        Some(
            t("Everything Sid has running: its tabs, extensions and helper processes together.")
                .into(),
        ),
        vec![Value::new(plain(tk), megabytes(total)).into_any_element()],
    )];
    if tasks.is_empty() {
        rows.push(row(
            tk,
            medium,
            t("Waiting for the list"),
            Some(t("Chromium has not reported its tasks yet.").into()),
            Vec::new(),
        ));
    }
    for (index, task) in tasks.into_iter().enumerate() {
        let usage = phrase(
            "Memory {} · CPU {}%",
            &[&megabytes(task.bytes), &format!("{:.1}", task.cpu.max(0.0))],
        );
        let end = task.can_end.then(|| {
            icon_button(
                tk,
                ("end-task", index),
                "xmark",
                set(cx, "end-task", task.id.to_string()),
            )
            .into_any_element()
        });
        rows.push(row(
            tk,
            medium,
            task.title.clone(),
            Some(usage.into()),
            end.into_iter().collect(),
        ));
    }
    vec![card(tk, rows).into_any_element()]
}

/// The tasks that weigh most first; the order of the rest does not jump about.
fn heaviest_first(tasks: &[BrowserTask]) -> Vec<&BrowserTask> {
    let mut tasks: Vec<&BrowserTask> = tasks.iter().collect();
    tasks.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.id.cmp(&b.id)));
    tasks
}

/// A size as the task manager shows it: whole megabytes below a gigabyte, one decimal above.
fn megabytes(bytes: i64) -> String {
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

    fn task(id: i64, title: &str, megabytes: i64, can_end: bool) -> BrowserTask {
        BrowserTask {
            id,
            title: title.into(),
            cpu: 1.0,
            bytes: megabytes * 1_048_576,
            can_end,
        }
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
    fn the_heaviest_task_comes_first_and_ties_keep_their_order() {
        let tasks = vec![
            task(3, "GPU Process", 100, true),
            task(1, "Browser", 300, false),
            task(2, "Tab: Example", 800, true),
            task(4, "Utility", 100, true),
        ];
        let order: Vec<i64> = heaviest_first(&tasks).iter().map(|task| task.id).collect();
        assert_eq!(order, [2, 1, 3, 4]);
    }
}
