//! Starting the plan's program and waiting for it: what goes in on its input, what comes out, a
//! time limit, and a limit on how many run at once.

use std::{
    cell::RefCell,
    ffi::OsString,
    fmt,
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use super::find;

thread_local! {
    /// What stops the calls this thread makes: the Stop of the run whose model the thread asks
    /// (`sidebar/agent/watch.rs`).
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// The calls this thread makes from now on end, their program killed, once `stop` is set: a run's
/// Stop ends the call it was waiting for, and the place it held among the calls running at once.
pub(crate) fn stop_calls_with(stop: Arc<AtomicBool>) {
    STOP.with(|slot| *slot.borrow_mut() = Some(stop));
}

fn stop_asked() -> bool {
    STOP.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|stop| stop.load(Ordering::Acquire))
    })
}

/// How often a call that waits for a place looks for a Stop.
const STOP_LOOK: Duration = Duration::from_millis(200);

/// The most calls of the plan's programs running at once. Each is a whole program with its own
/// sign-in to read, so the agent's checks, which come in numbers, wait their turn.
const MAX_RUNNING: usize = 4;
/// How long a program that has written its answer is given to end of itself before it is stopped.
const AFTER_ANSWER: Duration = Duration::from_millis(150);

static RUNNING: Mutex<usize> = Mutex::new(0);
static FREE: Condvar = Condvar::new();

/// A place among the calls running at once, given back when it is dropped.
struct Slot;

impl Slot {
    /// A place among the calls running at once; none when the call is stopped while it waits.
    fn take() -> Option<Self> {
        let mut running = lock(&RUNNING);
        while *running >= MAX_RUNNING {
            if stop_asked() {
                return None;
            }
            running = FREE
                .wait_timeout(running, STOP_LOOK)
                .map_or_else(|error| error.into_inner().0, |(guard, _)| guard);
        }
        *running += 1;
        Some(Slot)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        *lock(&RUNNING) -= 1;
        FREE.notify_one();
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}

/// One run of a program.
pub(super) struct Call<'a> {
    pub program: &'a Path,
    pub args: Vec<OsString>,
    /// What is written to its standard input before that is closed.
    pub input: Vec<u8>,
    /// Where it runs: a folder of its own, so that it reads nothing of the person's projects.
    pub folder: &'a Path,
    /// The variables of the environment taken away from it.
    pub unset: &'a [&'static str],
    /// The variables of the environment set for it, over what it inherits.
    pub set: &'a [(&'static str, &'static str)],
    /// Whether a line of its output says it has answered. Once one is written the program is not
    /// waited for to end: Claude Code went on for about 2.4 s after its answer (a summary of the
    /// turn, then what it reports of the call), and every step of a run waited for that.
    pub answered: Option<fn(&str) -> bool>,
    /// How long it may write nothing before it is taken to have stopped. A model call that streams
    /// writes many times a second; one that wrote its start and then nothing for 180 s, and answered
    /// the same prompt in 5 s when asked again, cost a run its end.
    pub silence: Option<Duration>,
    pub timeout: Duration,
}

/// How a run of a program came to an end.
enum Ended {
    Exited(bool),
    /// It wrote its answer and was stopped after `AFTER_ANSWER`, or ended of itself in that time.
    Answered,
    /// It wrote nothing for this long and was stopped.
    Stalled(Duration),
    TimedOut,
    /// The run it was for was stopped (`stop_calls_with`).
    Stopped,
}

/// What a program that ended left.
#[derive(Debug)]
pub(super) struct Finished {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// Why a program gave no answer at all.
#[derive(Debug)]
pub(super) enum Trouble {
    Start(io::Error),
    /// Killed at the limit. What it had written by then is kept (`heard`): it is the one trace of why it did not answer.
    TooSlow {
        limit: Duration,
        stdout: Vec<u8>,
        stderr: String,
    },
    /// Killed after it wrote nothing for `quiet`: a call that may answer when it is made again.
    Stalled {
        quiet: Duration,
        stdout: Vec<u8>,
        stderr: String,
    },
    /// Killed, or never started, because the run it was for was stopped.
    Stopped,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(error) => write!(f, "it could not be started: {error}"),
            Self::TooSlow { limit, .. } => {
                write!(f, "it did not answer within {} seconds", limit.as_secs())
            }
            Self::Stalled { quiet, .. } => {
                write!(f, "it wrote nothing for {} seconds", quiet.as_secs())
            }
            Self::Stopped => write!(f, "it was stopped"),
        }
    }
}

