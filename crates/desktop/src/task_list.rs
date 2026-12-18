//! The rows of the task manager, as Chrome's task manager lists what Chromium reports: one
//! category at a time, narrowed by what is typed, in the order of the column the person chose, with
//! the tasks of one process kept together and the numbers of the process told once, on the first
//! of them.
//!
//! The page of Settings and the popup both draw from here, so that they list the same rows.

use std::cmp::Ordering;

use engine_cef::{BrowserTask, TaskKind};

use crate::{locale::t, memory_size::format_bytes};

/// What stands for a number that Chromium has not measured yet.
pub(crate) const UNMEASURED: &str = "—";

/// Which tasks are listed: Chrome's three tabs of its task manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Category {
    /// The tabs and extensions, and what runs for them.
    #[default]
    Pages,
    /// The browser's own processes: Sid itself, graphics, the helpers.
    Browser,
    All,
}

impl Category {
    pub(crate) const EVERY: [Self; 3] = [Self::Pages, Self::Browser, Self::All];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Pages => t("Tabs & extensions"),
            Self::Browser => t("Browser"),
            Self::All => t("All tasks"),
        }
    }

    fn keeps(self, task: &BrowserTask) -> bool {
        match self {
            Self::Pages => task.kind.in_pages(),
            Self::Browser => !task.kind.in_pages(),
            Self::All => true,
        }
    }
}

/// A column the rows can be put in the order of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Column {
    Task,
    Memory,
    Cpu,
}

impl Column {
    /// Whether a first press on the column's head puts the smallest first: the names from A, but
    /// the heaviest and busiest first.
    fn starts_ascending(self) -> bool {
        self == Self::Task
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sort {
    pub(crate) column: Column,
    pub(crate) ascending: bool,
}

/// What a press on the head of `column` makes of the sort, as Chrome's table does: the column's
/// own order, then the reverse of it, then none (the order Chromium lists them in).
pub(crate) fn toggled(sort: Option<Sort>, column: Column) -> Option<Sort> {
    match sort {
        Some(now) if now.column == column => (now.ascending == column.starts_ascending())
            .then_some(Sort {
                column,
                ascending: !now.ascending,
            }),
        _ => Some(Sort {
            column,
            ascending: column.starts_ascending(),
        }),
    }
}

/// A task as a row of the list.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row<'a> {
    pub(crate) task: &'a BrowserTask,
    /// Whether it is the first of the tasks in its process that are listed: the memory and the
    /// processor use are those of the process, and are told on this one only.
    pub(crate) leads: bool,
}

/// What the icon in front of a task stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// The page of a tab: the tab's own icon.
    Tab,
    Extension,
    /// The other parts of a page: its frames and workers.
    Frame,
    /// What the browser itself runs.
    Browser,
}

/// The icon of a task of `kind`, which is the page of a tab when `of_tab`.
pub(crate) fn mark(kind: TaskKind, of_tab: bool) -> Mark {
    match kind {
        _ if of_tab => Mark::Tab,
        TaskKind::Extension => Mark::Extension,
        TaskKind::Renderer | TaskKind::Worker => Mark::Frame,
        TaskKind::Browser | TaskKind::Gpu | TaskKind::Utility | TaskKind::Other => Mark::Browser,
    }
}

/// The rows to list: the tasks of `category` whose process has a task with `search` in its title
/// (all of them while nothing is searched for), in the order of `sort`.
pub(crate) fn rows<'a>(
    tasks: &'a [BrowserTask],
    category: Category,
    search: &str,
    sort: Option<Sort>,
) -> Vec<Row<'a>> {
    let mut processes: Vec<Vec<&BrowserTask>> = Vec::new();
    for task in tasks.iter().filter(|task| category.keeps(task)) {
        match processes.last_mut() {
            Some(process)
                if process
                    .last()
                    .is_some_and(|last| shares_process(last, task)) =>
            {
                process.push(task)
            }
            _ => processes.push(vec![task]),
        }
    }
    let query = search.trim().to_lowercase();
    if !query.is_empty() {
        processes.retain(|process| {
            process
                .iter()
                .any(|task| task.title.to_lowercase().contains(&query))
        });
    }
    if let Some(sort) = sort {
        // The processes are put in order by their first task, and their tasks stay together; a
        // stable sort leaves processes that are alike as Chromium lists them.
        processes.sort_by(|a, b| compare(a[0], b[0], sort));
    }
    processes
        .into_iter()
        .flat_map(|process| {
            process.into_iter().enumerate().map(|(index, task)| Row {
                task,
                leads: index == 0,
            })
        })
        .collect()
}

/// Whether `b`, listed right after `a`, is in the same process.
///
/// Chromium does not say which process a task is in, but it lists the tasks of one process
/// together, and each of them has the memory and the processor use of the process, which two
/// processes do not have to the byte. Only tabs, extensions and their workers share a process:
/// the browser, the GPU and every helper have one to themselves. A process that has not been
/// measured has nothing to tell its tasks apart by, so each is taken for one.
fn shares_process(a: &BrowserTask, b: &BrowserTask) -> bool {
    a.kind.in_pages()
        && b.kind.in_pages()
        && a.bytes >= 0
        && a.bytes == b.bytes
        && a.cpu.to_bits() == b.cpu.to_bits()
}

