//! `sid launch`, `sid status` and `sid quit`: a program starts a Sid of its own and drives it.
//!
//! Sid is the only browser that ever runs here. `launch` starts this very executable (never a
//! Chrome or Chromium it finds, nor one a test tool downloaded) in a data folder of its own,
//! with the environment that makes it an *owned* Sid (`browser_core::automation`): it listens
//! for programs from the start and asks nobody, because the person who runs `sid launch` is the
//! one who wants it driven, and nothing of theirs is in that folder. The person's own Sid, with
//! their tabs and logins, is still reached only through the switch and the approvals of
//! Settings > Command Line.
//!
//! ```text
//! sid launch                          # a Sid for this terminal; Ctrl-C quits it
//! sid launch -- npm test              # a Sid for one command; its exit code is the command's
//! sid launch --detach --json          # start it, print how to reach it, leave it running
//! sid quit                            # quit a detached one (SID_DATA_DIR names it)
//! ```

use std::{
    ffi::OsString,
    fs,
    io::{self, Read as _, Write as _},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::{
        fs::PermissionsExt as _,
        net::UnixStream,
        process::{CommandExt as _, ExitStatusExt as _},
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicI32, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    client::Client,
    server::socket_path,
    session::{FAILED, Failure, NOT_REACHABLE, Session, TIMEOUT, USAGE},
};

/// How long `sid launch` waits for Sid to be ready, unless `--timeout` says.
const READY: Duration = Duration::from_secs(60);
/// How long Sid has to quit when asked, before it is told to by the system, and then made to.
const GRACE: Duration = Duration::from_secs(15);
const TERM: Duration = Duration::from_secs(5);
const STEP: Duration = Duration::from_millis(50);
/// A unix socket's path must fit in `sun_path` (104 bytes on the Mac, with its end).
const SOCKET_PATH_LIMIT: usize = 100;
/// Left in a temporary data folder, so that `sid quit` knows it may delete the folder.
pub(crate) const TEMPORARY_MARK: &str = ".sid-launch-temporary";

/// What `sid launch` was asked.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Options {
    /// The page the first tab opens; a blank one without it.
    pub url: Option<String>,
    /// A data folder to keep, so that logins and tabs stay between runs. Without it: a
    /// temporary one, deleted when Sid quits.
    pub data_dir: Option<PathBuf>,
    /// Chromium's DevTools protocol on the loopback: `Some(None)` picks a free port.
    pub cdp: Option<Option<u16>>,
    /// Print how to reach Sid and leave it running.
    pub detach: bool,
    /// Keep the temporary data folder too.
    pub keep: bool,
    pub json: bool,
    pub seconds: Option<f32>,
    /// Run this with Sid reachable, then quit Sid; the exit code is the command's.
    pub command: Vec<OsString>,
}

pub(crate) fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--" => {
                options.command = args.by_ref().map(OsString::from).collect();
                if options.command.is_empty() {
                    return Err("Give a command after --.".into());
                }
            }
            "--json" => options.json = true,
            // Every launch is isolated; the word is accepted because it says what is meant.
            "--isolated" => {}
            "--detach" => options.detach = true,
            "--keep" => options.keep = true,
            "--cdp" => options.cdp = Some(None),
            "--data-dir" => {
                let folder = args.next().ok_or("--data-dir needs a folder.")?;
                options.data_dir = Some(folder.into());
            }
            "--timeout" => {
                let seconds: f32 = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .filter(|seconds: &f32| seconds.is_finite() && *seconds > 0.)
                    .ok_or("--timeout takes seconds.")?;
                options.seconds = Some(seconds);
            }
            flag if flag.starts_with("--cdp=") => {
                let port: u16 = flag["--cdp=".len()..]
                    .parse()
                    .ok()
                    .filter(|port| *port >= 1024)
                    .ok_or("--cdp=<port> takes a port from 1024 to 65535.")?;
                options.cdp = Some(Some(port));
            }
            flag if flag.starts_with('-') => return Err(format!("Sid does not know {flag}.")),
            address if options.url.is_none() => options.url = Some(address.to_owned()),
            _ => return Err("Give one address at most.".into()),
        }
    }
    if options.detach && !options.command.is_empty() {
        return Err("--detach leaves Sid running; a command after -- quits it. Use one.".into());
    }
    Ok(options)
}

/// A data folder for one launch.
struct Folder {
    path: PathBuf,
    /// The temporary folder this launch made; dropping it deletes it.
    temporary: Option<TempDir>,
}

