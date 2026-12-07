use super::*;

/// Whether a process exists (a zombie does, until it is reaped).
pub(crate) fn process_exists(pid: i32) -> bool {
    // SAFETY: signal 0 sends nothing; kill only reports whether the process is there.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Waits for `child` to be gone, for at most `patience`.
pub(super) fn exited_within(child: &mut Child, patience: Duration) -> bool {
    let deadline = Instant::now() + patience;
    loop {
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(STEP);
    }
}

/// Quits Sid: asks it to, then asks the system, then makes it. Returns when it is gone.
pub(super) fn stop(child: &mut Child, plan: &Plan, grace: Duration, term: Duration) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    if let Ok(mut client) = Client::connect(&plan.socket(), "launch") {
        // The answer may never come: Sid is quitting.
        let _ = client.call("quit", json!({}));
    }
    if exited_within(child, grace) {
        return;
    }
    if let Ok(pid) = i32::try_from(child.id()) {
        // SAFETY: the pid is the child's own, which has not been waited for.
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    if exited_within(child, term) {
        return;
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// The signal that asked this command to stop, 0 for none.
pub(super) static SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(signal: libc::c_int) {
    SIGNAL.store(signal, Ordering::SeqCst);
}

pub(super) fn catch_signals() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: the handler only stores into an atomic, which is async-signal-safe.
        unsafe {
            libc::signal(
                signal,
                on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t,
            )
        };
    }
}

pub(super) fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

/// Runs `command` with Sid reachable, to its end; its exit code. A signal that stops this
/// command goes on to the command.
pub(super) fn run_command(
    command: &[OsString],
    envs: &[(&str, OsString)],
    signal: &dyn Fn() -> i32,
) -> Result<i32, Failure> {
    let mut run = Command::new(&command[0]);
    run.args(&command[1..])
        .envs(envs.iter().map(|(name, value)| (*name, value)));
    let mut child = run.spawn().map_err(|error| {
        Failure::new(
            FAILED,
            "command",
            format!("{} could not be run: {error}", command[0].to_string_lossy()),
        )
    })?;
    let mut forwarded = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(exit_code(status)),
            Ok(None) => {}
            Err(error) => {
                return Err(Failure::new(
                    FAILED,
                    "command",
                    format!("The command could not be watched: {error}"),
                ));
            }
        }
        let signalled = signal();
        if signalled != 0
            && !forwarded
            && let Ok(pid) = i32::try_from(child.id())
        {
            forwarded = true;
            // SAFETY: the pid is the child's own, which has not been waited for.
            unsafe { libc::kill(pid, signalled) };
        }
        thread::sleep(STEP);
    }
}
