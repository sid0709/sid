//! Bench mode: a Sid that the benchmark's runner starts (`bench/sid_runner.py`) does one task in its agent panel, writes
//! how it went to the file the task names, and quits.
//!
//! Only an owned Sid does this: `SID_BENCH_TASK` names the task's file, and it is read only with `SID_AUTOMATION=1` and a
//! data folder of its own (`browser_core::automation`), so the person's own profile never runs one.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use gpui::{App, AsyncApp, Timer, WindowHandle};
use serde::{Deserialize, Serialize};
use sid_harness::mission::{AskAnswer, AskId, How, Intent, RunState};

use crate::{agent_settings::AgentHub, window::BrowserWindow};

const TASK: &str = "SID_BENCH_TASK";
const EVERY: Duration = Duration::from_secs(1);
/// How long Sid has to open its window.
const WINDOW: Duration = Duration::from_secs(60);
/// What the window and its first page are given before the task is typed.
const SETTLE: Duration = Duration::from_secs(5);
/// How long a run may take to begin, and a stopped one to end.
const BEGIN: Duration = Duration::from_secs(60);
const STOPPING: Duration = Duration::from_secs(30);
/// How many times a run may hand the page over before it is stopped: it is told each time that nobody comes.
const HANDS: u32 = 3;
const NOBODY: &str = "I am away and cannot do anything on the page. Leave this page's check or sign-in alone, get what \
     you need elsewhere, or finish with what you have and say what is missing.";

/// What the runner asks for.
#[derive(Deserialize)]
struct Task {
    task: String,
    /// The file the outcome is written to.
    out: PathBuf,
    /// The time the benchmark gives the task, when it says so.
    #[serde(default)]
    minutes: Option<f64>,
}

/// How the task went, as the runner of the harness's own benchmark tells it.
#[derive(Debug, PartialEq, Serialize)]
struct Outcome {
    answer: String,
    done: bool,
    /// Why it was not: `time`, `hands` or `ended`.
    cut: &'static str,
    seconds: f64,
    cost: f64,
    /// The run's folder, with a folder of records for each of its parts.
    folder: Option<PathBuf>,
}

/// How the agent of the chat on screen stands (`sidebar/bench.rs`).
pub(crate) struct Standing {
    pub(crate) run: RunState,
    /// How the last run ended and its last words; none while one goes on, or before the first.
    pub(crate) ended: Option<(How, String)>,
    /// The open questions, each with whether it asks for a yes or no.
    pub(crate) asks: Vec<(AskId, bool)>,
    pub(crate) cost: f64,
}

#[derive(Debug, PartialEq)]
enum Next {
    Wait,
    Tell(Intent),
    Finish,
}

/// What an absent person does while the run goes on: says no, skips, says they are away, and stops it when its time or
/// their patience runs out.
struct Watch {
    began: Instant,
    limit: Option<Duration>,
    worked: bool,
    hands: u32,
    spoke: Option<Instant>,
    stopped: Option<Instant>,
    cut: &'static str,
}

impl Watch {
    fn new(began: Instant, limit: Option<Duration>) -> Self {
        Self {
            began,
            limit,
            worked: false,
            hands: 0,
            spoke: None,
            stopped: None,
            cut: "",
        }
    }

    fn next(&mut self, standing: &Standing, now: Instant) -> Next {
        let idle = standing.run == RunState::Idle;
        self.worked |= !idle;
        if let Some(stopped) = self.stopped {
            return if idle || now.duration_since(stopped) > STOPPING {
                Next::Finish
            } else {
                Next::Wait
            };
        }
        if idle {
            // A run that ended leaves its ending; one that never began leaves none.
            let never = !self.worked && now.duration_since(self.began) > BEGIN;
            return if standing.ended.is_some() || never {
                Next::Finish
            } else {
                Next::Wait
            };
        }
        if self
            .limit
            .is_some_and(|limit| now.duration_since(self.began) >= limit)
        {
            return self.stop("time", now);
        }
        if let Some((ask, decision)) = standing.asks.first() {
            let ask = ask.clone();
            // Leave to do what cannot be taken back is not given; a detail is not known.
            return Next::Tell(if *decision {
                let answer = AskAnswer::Decision {
                    allow: false,
                    said: "No".into(),
                };
                Intent::Answer { ask, answer }
            } else {
                Intent::Skip { ask }
            });
        }
        let waiting = matches!(standing.run, RunState::Handoff { .. })
            && self
                .spoke
                .is_none_or(|spoke| now.duration_since(spoke) > SETTLE);
        if !waiting {
            return Next::Wait;
        }
        self.hands += 1;
        if self.hands > HANDS {
            return self.stop("hands", now);
        }
        self.spoke = Some(now);
        Next::Tell(Intent::Type {
            text: NOBODY.into(),
        })
    }

    fn stop(&mut self, cut: &'static str, now: Instant) -> Next {
        self.cut = cut;
        self.stopped = Some(now);
        Next::Tell(Intent::Stop)
    }