impl Folder {
    fn prepare(options: &Options) -> Result<Self, Failure> {
        let failed = |what: &str, error: io::Error| {
            Failure::new(FAILED, "failed", format!("{what}: {error}"))
        };
        let folder = match &options.data_dir {
            Some(path) => {
                fs::create_dir_all(path)
                    .map_err(|error| failed("The data folder could not be made", error))?;
                let path = fs::canonicalize(path)
                    .map_err(|error| failed("The data folder could not be read", error))?;
                Self {
                    path,
                    temporary: None,
                }
            }
            None => {
                // A short name keeps the socket's path within what the system allows, and the
                // folder is private to the person: a launched Sid asks nobody, so who can open
                // its folder decides who can drive it.
                let temporary = tempfile::Builder::new()
                    .prefix("sid-")
                    .tempdir()
                    .map_err(|error| failed("A temporary data folder could not be made", error))?;
                fs::set_permissions(temporary.path(), fs::Permissions::from_mode(0o700))
                    .map_err(|error| failed("The data folder could not be made private", error))?;
                let path = fs::canonicalize(temporary.path())
                    .map_err(|error| failed("The data folder could not be read", error))?;
                Self {
                    path,
                    temporary: Some(temporary),
                }
            }
        };
        if socket_path(&folder.path).as_os_str().len() > SOCKET_PATH_LIMIT {
            return Err(Failure::new(
                USAGE,
                "usage",
                format!(
                    "{} is too long for Sid's control socket: use a shorter --data-dir.",
                    folder.path.display()
                ),
            ));
        }
        Ok(folder)
    }

    /// Whether Sid's quitting should delete the folder: a temporary one, not asked to be kept.
    fn disposable(&self, options: &Options) -> bool {
        self.temporary.is_some() && !options.keep
    }

    /// What becomes of the folder when the launch is over: a temporary one goes, unless it was
    /// asked to stay (or was handed on to a detached Sid).
    fn finish(mut self, keep: bool) {
        if keep && let Some(temporary) = self.temporary.take() {
            eprintln!(
                "sid: the data folder stays at {}",
                temporary.keep().display()
            );
        }
    }
}

/// Everything needed to start the Sid and to reach it.
#[derive(Debug)]
pub(crate) struct Plan {
    /// Sid's own executable.
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub data_dir: PathBuf,
    pub cdp_port: Option<u16>,
    /// The `sid launch` that owns this Sid, which Sid quits with; none when detached.
    pub owner: Option<u32>,
}

impl Plan {
    fn new(options: &Options, program: PathBuf, folder: &Folder) -> Result<Self, Failure> {
        let cdp_port = match options.cdp {
            None => None,
            // A port that something answers on already would give DevTools' answer of another
            // browser out as Sid's: only a free one is used.
            Some(Some(port)) => {
                TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|error| {
                    Failure::new(
                        USAGE,
                        "usage",
                        format!("Port {port} is not free ({error}): use --cdp for a free one."),
                    )
                })?;
                Some(port)
            }
            Some(None) => Some(free_port().map_err(|error| {
                Failure::new(
                    FAILED,
                    "failed",
                    format!("No free port for DevTools: {error}"),
                )
            })?),
        };
        // --new-window: a launch that names a window or an address skips the first-run screens,
        // which nobody is there to answer.
        let mut args = vec![OsString::from("--new-window")];
        args.extend(options.url.iter().map(OsString::from));
        Ok(Self {
            program,
            args,
            data_dir: folder.path.clone(),
            cdp_port,
            owner: (!options.detach).then(std::process::id),
        })
    }

    fn socket(&self) -> PathBuf {
        socket_path(&self.data_dir)
    }

    fn log(&self) -> PathBuf {
        self.data_dir.join("sid.log")
    }

    /// The environment of the Sid: the owner's variables and nothing it should not inherit.
    fn command(&self) -> io::Result<Command> {
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log())?;
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .env("SID_DATA_DIR", &self.data_dir)
            .env("SID_AUTOMATION", "1")
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            // Its own process group: Ctrl-C in the terminal reaches this command, which then
            // quits Sid properly, and not Sid first.
            .process_group(0);
        match self.cdp_port {
            Some(port) => command.env("SID_REMOTE_DEBUGGING_PORT", port.to_string()),
            None => command.env_remove("SID_REMOTE_DEBUGGING_PORT"),
        };
        match self.owner {
            Some(owner) => command.env("SID_AUTOMATION_PARENT", owner.to_string()),
            None => command.env_remove("SID_AUTOMATION_PARENT"),
        };
        Ok(command)
    }
}

/// A free loopback port: bound to find it and let go at once.
fn free_port() -> io::Result<u16> {
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port();
    if port < 1024 {
        return Err(io::Error::other("the system gave a port below 1024"));
    }
    Ok(port)
}

/// What a ready Sid told.
struct Ready {
    status: Value,
    cdp: Option<Cdp>,
}

struct Cdp {
    port: u16,
    /// `ws://127.0.0.1:<port>/devtools/browser/<id>`, when DevTools answered.
    websocket: Option<String>,
}

impl Cdp {
    fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

fn log_tail(path: &Path) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.len().saturating_sub(12);
    let tail = lines[from..].join("\n");
    if tail.trim().is_empty() {
        String::new()
    } else {
        format!("\nThe end of {}:\n{tail}", path.display())
    }
}

