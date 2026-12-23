//! A process that is heard until it ends. Nothing of it goes on after that, however it comes to its
//! end here: at the end of its time, on a stop, when this thread panics and when the app is gone.

use std::{
    io::{self, PipeReader, PipeWriter, Read},
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use super::{output::Output, room::Room};

/// How long the process is listened to before it is looked at again: how late a stop comes at most.
const LISTEN: Duration = Duration::from_millis(50);
/// The same for one that has closed its output and goes on.
const NAP: Duration = Duration::from_millis(2);
/// How often it is looked at how much it takes.
const LOOK: Duration = Duration::from_millis(250);
/// How far it stands back behind what the person does on the Mac; 0 is as much as any program.
const BEHIND: libc::c_int = 5;

pub(super) struct Limits<'a> {
    /// When its time is over; none for one that may take as long as it likes.
    pub(super) until: Option<Instant>,
    /// Set when it is to end at once.
    pub(super) stopped: &'a AtomicBool,
    pub(super) room: Room,
}

#[derive(Debug)]
pub(super) enum Ended {
    ByItself(ExitStatus),
    TimedOut,
    Stopped,
    /// It took too much of the Mac, as is said here.
    Overrun(String),
}

/// Starts the command and hears it to its end: what it printed, its errors among it as they came,
/// and how it ended.
pub(super) fn run(mut command: Command, limits: &Limits<'_>) -> io::Result<(Output, Ended)> {
    let (mut from, to) = io::pipe()?;
    command.stdout(to.try_clone()?).stderr(to);
    let mut running = Running::start(&mut command)?;
    // The command holds the app's own copies of the end the process writes to, without which the
    // other end tells when the process has closed it.
    drop(command);
    let mut output = Output::default();
    let mut chunk = vec![0; 1 << 16];
    let mut open = true;
    let mut looked = Instant::now();
    let ended = loop {
        if limits.stopped.load(Ordering::Acquire) {
            break Ended::Stopped;
        }
        if limits.until.is_some_and(|until| Instant::now() >= until) {
            break Ended::TimedOut;
        }
        if looked.elapsed() >= LOOK {
            if let Some(why) = limits.room.overrun(running.child.id()) {
                break Ended::Overrun(why);
            }
            looked = Instant::now();
        }
        if open && readable(&from, LISTEN)? {
            open = hear(&mut from, &mut chunk, &mut output)?;
        } else if let Some(status) = running.child.try_wait()? {
            // What it wrote last may still be on its way.
            while open && readable(&from, Duration::ZERO)? {
                open = hear(&mut from, &mut chunk, &mut output)?;
            }
            break Ended::ByItself(status);
        } else if !open {
            thread::sleep(NAP);
        }
    };
    Ok((output, ended))
}

/// Takes in what is there; `false` when no more will come.
fn hear(from: &mut PipeReader, chunk: &mut [u8], output: &mut Output) -> io::Result<bool> {
    let many = from.read(chunk)?;
    output.hear(&chunk[..many]);
    Ok(many > 0)
}

/// Waits until there is something to read, or the end of it, and at most this long.
fn readable(from: &PipeReader, wait: Duration) -> io::Result<bool> {
    let mut asked = libc::pollfd {
        fd: from.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one record is given and one is said to be there; `from` is open as long as it is borrowed.
    match unsafe { libc::poll(&raw mut asked, 1, wait.as_millis() as libc::c_int) } {
        -1 => match io::Error::last_os_error() {
            error if error.kind() == io::ErrorKind::Interrupted => Ok(false),
            error => Err(error),
        },
        ready => Ok(ready > 0),
    }
}

/// A process with all it starts, in a group of its own, which ends with this.
struct Running {
    child: Child,
    /// A shell that ends the process when the app is gone and could not do it: `_held` is closed
    /// then, at the other end of which it waits. It is in a group of its own too, out of reach of
    /// what ends the app.
    keeper: Option<Child>,
    _held: PipeWriter,
}

impl Running {
    fn start(command: &mut Command) -> io::Result<Self> {
        let (waits, held) = io::pipe()?;
        let child = command.stdin(Stdio::null()).process_group(0).spawn()?;
        let process = child.id();
        // From here on it is ended by this, also when the next does not work out.
        let mut running = Self {
            child,
            keeper: None,
            _held: held,
        };
        // SAFETY: the call takes numbers; the process is a child that has not been waited for.
        unsafe { libc::setpriority(libc::PRIO_PROCESS, process, BEHIND) };
        let keeper = Command::new("/bin/sh")
            .args(["-c", "read -r gone; kill -9 \"$0\"", &process.to_string()])
            .env_clear()
            .current_dir("/")
            .stdin(waits)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        running.keeper = Some(keeper);
        Ok(running)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // The keeper first: after the process is gone, its number is anybody's.
        if let Some(keeper) = &mut self.keeper {
            let _ = keeper.kill();
            let _ = keeper.wait();
        }
        // SAFETY: the call takes numbers; the group is that of the child, whose number it has.
        unsafe { libc::killpg(self.child.id() as libc::pid_t, libc::SIGKILL) };
        // It may have left its group.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{self, AssertUnwindSafe};

    use super::*;

    fn sleeper() -> Command {
        let mut command = Command::new("/bin/sleep");
        command.arg("120");
        command
    }

    /// Whether the process ends within the time the keeper of a loaded Mac may take.
    fn ends(process: u32) -> bool {
        (0..1000).any(|_| {
            thread::sleep(Duration::from_millis(10));
            let mut status = 0;
            // SAFETY: the calls take numbers and a place for one. A child that ended is taken note of, as whoever started it
            // would, and one that nobody has is gone already.
            unsafe { libc::waitpid(process as libc::pid_t, &raw mut status, libc::WNOHANG) != 0 }
        })
    }

    #[test]
    fn nothing_goes_on_after_a_thread_that_broke_off() {
        let mut process = 0;
        let broke = panic::catch_unwind(AssertUnwindSafe(|| {
            let running = Running::start(&mut sleeper()).unwrap();
            process = running.child.id();
            panic!("on purpose");
        }));
        assert!(broke.is_err() && process > 0);
        // SAFETY: the call takes numbers, and signal 0 is none: it only asks.
        assert_ne!(unsafe { libc::kill(process as libc::pid_t, 0) }, 0);
    }

    #[test]
    fn nothing_goes_on_when_the_app_is_gone() {
        let mut running = Running::start(&mut sleeper()).unwrap();
        let process = running.child.id();
        assert!(running.child.try_wait().unwrap().is_none() && running.keeper.is_some());
        // The app's end of what the keeper waits at is closed, as the system does with that of a process that is gone.
        let (_, other) = io::pipe().unwrap();
        drop(std::mem::replace(&mut running._held, other));
        assert!(ends(process));
    }

    #[test]
    fn one_that_takes_too_much_is_ended_and_says_so() {
        let stopped = AtomicBool::new(false);
        let limits = Limits {
            until: None,
            stopped: &stopped,
            room: Room {
                memory: 1 << 10,
                ..Room::on_this_mac(&std::env::temp_dir())
            },
        };
        let (_, ended) = run(sleeper(), &limits).unwrap();
        assert!(matches!(ended, Ended::Overrun(why) if why.contains("memory")));
    }
}