fn compare(a: &BrowserTask, b: &BrowserTask, sort: Sort) -> Ordering {
    let order = match sort.column {
        Column::Task => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
        Column::Cpu => a.cpu.total_cmp(&b.cpu),
        // What has not been measured goes last, whichever way the column runs.
        Column::Memory => {
            return (a.bytes < 0)
                .cmp(&(b.bytes < 0))
                .then_with(|| directed(a.bytes.cmp(&b.bytes), sort.ascending));
        }
    };
    directed(order, sort.ascending)
}

fn directed(order: Ordering, ascending: bool) -> Ordering {
    if ascending { order } else { order.reverse() }
}

/// What the rows take together, each process counted once. None until any is measured.
pub(crate) fn total_bytes(rows: &[Row<'_>]) -> Option<i64> {
    let mut total = None;
    for row in rows.iter().filter(|row| row.leads && row.task.bytes >= 0) {
        *total.get_or_insert(0) += row.task.bytes;
    }
    total
}

/// A task's memory as the list tells it, or a dash until Chromium has measured it.
pub(crate) fn memory_text(bytes: i64) -> String {
    if bytes < 0 {
        UNMEASURED.to_owned()
    } else {
        format_bytes(bytes)
    }
}

/// A task's processor use as the list tells it: Chrome's number with a decimal, 100 being one
/// processor. A dash while its memory is not measured, which is while Chromium has not looked at
/// the process yet.
pub(crate) fn cpu_text(task: &BrowserTask) -> String {
    if task.bytes < 0 {
        UNMEASURED.to_owned()
    } else {
        format!("{:.1}", task.cpu.max(0.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: i64 = 1 << 20;

    fn task(id: i64, title: &str, kind: TaskKind, megabytes: i64, cpu: f64) -> BrowserTask {
        BrowserTask {
            id,
            title: title.into(),
            kind,
            cpu,
            bytes: if megabytes < 0 { -1 } else { megabytes * MIB },
            can_end: kind != TaskKind::Browser,
        }
    }

    /// What Chromium lists for a browser with two tabs in one process and a third in another, an
    /// extension, a helper, the GPU and the browser.
    fn listed() -> Vec<BrowserTask> {
        vec![
            task(1, "Browser", TaskKind::Browser, 300, 4.0),
            task(2, "GPU Process", TaskKind::Gpu, 120, 1.5),
            task(3, "Utility: Network Service", TaskKind::Utility, 40, 0.2),
            task(4, "Tab: Hacker News", TaskKind::Renderer, 200, 6.0),
            task(5, "Tab: Hacker News comments", TaskKind::Renderer, 200, 6.0),
            task(6, "Tab: Figma", TaskKind::Renderer, 650, 12.2),
            task(7, "Extension: uBlock", TaskKind::Extension, 60, 0.1),
        ]
    }

    fn ids(rows: &[Row<'_>]) -> Vec<i64> {
        rows.iter().map(|row| row.task.id).collect()
    }

    #[test]
    fn a_category_lists_its_own_tasks() {
        let tasks = listed();
        assert_eq!(ids(&rows(&tasks, Category::Pages, "", None)), [4, 5, 6, 7]);
        assert_eq!(ids(&rows(&tasks, Category::Browser, "", None)), [1, 2, 3]);
        assert_eq!(
            ids(&rows(&tasks, Category::All, "", None)),
            [1, 2, 3, 4, 5, 6, 7]
        );
    }

    #[test]
    fn the_numbers_of_a_process_are_told_on_its_first_task() {
        let tasks = listed();
        let rows = rows(&tasks, Category::All, "", None);
        let leads: Vec<bool> = rows.iter().map(|row| row.leads).collect();
        // The two tabs of one process are the fourth and fifth rows.
        assert_eq!(leads, [true, true, true, true, false, true, true]);
    }

    #[test]
    fn helpers_with_the_same_numbers_are_still_each_a_process() {
        let tasks = vec![
            task(1, "Utility: Audio", TaskKind::Utility, 20, 0.0),
            task(2, "Utility: Storage", TaskKind::Utility, 20, 0.0),
        ];
        assert!(
            rows(&tasks, Category::All, "", None)
                .iter()
                .all(|row| row.leads)
        );
    }

    #[test]
    fn tasks_not_measured_yet_are_each_a_process() {
        let tasks = vec![
            task(1, "Tab: A", TaskKind::Renderer, -1, 0.0),
            task(2, "Tab: B", TaskKind::Renderer, -1, 0.0),
        ];
        assert!(
            rows(&tasks, Category::Pages, "", None)
                .iter()
                .all(|row| row.leads)
        );
    }

    #[test]
    fn a_search_keeps_the_whole_process_of_what_it_finds() {
        let tasks = listed();
        // "comments" is in the title of the fifth task only, and its process has the fourth.
        assert_eq!(ids(&rows(&tasks, Category::All, "COMMENTS", None)), [4, 5]);
        assert_eq!(ids(&rows(&tasks, Category::Pages, "  figma ", None)), [6]);
        assert!(rows(&tasks, Category::Browser, "figma", None).is_empty());
        assert!(rows(&tasks, Category::All, "nothing like this", None).is_empty());
    }

    #[test]
    fn a_column_puts_the_processes_in_order_and_keeps_their_tasks_together() {
        let tasks = listed();
        let by = |column, ascending| {
            ids(&rows(
                &tasks,
                Category::All,
                "",
                Some(Sort { column, ascending }),
            ))
        };
        // Heaviest first: the Figma tab, the browser, the two tabs of one process, and so on.
        assert_eq!(by(Column::Memory, false), [6, 1, 4, 5, 2, 7, 3]);
        assert_eq!(by(Column::Memory, true), [3, 7, 2, 4, 5, 1, 6]);
        assert_eq!(by(Column::Cpu, false), [6, 4, 5, 1, 2, 3, 7]);
        assert_eq!(by(Column::Task, true), [1, 7, 2, 6, 4, 5, 3]);
    }

    #[test]
    fn what_is_not_measured_goes_last_whichever_way_memory_runs() {
        let tasks = vec![
            task(1, "A", TaskKind::Browser, -1, 0.0),
            task(2, "B", TaskKind::Gpu, 10, 0.0),
            task(3, "C", TaskKind::Utility, 20, 0.0),
        ];
        let by = |ascending| {
            ids(&rows(
                &tasks,
                Category::All,
                "",
                Some(Sort {
                    column: Column::Memory,
                    ascending,
                }),
            ))
        };
        assert_eq!(by(false), [3, 2, 1]);
        assert_eq!(by(true), [2, 3, 1]);
    }

    #[test]
    fn processes_that_tie_stay_as_chromium_lists_them() {
        let tasks = vec![
            task(1, "A", TaskKind::Browser, 10, 1.0),
            task(2, "B", TaskKind::Gpu, 10, 1.0),
            task(3, "C", TaskKind::Utility, 10, 1.0),
        ];
        let sort = Some(Sort {
            column: Column::Cpu,
            ascending: false,
        });
        assert_eq!(ids(&rows(&tasks, Category::All, "", sort)), [1, 2, 3]);
    }

    #[test]
    fn presses_on_a_head_go_through_its_orders_and_then_to_none() {
        // The names start from A; memory and processor use from the most.
        let task = toggled(None, Column::Task);
        assert_eq!(
            task,
            Some(Sort {
                column: Column::Task,
                ascending: true
            })
        );
        let task = toggled(task, Column::Task);
        assert_eq!(task.map(|sort| sort.ascending), Some(false));
        assert_eq!(toggled(task, Column::Task), None);

        let memory = toggled(None, Column::Memory);
        assert_eq!(memory.map(|sort| sort.ascending), Some(false));
        let memory = toggled(memory, Column::Memory);
        assert_eq!(memory.map(|sort| sort.ascending), Some(true));
        assert_eq!(toggled(memory, Column::Memory), None);

        // Another column starts over in its own order.
        assert_eq!(
            toggled(memory, Column::Cpu),
            Some(Sort {
                column: Column::Cpu,
                ascending: false
            })
        );
    }

    #[test]
    fn the_total_counts_each_process_once_and_is_none_until_one_is_measured() {
        let tasks = listed();
        let all = rows(&tasks, Category::All, "", None);
        // 300 + 120 + 40 + 200 (once) + 650 + 60.
        assert_eq!(total_bytes(&all), Some(1370 * MIB));
        let unmeasured = vec![task(1, "Tab: A", TaskKind::Renderer, -1, 0.0)];
        assert_eq!(
            total_bytes(&rows(&unmeasured, Category::All, "", None)),
            None
        );
        assert_eq!(total_bytes(&[]), None);
    }

    #[test]
    fn a_number_not_measured_yet_reads_as_a_dash() {
        let waiting = task(1, "Tab: A", TaskKind::Renderer, -1, 0.0);
        let measured = task(2, "Tab: B", TaskKind::Renderer, 646, 12.24);
        assert_eq!(memory_text(waiting.bytes), "—");
        assert_eq!(cpu_text(&waiting), "—");
        assert_eq!(memory_text(measured.bytes), "646 MB");
        assert_eq!(cpu_text(&measured), "12.2");
    }

    #[test]
    fn an_icon_stands_for_the_tab_the_extension_the_frame_or_the_browser() {
        assert_eq!(mark(TaskKind::Renderer, true), Mark::Tab);
        assert_eq!(mark(TaskKind::Renderer, false), Mark::Frame);
        assert_eq!(mark(TaskKind::Worker, false), Mark::Frame);
        assert_eq!(mark(TaskKind::Extension, false), Mark::Extension);
        for kind in [
            TaskKind::Browser,
            TaskKind::Gpu,
            TaskKind::Utility,
            TaskKind::Other,
        ] {
            assert_eq!(mark(kind, false), Mark::Browser, "{kind:?}");
        }
    }
}
