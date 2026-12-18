//! The task manager: the memory Sid has in use, and each tab and part of it with what it takes,
//! to end where it can be ended. The rows are read about once a second while it is shown
//! (`window/tasks.rs`); a private window shows none, since the list covers every window. The
//! rows are those of the task manager's dialog (`task_list`): a process counted once.

use design_ui::Value;
use gpui::{AnyElement, Context, prelude::*};

use super::super::{
    Look,
    forms::icon_button,
    parts::{card, plain, row},
    wire::set,
};
use crate::{
    locale::{phrase, t},
    memory_size::format_bytes,
    pages::PageSnapshot,
    task_list::{self, Category, Column, Row, Sort, UNMEASURED},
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
    for (index, listed) in tasks.iter().enumerate() {
        let task = listed.task;
        // The memory and the processor use are a process's: they are told on its first task.
        let usage = listed.leads.then(|| {
            if task.bytes < 0 {
                t("Not measured yet").into()
            } else {
                phrase(
                    "Memory {} · CPU {}%",
                    &[&format_bytes(task.bytes), &task_list::cpu_text(task)],
                )
                .into()
            }
        });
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
            usage,
            end.into_iter().collect(),
        ));
    }
    vec![card(tk, rows).into_any_element()]
}

/// The tasks whose process weighs most first; the order of the rest does not jump about.
fn heaviest_first(tasks: &[engine_cef::BrowserTask]) -> Vec<Row<'_>> {
    task_list::rows(
        tasks,
        Category::All,
        "",
        Some(Sort {
            column: Column::Memory,
            ascending: false,
        }),
    )
}

/// What the tasks take together, each process once: a dash until Chromium has measured any.
fn total_text(tasks: &[Row<'_>]) -> String {
    task_list::total_bytes(tasks).map_or_else(|| UNMEASURED.to_owned(), format_bytes)
}

#[cfg(test)]
mod tests {
    use engine_cef::{BrowserTask, TaskKind};

    use super::*;

    const MIB: i64 = 1 << 20;

    fn task(id: i64, title: &str, kind: TaskKind, megabytes: i64) -> BrowserTask {
        BrowserTask {
            id,
            title: title.into(),
            kind,
            cpu: 1.0,
            bytes: if megabytes < 0 { -1 } else { megabytes * MIB },
            can_end: kind != TaskKind::Browser,
        }
    }

    #[test]
    fn the_total_is_a_dash_until_a_task_is_measured_and_counts_the_measured_after() {
        let tasks = vec![task(1, "Browser", TaskKind::Browser, -1)];
        assert_eq!(total_text(&heaviest_first(&tasks)), "—");
        assert_eq!(total_text(&[]), "—");
        let tasks = vec![
            task(1, "Browser", TaskKind::Browser, -1),
            task(2, "Tab: Example", TaskKind::Renderer, 200),
        ];
        assert_eq!(total_text(&heaviest_first(&tasks)), "200 MB");
    }

    #[test]
    fn a_process_shared_by_two_tabs_counts_once_in_the_total() {
        let tasks = vec![
            task(1, "Tab: A", TaskKind::Renderer, 200),
            task(2, "Tab: B", TaskKind::Renderer, 200),
            task(3, "GPU Process", TaskKind::Gpu, 100),
        ];
        assert_eq!(total_text(&heaviest_first(&tasks)), "300 MB");
    }

    #[test]
    fn the_heaviest_task_comes_first_and_ties_keep_their_order() {
        let tasks = vec![
            task(3, "GPU Process", TaskKind::Gpu, 100),
            task(1, "Browser", TaskKind::Browser, 300),
            task(2, "Tab: Example", TaskKind::Renderer, 800),
            task(4, "Utility", TaskKind::Utility, 100),
        ];
        let order: Vec<i64> = heaviest_first(&tasks)
            .iter()
            .map(|listed| listed.task.id)
            .collect();
        assert_eq!(order, [2, 1, 3, 4]);
    }
}