    fn outcome(&self, standing: &Standing, seconds: f64, runs: &Path) -> Outcome {
        let done = self.cut.is_empty() && matches!(standing.ended, Some((How::Done, _)));
        let cut = match (done, self.cut) {
            (true, _) => "",
            (false, "") => "ended",
            (false, cut) => cut,
        };
        Outcome {
            answer: standing
                .ended
                .as_ref()
                .map(|(_, text)| text.clone())
                .unwrap_or_default(),
            done,
            cut,
            seconds,
            cost: standing.cost,
            folder: newest(runs),
        }
    }
}

/// The last run's folder: they are named by the time they began, and this Sid's data folder holds only its own.
fn newest(runs: &Path) -> Option<PathBuf> {
    fs::read_dir(runs)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .max()
}

fn task_file(automation: bool, named: Option<OsString>) -> Option<PathBuf> {
    named
        .filter(|path| automation && !path.is_empty())
        .map(PathBuf::from)
}

/// How many tasks this Sid may carry at once, when it was started for a benchmark.
pub(crate) fn slots() -> Option<usize> {
    requested().map(|_| together::SLOTS)
}

/// The task's file, when this Sid was started for a benchmark.
pub(crate) fn requested() -> Option<PathBuf> {
    task_file(browser_core::automation(), std::env::var_os(TASK))
}

/// Does the task this Sid was started for, if any, then quits it.
pub(super) fn start(cx: &mut App) {
    let Some(path) = requested() else {
        return;
    };
    cx.spawn(async move |cx| {
        if let Err(error) = drive(&path, cx).await {
            eprintln!("Sid bench: {error}");
        }
        let _ = cx.update(|cx| super::request_quit(cx));
    })
    .detach();
}

async fn drive(path: &Path, cx: &mut AsyncApp) -> Result<(), String> {
    let began = Instant::now();
    let text = fs::read(path).map_err(|error| format!("the task cannot be read: {error}"))?;
    let no_task = |error| format!("the task is no task: {error}");
    let asked: serde_json::Value = serde_json::from_slice(&text).map_err(no_task)?;
    let window = browser_window(cx).await?;
    Timer::after(SETTLE).await;
    let gone = |error| format!("the window is gone: {error}");
    let runs = cx
        .update(|cx| cx.global::<AgentHub>().runs_folder())
        .map_err(gone)?;
    if asked.get("tasks").is_some() {
        let batch = serde_json::from_value(asked).map_err(no_task)?;
        return together::drive(batch, window, runs, cx).await;
    }
    let task: Task = serde_json::from_value(asked).map_err(no_task)?;
    let started = window
        .update(cx, |view, _, cx| view.bench_begin(task.task.clone(), cx))
        .map_err(gone)?;
    if let Err(why) = started {
        let outcome = Outcome {
            answer: why,
            done: false,
            cut: "ended",
            seconds: began.elapsed().as_secs_f64(),
            cost: 0.,
            folder: None,
        };
        return write(&task.out, &outcome);
    }
    let limit = task
        .minutes
        .filter(|minutes| *minutes > 0.)
        .map(|minutes| Duration::from_secs_f64(minutes * 60.));
    let mut watch = Watch::new(Instant::now(), limit);
    loop {
        Timer::after(EVERY).await;
        let standing = window
            .update(cx, |view, _, _| view.bench_standing())
            .map_err(gone)?;
        match watch.next(&standing, Instant::now()) {
            Next::Wait => {}
            Next::Tell(intent) => window
                .update(cx, |view, _, cx| view.bench_intent(intent, cx))
                .map_err(gone)?,
            Next::Finish => {
                let seconds = began.elapsed().as_secs_f64();
                return write(&task.out, &watch.outcome(&standing, seconds, &runs));
            }
        }
    }
}

async fn browser_window(cx: &mut AsyncApp) -> Result<WindowHandle<BrowserWindow>, String> {
    let until = Instant::now() + WINDOW;
    loop {
        let found = cx
            .update(|cx| {
                cx.windows()
                    .into_iter()
                    .find_map(|handle| handle.downcast::<BrowserWindow>())
            })
            .map_err(|error| format!("Sid is quitting: {error}"))?;
        if let Some(window) = found {
            return Ok(window);
        }
        if Instant::now() > until {
            return Err("Sid opened no window.".into());
        }
        Timer::after(EVERY).await;
    }
}

/// Written beside and moved over, so that a stop in the middle leaves no half of it.
fn write(out: &Path, outcome: &impl Serialize) -> Result<(), String> {
    let beside = out.with_extension("writing");
    serde_json::to_vec(outcome)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            fs::write(&beside, text)
                .and_then(|()| fs::rename(&beside, out))
                .map_err(|error| error.to_string())
        })
        .map_err(|error| format!("the outcome cannot be written: {error}"))
}

#[cfg(test)]
mod tests;
mod together;
