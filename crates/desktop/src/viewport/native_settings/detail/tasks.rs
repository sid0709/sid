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
    memory_size::megabytes,
    pages::PageSnapshot,
    window::BrowserWindow,
};

/// What stands for a memory that Chromium has not measured yet, in the moment after it starts.
const UNMEASURED: &str = "—";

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
    let mut rows = vec![row(
        tk,
        medium,
        t("Memory in use"),
        Some(
            t("Everything Sid has running: its tabs, extensions and helper processes together.")
                .into(),
        ),
        vec![Value::new(plain(tk), total_text(&tasks)).into_any_element()],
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
            &[
                &memory_text(task.bytes),
                &format!("{:.1}", task.cpu.max(0.0)),
            ],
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

/// A task's memory, or a dash until Chromium has measured it (`BrowserTask::bytes` is below zero).
fn memory_text(bytes: i64) -> String {
    if bytes < 0 {
        UNMEASURED.to_owned()
    } else {
        megabytes(bytes)
    }
}

/// What the tasks take together: a dash until Chromium has measured any of them.
fn total_text(tasks: &[&BrowserTask]) -> String {
    if tasks.iter().all(|task| task.bytes < 0) {
        UNMEASURED.to_owned()
    } else {
        megabytes(tasks.iter().map(|task| task.bytes.max(0)).sum())
    }
}

#[cfg(test)]
mod tests {
    use engine_cef::TaskKind;

    use super::*;

    fn task(id: i64, title: &str, megabytes: i64, can_end: bool) -> BrowserTask {
        BrowserTask {
            id,
            title: title.into(),
            kind: TaskKind::Renderer,
            cpu: 1.0,
            bytes: megabytes * 1_048_576,
            can_end,
        }
    }

    #[test]
    fn memory_not_measured_yet_reads_as_a_dash() {
        assert_eq!(memory_text(-1), "—");
        assert_eq!(memory_text(150 * 1_048_576), "150 MB");
    }

    #[test]
    fn the_total_is_a_dash_until_a_task_is_measured_and_counts_the_measured_after() {
        let unmeasured = BrowserTask {
            bytes: -1,
            ..task(1, "Browser", 0, false)
        };
        let measured = task(2, "Tab: Example", 200, true);
        assert_eq!(total_text(&[]), "—");
        assert_eq!(total_text(&[&unmeasured]), "—");
        assert_eq!(total_text(&[&unmeasured, &measured]), "200 MB");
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