/// Waits until Sid has a window with a tab, answers on its control socket, and (with `--cdp`)
/// on DevTools. Fails when Sid exits first, the time is up, or `signal` says this command was
/// told to stop.
fn await_ready(
    child: &mut Child,
    plan: &Plan,
    patience: Duration,
    signal: &dyn Fn() -> i32,
) -> Result<Ready, Failure> {
    let deadline = Instant::now() + patience;
    let waited = |what: &str| {
        Failure::new(
            TIMEOUT,
            "timeout",
            format!(
                "Sid was not ready after {} s ({what}).{}",
                patience.as_secs_f32().round(),
                log_tail(&plan.log())
            ),
        )
    };
    let interrupted = || Failure::new(FAILED, "interrupted", "Stopped before Sid was ready.");
    let status = loop {
        if signal() != 0 {
            return Err(interrupted());
        }
        if let Some(code) = child.try_wait().map_err(|error| {
            Failure::new(
                FAILED,
                "failed",
                format!("Sid could not be watched: {error}"),
            )
        })? {
            return Err(Failure::new(
                FAILED,
                "exited",
                format!(
                    "Sid exited ({code}) before it was ready.{}",
                    log_tail(&plan.log())
                ),
            ));
        }
        if let Ok(mut client) = Client::connect(&plan.socket(), "launch")
            && let Ok(status) = client.call("status", json!({}))
            && status["tabs"].as_u64().is_some_and(|tabs| tabs > 0)
        {
            break status;
        }
        if Instant::now() >= deadline {
            return Err(waited("no window with a tab on its control socket"));
        }
        thread::sleep(STEP * 2);
    };
    let Some(port) = plan.cdp_port else {
        return Ok(Ready { status, cdp: None });
    };
    loop {
        if signal() != 0 {
            return Err(interrupted());
        }
        match devtools_websocket(port) {
            Ok(websocket) => {
                return Ok(Ready {
                    status,
                    cdp: Some(Cdp {
                        port,
                        websocket: Some(websocket),
                    }),
                });
            }
            Err(_) if Instant::now() < deadline => thread::sleep(STEP * 2),
            Err(error) => {
                return Err(waited(&format!(
                    "DevTools on port {port} did not answer: {error}"
                )));
            }
        }
    }
}

/// `GET path` on the loopback, as plain HTTP/1.0 so the body is not chunked.
fn http_get(port: u16, path: &str) -> io::Result<String> {
    let patience = Duration::from_secs(2);
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), patience)?;
    stream.set_read_timeout(Some(patience))?;
    stream.set_write_timeout(Some(patience))?;
    // In one piece: a server that answers and closes after the first bytes it reads must not
    // find the rest of the request unread, which would reset the connection under the answer.
    let request = format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes())?;
    let mut text = String::new();
    stream.take(1 << 20).read_to_string(&mut text)?;
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| io::Error::other("not an HTTP answer"))?;
    if !head
        .lines()
        .next()
        .is_some_and(|line| line.starts_with("HTTP/1.") && line.contains(" 200"))
    {
        return Err(io::Error::other(format!(
            "DevTools answered {}",
            head.lines().next().unwrap_or_default()
        )));
    }
    Ok(body.to_owned())
}

/// The browser-level websocket of DevTools on `port`, from `/json/version`.
fn devtools_websocket(port: u16) -> io::Result<String> {
    let body = http_get(port, "/json/version")?;
    serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|version| version["webSocketDebuggerUrl"].as_str().map(str::to_owned))
        .ok_or_else(|| io::Error::other("no webSocketDebuggerUrl in /json/version"))
}