/// Runs the program until it ends, or kills it when `timeout` has passed.
pub(super) fn run(call: Call<'_>) -> Result<Finished, Trouble> {
    let Some(_slot) = Slot::take() else {
        return Err(Trouble::Stopped);
    };
    let mut command = Command::new(call.program);
    command
        .args(&call.args)
        .current_dir(call.folder)
        .env("PATH", find::path_for(call.program))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in call.unset {
        command.env_remove(name);
    }
    for (name, value) in call.set {
        command.env(name, value);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window for a call that runs behind the app.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(Trouble::Start)?;
    let input = call.input;
    let stdin = child.stdin.take();
    let feeder = thread::spawn(move || {
        if let Some(mut stdin) = stdin {
            // A program that ends before it has read it all closes the pipe: that is its answer.
            let _ = stdin.write_all(&input);
        }
    });
    let answered = Arc::new(AtomicBool::new(false));
    // When it last wrote on its output, in milliseconds from its start.
    let started = Instant::now();
    let wrote_at = Arc::new(AtomicU64::new(0));
    let out = gather(
        child.stdout.take(),
        call.answered,
        answered.clone(),
        Some((started, wrote_at.clone())),
    );
    let err = gather(child.stderr.take(), None, answered.clone(), None);
    let deadline = Instant::now() + call.timeout;
    let quiet = || {
        started
            .elapsed()
            .saturating_sub(Duration::from_millis(wrote_at.load(Ordering::Relaxed)))
    };
    let mut answered_at: Option<Instant> = None;
    let ended = loop {
        match child.try_wait() {
            Ok(Some(_)) if answered_at.is_some() => break Ended::Answered,
            Ok(Some(status)) => break Ended::Exited(status.success()),
            Ok(None) if answered.load(Ordering::Acquire) => {
                if answered_at.get_or_insert_with(Instant::now).elapsed() >= AFTER_ANSWER {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Ended::Answered;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Ok(None) if stop_asked() => {
                let _ = child.kill();
                let _ = child.wait();
                break Ended::Stopped;
            }
            Ok(None) if call.silence.is_some_and(|silence| quiet() >= silence) => {
                let _ = child.kill();
                let _ = child.wait();
                break Ended::Stalled(call.silence.unwrap_or_default());
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break Ended::TimedOut;
            }
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(error) => {
                let _ = child.kill();
                return Err(Trouble::Start(error));
            }
        }
    };
    let _ = feeder.join();
    // A program stopped after its answer may leave a child of its own holding the pipes: what came
    // until then is taken, and the pipes are not waited on.
    let (stdout, stderr) = match ended {
        Ended::Answered | Ended::Stalled(_) | Ended::Stopped => (out.so_far(), err.so_far()),
        _ => (out.whole(), err.whole()),
    };
    let stderr = String::from_utf8_lossy(&stderr).into_owned();
    match ended {
        Ended::Exited(success) => Ok(Finished {
            success,
            stdout,
            stderr,
        }),
        // The answer is whole: what the program would have done after it is no part of the call.
        Ended::Answered => Ok(Finished {
            success: true,
            stdout,
            stderr,
        }),
        Ended::Stalled(quiet) => Err(Trouble::Stalled {
            quiet,
            stdout,
            stderr,
        }),
        Ended::TimedOut => Err(Trouble::TooSlow {
            limit: call.timeout,
            stdout,
            stderr,
        }),
        Ended::Stopped => Err(Trouble::Stopped),
    }
}

/// The most events of a program's output that `heard` names, and the most characters of what is not an event.
const HEARD_EVENTS: usize = 8;
const HEARD_CHARS: usize = 160;

/// What a program that was killed for not answering had written, in a few words: the events it printed, in order (the `type` of each, with
/// its `subtype`, and for a retry its attempt, its status and its wait), then the last line of its error stream. A program that printed
/// nothing never started (its sign-in, its keychain); one that printed its start and nothing after it was waiting for the provider; one
/// that printed retries was being told to wait. Without it the one thing the log said of a hang of 180 s was that it had been one.
pub(super) fn heard(stdout: &[u8], stderr: &str) -> String {
    let text = String::from_utf8_lossy(stdout);
    let mut events: Vec<(String, u32)> = Vec::new();
    let mut last_line = "";
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        last_line = line;
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let Some(kind) = event["type"].as_str() else {
            continue;
        };
        let mut label = kind.to_owned();
        if let Some(sub) = event["subtype"].as_str() {
            label = format!("{kind}:{sub}");
        }
        if sub_is_retry(&event) {
            let number = |key: &str| event[key].as_u64().map(|n| n.to_string());
            let mut parts = Vec::new();
            if let Some(attempt) = number("attempt") {
                parts.push(match number("max_retries") {
                    Some(most) => format!("attempt {attempt}/{most}"),
                    None => format!("attempt {attempt}"),
                });
            }
            if let Some(status) = number("error_status") {
                parts.push(format!("status {status}"));
            }
            if let Some(wait) = number("retry_delay_ms") {
                parts.push(format!("wait {wait} ms"));
            }
            if !parts.is_empty() {
                label = format!("{label} ({})", parts.join(", "));
            }
        }
        match events.last_mut() {
            Some((last, times)) if *last == label => *times += 1,
            _ => events.push((label, 1)),
        }
    }
    let mut said = String::new();
    if events.is_empty() && !last_line.is_empty() {
        said = format!("\"{}\"", clip(last_line));
    } else if !events.is_empty() {
        let skipped = events.len().saturating_sub(HEARD_EVENTS);
        let named: Vec<String> = events
            .iter()
            .skip(skipped)
            .map(|(label, times)| match times {
                1 => label.clone(),
                times => format!("{label} x{times}"),
            })
            .collect();
        said = format!(
            "{}{}",
            if skipped > 0 { "... " } else { "" },
            named.join(", ")
        );
    }
    let error = stderr
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(|line| format!("\"{}\"", clip(line)));
    match (said.is_empty(), error) {
        (true, None) => " It had written nothing.".to_owned(),
        (true, Some(error)) => format!(" It had written nothing but {error} on its error stream."),
        (false, None) => format!(" It had written: {said}."),
        (false, Some(error)) => {
            format!(" It had written: {said}; on its error stream: {error}.")
        }
    }
}

fn sub_is_retry(event: &serde_json::Value) -> bool {
    event["subtype"]
        .as_str()
        .is_some_and(|sub| sub.contains("retry"))
}

fn clip(line: &str) -> String {
    match line.char_indices().nth(HEARD_CHARS) {
        Some((end, _)) => format!("{}...", &line[..end]),
        None => line.to_owned(),
    }
}

/// Reads a pipe to its end on a thread of its own, so that a full pipe never holds the program.
/// What a program writes on a pipe, read on a thread of its own: whole once the pipe closes, and
/// as far as it has come at any moment before that.
struct Gathered {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: JoinHandle<()>,
}

impl Gathered {
    /// All of it: the pipe is read to its end.
    fn whole(self) -> Vec<u8> {
        let _ = self.reader.join();
        std::mem::take(&mut *lock(&self.bytes))
    }

    /// What has come so far; the reader ends on its own when the pipe closes.
    fn so_far(self) -> Vec<u8> {
        std::mem::take(&mut *lock(&self.bytes))
    }
}

/// Reads a pipe to its end, and raises `answered` as soon as a whole line of it passes `test`.
/// With `beat`, when it last read anything is written there, in milliseconds from the instant given.
fn gather<R: Read + Send + 'static>(
    pipe: Option<R>,
    test: Option<fn(&str) -> bool>,
    answered: Arc<AtomicBool>,
    beat: Option<(Instant, Arc<AtomicU64>)>,
) -> Gathered {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let kept = bytes.clone();
    let reader = thread::spawn(move || {
        let Some(mut pipe) = pipe else { return };
        let mut chunk = [0_u8; 8192];
        let mut line = Vec::new();
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    if let Some((since, at)) = &beat {
                        at.store(since.elapsed().as_millis() as u64, Ordering::Relaxed);
                    }
                    // Kept before it is looked at: a line that says the answer came is in `bytes` when it is said.
                    lock(&kept).extend_from_slice(&chunk[..read]);
                    let Some(test) = test else { continue };
                    for &byte in &chunk[..read] {
                        if byte != b'\n' {
                            line.push(byte);
                            continue;
                        }
                        if test(&String::from_utf8_lossy(&line)) {
                            answered.store(true, Ordering::Release);
                        }
                        line.clear();
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    });
    Gathered { bytes, reader }
}

#[cfg(all(test, unix))]
mod tests;
