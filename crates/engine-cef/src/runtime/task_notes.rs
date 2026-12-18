//! What the first reads of the tasks found, said once each in the diagnostics log, so that a run
//! in which the task manager or the card of a tab shows no number says why: whether Chromium gave
//! a task manager, how many tasks it listed and described, and how long after the first ask the
//! first memory came. Counts, kinds and sizes only, never a title, which is a page's.

use std::{cell::Cell, time::Instant};

use super::{page_tools::BrowserTask, task_info::TaskKind, task_watch};

/// The things said, each once in a run.
#[derive(Clone, Copy)]
enum Note {
    NoManager,
    Listed,
    ListedWithMemory,
    TabUnknown,
    TabWaiting,
    TabMeasured,
}

thread_local! {
    /// The notes that have been said, a bit for each.
    static SAID: Cell<u8> = const { Cell::new(0) };
    /// When the task manager was first asked for, from which the lines are timed.
    static ASKED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Says `text` (given the seconds since the first ask) unless `note` has been said in this run.
fn once(note: Note, text: impl FnOnce(f64) -> String) {
    let bit = 1u8 << note as u8;
    if SAID.get() & bit != 0 {
        return;
    }
    SAID.set(SAID.get() | bit);
    let seconds = ASKED
        .get()
        .map_or(0., |asked| asked.elapsed().as_secs_f64());
    crate::diagnostics::line("tasks", &text(seconds));
}

/// The task manager is being asked for: the first time starts the clock.
pub(super) fn asked() {
    if ASKED.get().is_none() {
        ASKED.set(Some(Instant::now()));
    }
}

/// Chromium gave no task manager to ask.
pub(super) fn no_manager() {
    once(Note::NoManager, |_| {
        "Chromium gave no task manager (not asked on the browser's thread, or not running)".into()
    });
}

/// A listing of the tasks: `listed` is how many Chromium named, `tasks` those it described.
pub(super) fn listing(listed: usize, tasks: &[BrowserTask]) {
    if listed == 0 {
        return;
    }
    once(Note::Listed, |seconds| listing_text(seconds, listed, tasks));
    let measured = tasks.iter().filter(|task| task.bytes > 0).count();
    if measured > 0 {
        once(Note::ListedWithMemory, |seconds| {
            format!(
                "{seconds:.1} s after the first ask: memory of {measured} of {} tasks is there",
                tasks.len()
            )
        });
    }
}

/// What the first listing says: the counts, and how many there are of each kind of task.
fn listing_text(seconds: f64, listed: usize, tasks: &[BrowserTask]) -> String {
    let measured = tasks.iter().filter(|task| task.bytes > 0).count();
    format!(
        "{seconds:.1} s after the first ask: {listed} tasks listed, {} described, {measured} \
         with memory ({})",
        tasks.len(),
        kinds(tasks)
    )
}

/// The read of the task of a tab's page, for its card: `memory` is what Chromium said, None when
/// it described no such task.
pub(super) fn tab(task: i64, memory: Option<i64>) {
    match memory {
        None => once(Note::TabUnknown, |seconds| {
            format!(
                "{seconds:.1} s after the first ask: Chromium describes no task for a tab's page \
                 (task {task})"
            )
        }),
        Some(bytes) if task_watch::measured(bytes).is_none() => {
            once(Note::TabWaiting, |seconds| {
                format!(
                    "{seconds:.1} s after the first ask: a tab's task {task} is described, its \
                     memory is not measured yet"
                )
            });
        }
        Some(bytes) => once(Note::TabMeasured, |seconds| {
            format!(
                "{seconds:.1} s after the first ask: a tab's task {task} takes {} MB",
                bytes / 1_048_576
            )
        }),
    }
}

/// How many tasks there are of each kind, for the kinds there are some of.
fn kinds(tasks: &[BrowserTask]) -> String {
    const KINDS: [(&str, TaskKind); 7] = [
        ("browser", TaskKind::Browser),
        ("gpu", TaskKind::Gpu),
        ("utility", TaskKind::Utility),
        ("renderer", TaskKind::Renderer),
        ("extension", TaskKind::Extension),
        ("worker", TaskKind::Worker),
        ("other", TaskKind::Other),
    ];
    KINDS
        .iter()
        .filter_map(|(name, kind)| {
            let count = tasks.iter().filter(|task| task.kind == *kind).count();
            (count > 0).then(|| format!("{name} {count}"))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(kind: TaskKind, bytes: i64) -> BrowserTask {
        BrowserTask {
            id: 1,
            title: "Tab: a page that is private".into(),
            kind,
            cpu: 0.,
            bytes,
            can_end: false,
        }
    }

    #[test]
    fn the_kinds_are_counted_and_the_ones_there_are_none_of_are_left_out() {
        let tasks = [
            task(TaskKind::Renderer, 1),
            task(TaskKind::Renderer, -1),
            task(TaskKind::Gpu, 1),
        ];
        assert_eq!(kinds(&tasks), "gpu 1, renderer 2");
        assert_eq!(kinds(&[]), "");
    }

    #[test]
    fn a_note_is_said_once() {
        let mut said = 0;
        for _ in 0..3 {
            once(Note::Listed, |_| {
                said += 1;
                String::new()
            });
        }
        assert_eq!(said, 1);
        once(Note::NoManager, |_| {
            said += 1;
            String::new()
        });
        assert_eq!(said, 2);
    }

    #[test]
    fn each_kind_of_note_has_a_bit_of_its_own() {
        let notes = [
            Note::NoManager,
            Note::Listed,
            Note::ListedWithMemory,
            Note::TabUnknown,
            Note::TabWaiting,
            Note::TabMeasured,
        ];
        let bits = notes.iter().fold(0u8, |bits, note| bits | 1 << *note as u8);
        assert_eq!(bits.count_ones() as usize, notes.len());
    }

    #[test]
    fn the_first_listing_says_counts_and_kinds_and_no_title() {
        let tasks = [task(TaskKind::Renderer, 640), task(TaskKind::Gpu, -1)];
        let line = listing_text(1.5, 3, &tasks);
        assert_eq!(
            line,
            "1.5 s after the first ask: 3 tasks listed, 2 described, 1 with memory \
             (gpu 1, renderer 1)"
        );
        assert!(!line.contains("private"), "{line}");
    }
}