/// Whether a process exists (a zombie does, until it is reaped).
pub(crate) fn process_exists(pid: i32) -> bool {
    // SAFETY: signal 0 sends nothing; kill only reports whether the process is there.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Waits for `child` to be gone, for at most `patience`.
fn exited_within(child: &mut Child, patience: Duration) -> bool {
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
fn stop(child: &mut Child, plan: &Plan, grace: Duration, term: Duration) {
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
static SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(signal: libc::c_int) {
    SIGNAL.store(signal, Ordering::SeqCst);
}

fn catch_signals() {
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

fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

/// Runs `command` with Sid reachable, to its end; its exit code. A signal that stops this
/// command goes on to the command.
fn run_command(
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

/// How to reach the Sid that is up, as one object.
fn ready_json(plan: &Plan, pid: u32, ready: &Ready, folder_goes: bool, detached: bool) -> Value {
    let mut env = serde_json::Map::new();
    env.insert(
        "SID_DATA_DIR".into(),
        json!(plan.data_dir.display().to_string()),
    );
    if let Some(cdp) = &ready.cdp {
        env.insert("SID_CDP_URL".into(), json!(cdp.url()));
        if let Some(websocket) = &cdp.websocket {
            env.insert("SID_CDP_WS".into(), json!(websocket));
        }
    }
    json!({
        "v": 1,
        "ok": true,
        "pid": pid,
        "sid": ready.status["sid"],
        "data_dir": plan.data_dir.display().to_string(),
        "socket": plan.socket().display().to_string(),
        "log": plan.log().display().to_string(),
        "temporary": folder_goes,
        "detached": detached,
        "cdp": ready.cdp.as_ref().map(|cdp| json!({
            "port": cdp.port,
            "url": cdp.url(),
            "websocket": cdp.websocket,
        })),
        "env": env,
    })
}

fn say_ready(plan: &Plan, pid: u32, ready: &Ready, folder_goes: bool, detached: bool) {
    let mut out = io::stdout().lock();
    let version = ready.status["sid"].as_str().unwrap_or("?");
    let _ = writeln!(out, "Sid {version} is running (pid {pid}).");
    let _ = writeln!(out, "  data folder  {}", plan.data_dir.display());
    if let Some(cdp) = &ready.cdp {
        let _ = writeln!(out, "  DevTools     {}", cdp.url());
        if let Some(websocket) = &cdp.websocket {
            let _ = writeln!(out, "  websocket    {websocket}");
        }
    }
    let _ = writeln!(
        out,
        "In another terminal:  export SID_DATA_DIR={}\n                      sid open example.com",
        plan.data_dir.display()
    );
    let _ = writeln!(
        out,
        "{}",
        match (detached, folder_goes) {
            (true, true) => "Quit it with sid quit; that deletes the temporary data folder.",
            (true, false) => "Quit it with sid quit.",
            (false, true) => "Ctrl-C quits Sid and deletes the temporary data folder.",
            (false, false) => "Ctrl-C quits Sid; the data folder stays.",
        }
    );
}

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
fn launch(options: &Options, program: PathBuf, signal: &dyn Fn() -> i32) -> Result<i32, Failure> {
    let folder = Folder::prepare(options)?;
    let plan = Plan::new(options, program, &folder)?;
    see_through(options, folder, &plan, signal, GRACE)
}

/// The launch itself, and then what becomes of its data folder, however it went.
fn see_through(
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

fn run_launch(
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

enum Outcome {
    /// Sid went by itself, as `sid quit` or its own menu makes it.
    Exited(ExitStatus),
    /// This command was told to stop.
    Stopped,
    /// The command after `--` ended with this code.
    Command(i32),
}

/// Waits for Sid to exit or for the signal that stops this command.
fn watch(child: &mut Child, signal: &dyn Fn() -> i32) -> Result<Outcome, Failure> {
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

/// `sid quit`: quits the Sid that `sid launch` started, and deletes its temporary data folder.
pub(crate) fn quit(
    data: &Path,
    session: &mut Session,
    patience: Duration,
) -> Result<Value, Failure> {
    let status = session.call("status", json!({}))?;
    if status["automation"] != true {
        return Err(Failure::new(
            FAILED,
            "not_owned",
            "This Sid was not started with sid launch: quit it from its own menu.",
        ));
    }
    let pid = status["pid"]
        .as_i64()
        .and_then(|pid| i32::try_from(pid).ok());
    match session.call("quit", json!({})) {
        Ok(_) => {}
        // Sid may close the connection while it answers.
        Err(failure) if failure.code == NOT_REACHABLE => {}
        Err(failure) => return Err(failure),
    }
    if let Some(pid) = pid {
        let deadline = Instant::now() + patience;
        while process_exists(pid) {
            if Instant::now() >= deadline {
                return Err(Failure::new(
                    TIMEOUT,
                    "timeout",
                    format!(
                        "Sid (pid {pid}) did not quit within {} s.",
                        patience.as_secs()
                    ),
                ));
            }
            thread::sleep(STEP);
        }
    }
    // Only a folder that sid launch made, and marked, is ever deleted.
    let removed = data.join(TEMPORARY_MARK).is_file() && fs::remove_dir_all(data).is_ok();
    Ok(json!({ "quit": true, "removed_data_dir": removed }))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};

    use super::*;
    use crate::control::{
        protocol::Response,
        server::{Decision, Event, Server},
    };

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn launch_arguments_are_told_apart() {
        let options = parse(&words(
            "example.com --cdp --json --timeout 5 --data-dir /tmp/x",
        ))
        .unwrap();
        assert_eq!(options.url.as_deref(), Some("example.com"));
        assert_eq!(options.cdp, Some(None));
        assert!(options.json);
        assert_eq!(options.seconds, Some(5.));
        assert_eq!(options.data_dir, Some("/tmp/x".into()));
        assert_eq!(parse(&words("--cdp=9333")).unwrap().cdp, Some(Some(9333)));
        assert!(parse(&words("--cdp=80")).is_err());
        // A time that is no time would panic where a duration is made of it.
        assert!(parse(&words("--timeout nan")).is_err());
        assert!(parse(&words("--timeout -3")).is_err());
        assert!(parse(&words("--timeout 0")).is_err());
        assert!(parse(&words("--cdp=abc")).is_err());
        assert!(parse(&words("--hidden")).is_err());
        assert!(parse(&words("--data-dir")).is_err());
        assert!(parse(&words("one.com two.com")).is_err());
        // Isolated is what every launch is: the word changes nothing.
        assert_eq!(parse(&words("--isolated")).unwrap(), Options::default());
    }

    #[test]
    fn what_follows_two_dashes_is_the_command_and_is_not_read_as_flags() {
        let options = parse(&words("--cdp -- npm test --json -x")).unwrap();
        assert_eq!(options.cdp, Some(None));
        assert!(!options.json);
        assert_eq!(
            options.command,
            ["npm", "test", "--json", "-x"].map(OsString::from)
        );
        assert!(parse(&words("--")).is_err());
        assert!(parse(&words("--detach -- true")).is_err());
    }

    #[test]
    fn a_launch_starts_sid_and_nothing_else_with_the_owner_environment() {
        let options = parse(&words("https://example.com --cdp=9333")).unwrap();
        let folder = Folder::prepare(&options).unwrap();
        let plan = Plan::new(
            &options,
            "/Applications/SID.app/Contents/MacOS/SID".into(),
            &folder,
        )
        .unwrap();
        assert_eq!(
            plan.program,
            Path::new("/Applications/SID.app/Contents/MacOS/SID")
        );
        // A window is asked for, so the first-run screens stay away, then the address.
        assert_eq!(
            plan.args,
            ["--new-window", "https://example.com"].map(OsString::from)
        );
        let command = plan.command().unwrap();
        let env: std::collections::HashMap<_, _> = command
            .get_envs()
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert_eq!(env["SID_AUTOMATION"].as_deref(), Some("1"));
        assert_eq!(
            env["SID_DATA_DIR"].as_deref(),
            Some(plan.data_dir.to_str().unwrap())
        );
        assert_eq!(env["SID_REMOTE_DEBUGGING_PORT"].as_deref(), Some("9333"));
        assert_eq!(
            env["SID_AUTOMATION_PARENT"].as_deref(),
            Some(std::process::id().to_string().as_str())
        );
        assert_eq!(command.get_program(), plan.program.as_os_str());
    }

    #[test]
    fn without_cdp_an_inherited_debugging_port_is_removed_and_a_detached_sid_has_no_owner() {
        let options = parse(&words("--detach")).unwrap();
        let folder = Folder::prepare(&options).unwrap();
        let plan = Plan::new(&options, "/sid".into(), &folder).unwrap();
        assert_eq!(plan.cdp_port, None);
        assert_eq!(plan.owner, None);
        let command = plan.command().unwrap();
        let env: std::collections::HashMap<_, _> = command
            .get_envs()
            .map(|(name, value)| (name.to_string_lossy().into_owned(), value.is_some()))
            .collect();
        // Present with no value: removed from what the child inherits.
        assert!(!env["SID_REMOTE_DEBUGGING_PORT"]);
        assert!(!env["SID_AUTOMATION_PARENT"]);
    }

    #[test]
    fn the_data_folder_is_temporary_and_private_unless_one_is_given() {
        let options = Options::default();
        let folder = Folder::prepare(&options).unwrap();
        assert!(folder.disposable(&options));
        let path = folder.path.clone();
        assert!(path.is_dir());
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&path).unwrap().permissions())
                & 0o777,
            0o700
        );
        assert!(socket_path(&path).as_os_str().len() <= SOCKET_PATH_LIMIT);
        drop(folder);
        assert!(!path.exists());

        let given = tempfile::tempdir().unwrap();
        let options = Options {
            data_dir: Some(given.path().join("profile")),
            ..Options::default()
        };
        let folder = Folder::prepare(&options).unwrap();
        assert!(!folder.disposable(&options));
        drop(folder);
        assert!(
            given.path().join("profile").is_dir(),
            "a folder that was asked for stays"
        );

        let kept = Options {
            keep: true,
            ..Options::default()
        };
        assert!(!Folder::prepare(&kept).unwrap().disposable(&kept));
    }

    #[test]
    fn a_devtools_port_that_is_taken_is_refused_so_another_browser_is_never_mistaken_for_sid() {
        let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = taken.local_addr().unwrap().port();
        let options = Options {
            cdp: Some(Some(port)),
            ..Options::default()
        };
        let folder = Folder::prepare(&options).unwrap();
        let failure = Plan::new(&options, "/sid".into(), &folder).err().unwrap();
        assert_eq!(failure.code, USAGE);
        assert!(failure.message.contains("not free"), "{}", failure.message);
        drop(taken);
        // Once it is free it is used as asked.
        let plan = Plan::new(&options, "/sid".into(), &folder).unwrap();
        assert_eq!(plan.cdp_port, Some(port));
    }

    #[test]
    fn a_folder_whose_socket_path_cannot_fit_is_refused() {
        let given = tempfile::tempdir().unwrap();
        let options = Options {
            data_dir: Some(given.path().join("x".repeat(120))),
            ..Options::default()
        };
        let failure = Folder::prepare(&options).err().unwrap();
        assert_eq!(failure.code, USAGE);
        assert!(failure.message.contains("too long"), "{}", failure.message);
    }

    /// The app, as far as `sid launch` sees it: answers `status` and `quit`.
    fn fake_app(path: &Path, tabs: u64) -> (Server, mpsc::Receiver<String>) {
        let (events, incoming) = mpsc::channel();
        let server = Server::start(path, events, Arc::new(|_| true)).unwrap();
        let (seen, requests) = mpsc::channel();
        thread::spawn(move || {
            while let Ok(event) = incoming.recv() {
                if let Event::Request { request, reply } = event {
                    let _ = seen.send(request.method.clone());
                    let answer = match request.method.as_str() {
                        "status" => Ok(json!({
                            "sid": "9.9.9", "pid": std::process::id(), "automation": true,
                            "windows": 1, "tabs": tabs, "cdp_port": null,
                        })),
                        _ => Ok(json!({ "quitting": true })),
                    };
                    let _ = reply.send(Response::answer(request.id, answer));
                } else if let Event::Ask { answer, .. } = event {
                    let _ = answer.send(Decision::Deny);
                }
            }
        });
        (server, requests)
    }

    /// A stand-in for Sid: a process that lives until it is told to end.
    fn sleeper_plan(folder: &Path) -> Plan {
        Plan {
            program: "/bin/sh".into(),
            args: ["-c", "exec sleep 60"].map(OsString::from).to_vec(),
            data_dir: folder.to_path_buf(),
            cdp_port: None,
            owner: None,
        }
    }

    fn sleeper(folder: &Path) -> (Plan, Child) {
        let plan = sleeper_plan(folder);
        let child = plan.command().unwrap().spawn().unwrap();
        (plan, child)
    }

    #[test]
    fn sid_is_ready_when_it_has_a_tab_and_is_asked_to_quit_then_made_to() {
        let folder = tempfile::tempdir().unwrap();
        let (_server, requests) = fake_app(&socket_path(folder.path()), 1);
        let (plan, mut child) = sleeper(folder.path());
        let ready = await_ready(&mut child, &plan, Duration::from_secs(10), &|| 0).unwrap();
        assert_eq!(ready.status["sid"], "9.9.9");
        assert!(ready.cdp.is_none());
        let json = ready_json(&plan, child.id(), &ready, true, false);
        assert_eq!(json["v"], 1);
        assert_eq!(json["ok"], true);
        assert_eq!(
            json["env"]["SID_DATA_DIR"],
            folder.path().display().to_string()
        );
        assert!(json["cdp"].is_null());

        // The stand-in ignores the request to quit, so the system's turn comes.
        stop(
            &mut child,
            &plan,
            Duration::from_millis(200),
            Duration::from_secs(5),
        );
        assert!(matches!(child.try_wait(), Ok(Some(_))));
        let seen: Vec<String> = requests.try_iter().collect();
        assert!(
            seen.contains(&"status".to_owned()) && seen.contains(&"quit".to_owned()),
            "{seen:?}"
        );
        // Quitting twice is harmless.
        stop(&mut child, &plan, Duration::ZERO, Duration::ZERO);
    }

    #[test]
    fn a_sid_without_a_tab_is_not_ready_and_the_wait_ends() {
        let folder = tempfile::tempdir().unwrap();
        let (_server, _requests) = fake_app(&socket_path(folder.path()), 0);
        let (plan, mut child) = sleeper(folder.path());
        let failure = await_ready(&mut child, &plan, Duration::from_millis(400), &|| 0)
            .err()
            .unwrap();
        assert_eq!(failure.code, TIMEOUT);
        stop(&mut child, &plan, Duration::ZERO, Duration::from_secs(5));
    }

    #[test]
    fn a_sid_that_exits_first_is_reported_with_the_end_of_its_log() {
        let folder = tempfile::tempdir().unwrap();
        let plan = Plan {
            program: "/bin/sh".into(),
            args: ["-c", "echo engine failed to start >&2; exit 3"]
                .map(OsString::from)
                .to_vec(),
            data_dir: folder.path().to_path_buf(),
            cdp_port: None,
            owner: None,
        };
        let mut child = plan.command().unwrap().spawn().unwrap();
        let failure = await_ready(&mut child, &plan, Duration::from_secs(10), &|| 0)
            .err()
            .unwrap();
        assert_eq!(failure.code, FAILED);
        assert_eq!(failure.kind, "exited");
        assert!(
            failure.message.contains("engine failed to start"),
            "{}",
            failure.message
        );
    }

    #[test]
    fn devtools_is_read_from_json_version_over_plain_http() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for stream in listener.incoming().take(2) {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0u8; 1];
                    if std::io::Read::read(&mut stream, &mut byte).unwrap() == 0 {
                        break;
                    }
                    request.push(byte[0]);
                }
                let first = String::from_utf8_lossy(&request)
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let body = r#"{"Browser":"Chrome/158","webSocketDebuggerUrl":"ws://127.0.0.1:1/devtools/browser/abc"}"#;
                let answer = if first.starts_with("GET /json/version HTTP/1.0") {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                } else {
                    "HTTP/1.1 404 Not Found\r\n\r\n".to_owned()
                };
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        assert_eq!(
            devtools_websocket(port).unwrap(),
            "ws://127.0.0.1:1/devtools/browser/abc"
        );
        assert!(http_get(port, "/nothing").is_err());
        assert!(devtools_websocket(free_port().unwrap()).is_err());
    }

    #[test]
    fn a_command_gets_the_environment_and_its_exit_code_comes_back() {
        let envs = [("SID_DATA_DIR", OsString::from("/tmp/sid-x"))];
        let command = |script: &str| ["/bin/sh", "-c", script].map(OsString::from).to_vec();
        assert_eq!(run_command(&command("exit 0"), &envs, &|| 0).unwrap(), 0);
        assert_eq!(run_command(&command("exit 7"), &envs, &|| 0).unwrap(), 7);
        assert_eq!(
            run_command(
                &command(r#"[ "$SID_DATA_DIR" = /tmp/sid-x ]"#),
                &envs,
                &|| 0
            )
            .unwrap(),
            0
        );
        assert_eq!(
            run_command(&command("kill -9 $$"), &envs, &|| 0).unwrap(),
            137
        );
        let missing = run_command(&[OsString::from("/no/such/program")], &envs, &|| 0)
            .err()
            .unwrap();
        assert_eq!(missing.kind, "command");
    }

    #[test]
    fn a_signal_that_stops_the_launcher_goes_on_to_the_command() {
        let command = [
            "/bin/sh",
            "-c",
            "trap 'exit 42' TERM; while :; do sleep 0.05; done",
        ]
        .map(OsString::from)
        .to_vec();
        let started = Instant::now();
        let code = run_command(&command, &[], &|| {
            if started.elapsed() > Duration::from_millis(300) {
                libc::SIGTERM
            } else {
                0
            }
        })
        .unwrap();
        assert_eq!(code, 42);
    }

    #[test]
    fn sid_quit_waits_for_the_process_and_deletes_only_a_marked_folder() {
        // A fake Sid in this very process: it reports a pid that is already gone.
        let gone = Command::new("/bin/sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let gone_pid = i32::try_from(gone.id()).unwrap();
        let mut gone = gone;
        gone.wait().unwrap();
        assert!(!process_exists(gone_pid));
        assert!(process_exists(i32::try_from(std::process::id()).unwrap()));

        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("owned");
        fs::create_dir_all(&data).unwrap();
        let (events, incoming) = mpsc::channel();
        let _server = Server::start(&socket_path(&data), events, Arc::new(|_| true)).unwrap();
        thread::spawn(move || {
            while let Ok(event) = incoming.recv() {
                if let Event::Request { request, reply } = event {
                    let answer = if request.method == "status" {
                        json!({ "pid": gone_pid, "automation": true })
                    } else {
                        json!({ "quitting": true })
                    };
                    let _ = reply.send(Response::answer(request.id, Ok(answer)));
                }
            }
        });
        let session = |data: &Path| Session::new(socket_path(data), None, "cli");

        // Not marked: it is quit, and the folder stays.
        let answer = quit(&data, &mut session(&data), Duration::from_secs(5)).unwrap();
        assert_eq!(answer["quit"], true);
        assert_eq!(answer["removed_data_dir"], false);
        assert!(data.is_dir());

        // Marked as temporary by sid launch: the folder goes.
        fs::write(data.join(TEMPORARY_MARK), b"").unwrap();
        let answer = quit(&data, &mut session(&data), Duration::from_secs(5)).unwrap();
        assert_eq!(answer["removed_data_dir"], true);
        assert!(!data.exists());
    }

    #[test]
    fn a_sid_the_person_runs_is_never_quit_from_the_command_line() {
        let folder = tempfile::tempdir().unwrap();
        let (events, incoming) = mpsc::channel();
        let _server =
            Server::start(&socket_path(folder.path()), events, Arc::new(|_| true)).unwrap();
        thread::spawn(move || {
            while let Ok(event) = incoming.recv() {
                if let Event::Request { request, reply } = event {
                    let _ = reply.send(Response::answer(
                        request.id,
                        Ok(json!({ "pid": 1, "automation": false })),
                    ));
                }
            }
        });
        let mut session = Session::new(socket_path(folder.path()), None, "cli");
        let failure = quit(folder.path(), &mut session, Duration::from_secs(1))
            .err()
            .unwrap();
        assert_eq!(failure.kind, "not_owned");
        assert!(folder.path().is_dir());
    }

    fn command(script: &str) -> Vec<OsString> {
        ["/bin/sh", "-c", script].map(OsString::from).to_vec()
    }

    /// Sid's control socket, which comes up a moment after the process starts: a launch looks
    /// for a Sid that is there already before it starts one. The server arrives on the channel.
    fn fake_app_soon(path: PathBuf, tabs: u64) -> mpsc::Receiver<(Server, mpsc::Receiver<String>)> {
        let (sent, received) = mpsc::channel();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            let _ = sent.send(fake_app(&path, tabs));
        });
        received
    }

    #[test]
    fn a_command_runs_with_sid_up_then_sid_is_quit_and_the_temporary_folder_goes() {
        let options = Options {
            command: command("exit 3"),
            ..Options::default()
        };
        let folder = Folder::prepare(&options).unwrap();
        let path = folder.path.clone();
        let app = fake_app_soon(socket_path(&path), 1);
        let plan = sleeper_plan(&path);
        let code = see_through(&options, folder, &plan, &|| 0, Duration::from_millis(100)).unwrap();
        assert_eq!(code, 3, "the command's own exit code");
        assert!(!path.exists(), "the temporary folder is deleted");
        let (_server, requests) = app.recv().unwrap();
        let seen: Vec<String> = requests.try_iter().collect();
        assert!(seen.contains(&"quit".to_owned()), "{seen:?}");
    }

    #[test]
    fn keep_leaves_the_temporary_folder_after_a_launch_and_after_a_failed_one() {
        let options = Options {
            command: command("exit 0"),
            keep: true,
            ..Options::default()
        };
        let folder = Folder::prepare(&options).unwrap();
        let path = folder.path.clone();
        let app = fake_app_soon(socket_path(&path), 1);
        let plan = sleeper_plan(&path);
        let code = see_through(&options, folder, &plan, &|| 0, Duration::from_millis(100)).unwrap();
        assert_eq!(code, 0);
        assert!(path.is_dir(), "asked to stay");
        assert!(path.join("sid.log").is_file());
        drop(app.recv().unwrap());
        fs::remove_dir_all(&path).unwrap();

        // A launch that failed keeps it too: the log is what explains the failure.
        let folder = Folder::prepare(&options).unwrap();
        let path = folder.path.clone();
        let mut plan = sleeper_plan(&path);
        plan.program = "/no/such/sid".into();
        assert!(see_through(&options, folder, &plan, &|| 0, Duration::ZERO).is_err());
        assert!(path.is_dir());
        fs::remove_dir_all(&path).unwrap();
    }

    #[test]
    fn in_the_foreground_sid_runs_until_the_launcher_is_told_to_stop() {
        let options = Options::default();
        let folder = Folder::prepare(&options).unwrap();
        let path = folder.path.clone();
        let app = fake_app_soon(socket_path(&path), 1);
        let plan = sleeper_plan(&path);
        let started = Instant::now();
        let stop_after = Duration::from_millis(900);
        let code = see_through(
            &options,
            folder,
            &plan,
            &|| {
                if started.elapsed() > stop_after {
                    libc::SIGTERM
                } else {
                    0
                }
            },
            Duration::from_millis(100),
        )
        .unwrap();
        assert_eq!(code, 0);
        assert!(started.elapsed() >= stop_after);
        assert!(!path.exists());
        let (_server, requests) = app.recv().unwrap();
        assert!(requests.try_iter().any(|method| method == "quit"));
    }

    #[test]
    fn a_detached_sid_is_left_running_in_a_folder_marked_for_sid_quit() {
        let options = Options {
            detach: true,
            json: true,
            ..Options::default()
        };
        let folder = Folder::prepare(&options).unwrap();
        let path = folder.path.clone();
        let app = fake_app_soon(socket_path(&path), 1);
        let mut plan = sleeper_plan(&path);
        // The pid goes to a file in the data folder (the stand-in's own folder is the test's).
        let script = format!("echo $$ > '{}/child.pid'; exec sleep 60", path.display());
        plan.args = ["-c", script.as_str()].map(OsString::from).to_vec();
        let code = see_through(&options, folder, &plan, &|| 0, Duration::ZERO).unwrap();
        assert_eq!(code, 0);
        assert!(
            path.join(TEMPORARY_MARK).is_file(),
            "sid quit may delete it"
        );
        // It was not told to quit.
        let deadline = Instant::now() + Duration::from_secs(5);
        let pid = loop {
            if let Some(pid) = fs::read_to_string(path.join("child.pid"))
                .ok()
                .and_then(|text| text.trim().parse::<i32>().ok())
            {
                break pid;
            }
            assert!(
                Instant::now() < deadline,
                "the stand-in never wrote its pid"
            );
            thread::sleep(STEP);
        };
        assert!(process_exists(pid));
        // SAFETY: the pid is the stand-in's own.
        unsafe { libc::kill(pid, libc::SIGKILL) };
        let (_server, requests) = app.recv().unwrap();
        assert!(requests.try_iter().all(|method| method != "quit"));
        let _ = fs::remove_dir_all(&path);
    }

    #[test]
    fn a_folder_that_has_its_sid_already_is_not_launched_into() {
        let options = Options::default();
        let folder = Folder::prepare(&options).unwrap();
        let path = folder.path.clone();
        let (_server, _requests) = fake_app(&socket_path(&path), 1);
        let plan = sleeper_plan(&path);
        let failure = see_through(&options, folder, &plan, &|| 0, Duration::ZERO)
            .err()
            .unwrap();
        assert_eq!(failure.kind, "running");
        assert!(failure.message.contains("sid quit"), "{}", failure.message);
    }

    #[test]
    fn a_stop_while_sid_is_starting_ends_the_wait_at_once() {
        let folder = tempfile::tempdir().unwrap();
        let (_server, _requests) = fake_app(&socket_path(folder.path()), 0);
        let (plan, mut child) = sleeper(folder.path());
        let started = Instant::now();
        let failure = await_ready(&mut child, &plan, Duration::from_secs(30), &|| {
            if started.elapsed() > Duration::from_millis(200) {
                libc::SIGINT
            } else {
                0
            }
        })
        .err()
        .unwrap();
        assert_eq!(failure.kind, "interrupted");
        assert!(started.elapsed() < Duration::from_secs(10));
        stop(&mut child, &plan, Duration::ZERO, Duration::from_secs(5));
    }

    #[test]
    fn a_launch_that_cannot_start_its_program_says_so() {
        // Its temporary folder goes with the failure: the folder is dropped on the way out
        // (the folder test shows that dropping deletes it).
        let failure = launch(&Options::default(), "/no/such/sid".into(), &|| 0)
            .err()
            .unwrap();
        assert_eq!(failure.code, FAILED);
        assert!(
            failure.message.contains("could not be started"),
            "{}",
            failure.message
        );
    }
}
