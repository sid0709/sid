//! Starting the plan's program and waiting for it: what goes in on its input, what comes out, a
//! time limit, and a limit on how many run at once.

use std::{
    ffi::OsString,
    fmt,
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{Condvar, Mutex, MutexGuard},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use super::find;

/// The most calls of the plan's programs running at once. Each is a whole program with its own
/// sign-in to read, so the agent's checks, which come in numbers, wait their turn.
const MAX_RUNNING: usize = 4;

static RUNNING: Mutex<usize> = Mutex::new(0);
static FREE: Condvar = Condvar::new();

/// A place among the calls running at once, given back when it is dropped.
struct Slot;

impl Slot {
    fn take() -> Self {
        let mut running = lock(&RUNNING);
        while *running >= MAX_RUNNING {
            running = FREE
                .wait(running)
                .unwrap_or_else(|error| error.into_inner());
        }
        *running += 1;
        Slot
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
    pub timeout: Duration,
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
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(error) => write!(f, "it could not be started: {error}"),
            Self::TooSlow { limit, .. } => {
                write!(f, "it did not answer within {} seconds", limit.as_secs())
            }
        }
    }
}

/// Runs the program until it ends, or kills it when `timeout` has passed.
pub(super) fn run(call: Call<'_>) -> Result<Finished, Trouble> {
    let _slot = Slot::take();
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
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let deadline = Instant::now() + call.timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(error) => {
                let _ = child.kill();
                return Err(Trouble::Start(error));
            }
        }
    };
    let _ = feeder.join();
    let stdout = out.join().unwrap_or_default();
    let stderr = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
    match status {
        Some(status) => Ok(Finished {
            success: status.success(),
            stdout,
            stderr,
        }),
        None => Err(Trouble::TooSlow {
            limit: call.timeout,
            stdout,
            stderr,
        }),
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
fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &str, input: &str, timeout: Duration) -> Result<Finished, Trouble> {
        run(Call {
            program: Path::new("/bin/sh"),
            args: vec!["-c".into(), script.into()],
            input: input.as_bytes().to_vec(),
            folder: &std::env::temp_dir(),
            unset: &[],
            timeout,
        })
    }

    #[test]
    fn what_goes_in_comes_out_and_the_error_stream_is_kept_apart() {
        let done = shell("cat; echo trouble >&2", "hello", Duration::from_secs(20)).unwrap();
        assert!(done.success);
        assert_eq!(String::from_utf8_lossy(&done.stdout), "hello");
        assert_eq!(done.stderr.trim(), "trouble");
    }

    #[test]
    fn a_failing_program_says_so() {
        let done = shell("echo oops >&2; exit 3", "", Duration::from_secs(20)).unwrap();
        assert!(!done.success);
        assert_eq!(done.stderr.trim(), "oops");
    }

    #[test]
    fn a_slow_program_is_killed_at_the_limit() {
        let started = Instant::now();
        let slow = shell("exec sleep 30", "", Duration::from_millis(200));
        assert!(matches!(slow, Err(Trouble::TooSlow { .. })));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn what_a_program_gave_up_on_had_written_is_said_in_a_few_words() {
        let nothing = shell("exec sleep 30", "", Duration::from_millis(200));
        let Err(Trouble::TooSlow { stdout, stderr, .. }) = nothing else {
            panic!("it should have been given up on");
        };
        assert_eq!(heard(&stdout, &stderr), " It had written nothing.");
        let events = br#"{"type":"system","subtype":"init"}
{"type":"system","subtype":"thinking_tokens"}
{"type":"system","subtype":"thinking_tokens"}
{"type":"system","subtype":"api_retry","attempt":3,"error_status":529}
"#;
        assert_eq!(
            heard(events, "  \nsome warning\n"),
            " It had written: system:init, system:thinking_tokens x2, system:api_retry (attempt 3, status 529); on its error stream: \"some warning\"."
        );
        // Not events: the last line, clipped; and only an error stream.
        assert_eq!(
            heard(b"loading...\nstill loading\n", ""),
            " It had written: \"still loading\"."
        );
        assert_eq!(
            heard(b"", "no tty"),
            " It had written nothing but \"no tty\" on its error stream."
        );
        // Only the last events are named.
        let many: String = (0..12)
            .map(|n| format!("{{\"type\":\"e{n}\"}}\n"))
            .collect();
        let said = heard(many.as_bytes(), "");
        assert!(said.starts_with(" It had written: ... e4, e5"), "{said}");
        assert!(said.ends_with("e11."), "{said}");
    }

    #[test]
    fn a_program_that_is_not_there_is_a_trouble_to_start() {
        let missing = run(Call {
            program: Path::new("/nonexistent/sid-test-program"),
            args: Vec::new(),
            input: Vec::new(),
            folder: &std::env::temp_dir(),
            unset: &[],
            timeout: Duration::from_secs(5),
        });
        assert!(matches!(missing, Err(Trouble::Start(_))));
    }

    #[test]
    fn what_the_call_unsets_the_program_does_not_see() {
        let call = |unset: &'static [&'static str]| {
            run(Call {
                program: Path::new("/bin/sh"),
                args: vec!["-c".into(), "printf '%s' \"${HOME-unset}\"".into()],
                input: Vec::new(),
                folder: &std::env::temp_dir(),
                unset,
                timeout: Duration::from_secs(20),
            })
            .unwrap()
        };
        assert_eq!(String::from_utf8_lossy(&call(&["HOME"]).stdout), "unset");
    }

    #[test]
    fn the_path_the_program_runs_with_starts_at_its_own_folder() {
        let done = shell("printf '%s' \"$PATH\"", "", Duration::from_secs(20)).unwrap();
        assert!(!done.stdout.is_empty());
        let first = String::from_utf8_lossy(&done.stdout)
            .split(':')
            .next()
            .map(str::to_owned)
            .unwrap();
        assert_eq!(first, "/bin");
    }
}
