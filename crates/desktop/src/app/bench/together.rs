//! Several tasks at once in one window: a tab and its chat for each, so that the agents of one Sid work side by side.
//! Each task has its own time and its own absent person; the next begins when one ends.

use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use gpui::{AsyncApp, Timer, WindowHandle};
use serde::{Deserialize, Serialize};

use super::{EVERY, Next, Outcome, Task, Watch, write};
use crate::window::BrowserWindow;

/// The most tasks one Sid carries at once.
pub(crate) const SLOTS: usize = 10;
/// What a new tab is given before the next task is typed.
const APART: Duration = Duration::from_secs(2);

/// What the runner asks for when one Sid is to do several tasks.
#[derive(Deserialize)]
pub(super) struct Batch {
    at_once: usize,
    tasks: Vec<Task>,
}

/// An outcome, with the chat the task had: the files made for it are kept under that name.
#[derive(Serialize)]
struct Told {
    #[serde(flatten)]
    outcome: Outcome,
    chat: Option<String>,
}

struct Going {
    serial: u64,
    task: Task,
    watch: Watch,
    began: Instant,
}

/// The newest run record that holds this task's words: with several chats, the newest folder alone says nothing.
fn folder_of(runs: &Path, task: &str) -> Option<PathBuf> {
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let start: String = words(task).chars().take(200).collect();
    fs::read_dir(runs)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            fs::read_to_string(path.join("task.md")).is_ok_and(|kept| words(&kept).contains(&start))
        })
        .max()
}

pub(super) async fn drive(
    batch: Batch,
    window: WindowHandle<BrowserWindow>,
    runs: PathBuf,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let gone = |error| format!("the window is gone: {error}");
    let at_once = batch.at_once.clamp(1, SLOTS);
    let mut waiting = VecDeque::from(batch.tasks);
    let mut going: Vec<Going> = Vec::new();
    let mut first = true;
    while !waiting.is_empty() || !going.is_empty() {
        while going.len() < at_once {
            let Some(task) = waiting.pop_front() else {
                break;
            };
            let began = Instant::now();
            let started = window
                .update(cx, |view, window, cx| {
                    if !first {
                        view.new_tab(window, cx);
                    }
                    view.bench_begin(task.task.clone(), cx)
                        .map(|()| view.bench_serial())
                })
                .map_err(gone)?;
            first = false;
            match started {
                Ok(serial) => {
                    let limit = task
                        .minutes
                        .filter(|minutes| *minutes > 0.)
                        .map(|minutes| Duration::from_secs_f64(minutes * 60.));
                    let watch = Watch::new(Instant::now(), limit);
                    going.push(Going {
                        serial,
                        task,
                        watch,
                        began,
                    });
                }
                Err(why) => {
                    let outcome = Outcome {
                        answer: why,
                        done: false,
                        cut: "ended",
                        seconds: began.elapsed().as_secs_f64(),
                        cost: 0.,
                        folder: None,
                    };
                    write(
                        &task.out,
                        &Told {
                            outcome,
                            chat: None,
                        },
                    )?;
                }
            }
            Timer::after(APART).await;
        }
        Timer::after(EVERY).await;
        let mut at = 0;
        while at < going.len() {
            let serial = going[at].serial;
            let found = window
                .update(cx, |view, _, _| {
                    view.with_chat(serial, |view| (view.bench_standing(), view.bench_chat()))
                })
                .map_err(gone)?;
            let Some((standing, chat)) = found else {
                return Err("A task's chat is gone.".into());
            };
            let one = &mut going[at];
            match one.watch.next(&standing, Instant::now()) {
                Next::Wait => at += 1,
                Next::Tell(intent) => {
                    window
                        .update(cx, |view, _, cx| {
                            view.with_chat(serial, |view| view.bench_tell(intent, cx));
                        })
                        .map_err(gone)?;
                    at += 1;
                }
                Next::Finish => {
                    let seconds = one.began.elapsed().as_secs_f64();
                    let mut outcome = one.watch.outcome(&standing, seconds, &runs);
                    outcome.folder = folder_of(&runs, &one.task.task);
                    write(&one.task.out, &Told { outcome, chat })?;
                    going.remove(at);
                }
            }
        }
    }
    Ok(())
}
