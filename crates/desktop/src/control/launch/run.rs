use super::*;

/// `sid launch`: its exit code.
pub(crate) fn run(args: &[String]) -> u8 {
    // Only before `--`: after it, the words are another program's.
    let json = args
        .iter()
        .take_while(|arg| arg.as_str() != "--")
        .any(|arg| arg == "--json");
    let options = match parse(args) {
        Ok(options) => options,
        Err(error) => return super::cli::fail(&Failure::new(USAGE, "usage", error), json),
    };
    let program = match std::env::current_exe().and_then(|path| path.canonicalize()) {
        Ok(program) => program,
        Err(error) => {
            return super::cli::fail(
                &Failure::new(
                    FAILED,
                    "failed",
                    format!("Sid's own executable was not found: {error}"),
                ),
                json,
            );
        }
    };
    catch_signals();
    match launch(&options, program, &|| SIGNAL.load(Ordering::SeqCst)) {
        Ok(code) => u8::try_from(code.clamp(0, 255)).unwrap_or(1),
        Err(failure) => super::cli::fail(&failure, json),
    }
}

/// Starts Sid from `program` and sees the launch through; the exit code of the command.
pub(super) fn launch(options: &Options, program: PathBuf, signal: &dyn Fn() -> i32) -> Result<i32, Failure> {
    let folder = Folder::prepare(options)?;
    let plan = Plan::new(options, program, &folder)?;
    see_through(options, folder, &plan, signal, GRACE)
}

/// The launch itself, and then what becomes of its data folder, however it went.
pub(super) fn see_through(
    options: &Options,
    mut folder: Folder,
    plan: &Plan,
    signal: &dyn Fn() -> i32,
    grace: Duration,
) -> Result<i32, Failure> {
    let result = run_launch(options, &mut folder, plan, signal, grace);
    folder.finish(options.keep);
    result
}

pub(super) fn run_launch(
    options: &Options,
    folder: &mut Folder,
    plan: &Plan,
    signal: &dyn Fn() -> i32,
    grace: Duration,
) -> Result<i32, Failure> {
    // A data folder that is kept may still have its Sid (a detached one): two cannot share it.
    if UnixStream::connect(plan.socket()).is_ok() {
        return Err(Failure::new(
            FAILED,
            "running",
            format!(
                "A Sid already runs in {}: quit it with sid quit, or give another --data-dir.",
                plan.data_dir.display()
            ),
        ));
    }
    let mut child = plan
        .command()
        .and_then(|mut command| command.spawn())
        .map_err(|error| {
            Failure::new(
                FAILED,
                "failed",
                format!("{} could not be started: {error}", plan.program.display()),
            )
        })?;
    let patience = Duration::from_secs_f32(
        options
            .seconds
            .unwrap_or(READY.as_secs_f32())
            .clamp(1., 600.),
    );
    let ready = match await_ready(&mut child, plan, patience, signal) {
        Ok(ready) => ready,
        Err(failure) => {
            stop(&mut child, plan, Duration::ZERO, TERM);
            return Err(failure);
        }
    };
    let pid = child.id();
    let disposable = folder.disposable(options);
    if options.detach {
        // The data folder outlives this command; `sid quit` deletes a temporary one.
        if let Some(temporary) = folder.temporary.take() {
            let kept = temporary.keep();
            if disposable {
                let _ = fs::write(kept.join(TEMPORARY_MARK), b"");
            }
        }
        if options.json {
            println!("{}", ready_json(plan, pid, &ready, disposable, true));
        } else {
            say_ready(plan, pid, &ready, disposable, true);
        }
        return Ok(0);
    }
    let outcome = if options.command.is_empty() {
        if options.json {
            println!("{}", ready_json(plan, pid, &ready, disposable, false));
        } else {
            say_ready(plan, pid, &ready, disposable, false);
        }
        watch(&mut child, signal)
    } else {
        let mut envs = vec![("SID_DATA_DIR", plan.data_dir.clone().into_os_string())];
        if let Some(cdp) = &ready.cdp {
            envs.push(("SID_CDP_URL", cdp.url().into()));
            if let Some(websocket) = &cdp.websocket {
                envs.push(("SID_CDP_WS", websocket.clone().into()));
            }
        }
        run_command(&options.command, &envs, signal).map(Outcome::Command)
    };
    stop(&mut child, plan, grace, TERM);
    match outcome? {
        Outcome::Command(code) => Ok(code),
        Outcome::Stopped => Ok(0),
        Outcome::Exited(status) if status.success() => Ok(0),
        Outcome::Exited(status) => Err(Failure::new(
            FAILED,
            "exited",
            format!("Sid exited ({status}).{}", log_tail(&plan.log())),
        )),
    }
}

pub(super) enum Outcome {
    /// Sid went by itself, as `sid quit` or its own menu makes it.
    Exited(ExitStatus),
    /// This command was told to stop.
    Stopped,
    /// The command after `--` ended with this code.
    Command(i32),
}

/// Waits for Sid to exit or for the signal that stops this command.
pub(super) fn watch(child: &mut Child, signal: &dyn Fn() -> i32) -> Result<Outcome, Failure> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Outcome::Exited(status)),
            Ok(None) => {}
            Err(error) => {
                return Err(Failure::new(
                    FAILED,
                    "failed",
                    format!("Sid could not be watched: {error}"),
                ));
            }
        }
        if signal() != 0 {
            return Ok(Outcome::Stopped);
        }
        thread::sleep(STEP);
    }
}
