//! One running Sid per data folder on Windows and Linux. A second launch hands its
//! arguments to that Sid and exits before CEF starts; macOS gets this from LaunchServices.

use std::{
    path::Path,
    sync::mpsc::{self, Receiver},
};
#[cfg(any(target_os = "windows", target_os = "linux"))]
use std::{
    env, fs,
    io::{self, BufRead as _, BufReader, Read, Write},
    sync::mpsc::Sender,
    thread,
    time::{Duration, Instant},
};

use super::command_line::Launch;

#[cfg(target_os = "windows")]
pub(super) mod keeper;
#[cfg(target_os = "windows")]
mod pipe;
#[cfg(target_os = "windows")]
use pipe as platform;
#[cfg(target_os = "linux")]
mod socket;
#[cfg(target_os = "linux")]
use socket as platform;

/// How long a second launch waits for the running Sid before it starts on its own.
#[cfg(any(target_os = "windows", target_os = "linux"))]
const HANDOFF_TIMEOUT: Duration = Duration::from_secs(2);
#[cfg(any(target_os = "windows", target_os = "linux"))]
const RETRY: Duration = Duration::from_millis(50);
/// A launch is its arguments as one line of JSON; this bounds what a connection may send.
#[cfg(any(target_os = "windows", target_os = "linux"))]
const MESSAGE_LIMIT: u64 = 1 << 20;
#[cfg(any(target_os = "windows", target_os = "linux"))]
const ACCEPTED: &str = "ok\n";

/// Keeps this process the running Sid until it is dropped.
#[derive(Default)]
pub(super) struct Instance {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    _guard: Option<platform::Guard>,
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub(super) fn claim(_root: &Path) -> Option<(Instance, Receiver<Launch>)> {
    Some((Instance::default(), mpsc::channel().1))
}

/// Makes this process the running Sid for `root`, whose later launches arrive on the
/// receiver. `None` means the running Sid took this launch, so this process should exit.
/// When neither works in time, this process starts on its own.
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(super) fn claim(root: &Path) -> Option<(Instance, Receiver<Launch>)> {
    let (launches, receiver) = mpsc::channel();
    let mut instance = Instance::default();
    if let Ok(key) = Key::new(root) {
        let message = launch_message();
        let deadline = Instant::now() + HANDOFF_TIMEOUT;
        loop {
            match platform::lock(&key) {
                Ok(Some(lock)) => {
                    match platform::listen(lock, &key, launches) {
                        Ok(guard) => instance._guard = Some(guard),
                        Err(error) => eprintln!("Sid: other launches cannot reach Sid: {error}"),
                    }
                    break;
                }
                Ok(None) if hand_off(&key, &message, deadline) => return None,
                // The running Sid may still be starting or quitting.
                Ok(None) if Instant::now() < deadline => thread::sleep(RETRY),
                _ => break,
            }
        }
    }
    Some((instance, receiver))
}

/// Names the lock and the channel after the data folder, so runs with their own
/// SID_DATA_DIR stay apart.
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[derive(Clone)]
struct Key {
    #[cfg(target_os = "linux")]
    root: std::path::PathBuf,
    hash: String,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
impl Key {
    fn new(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let root = fs::canonicalize(root)?;
        let digest = ring::digest::digest(
            &ring::digest::SHA256,
            root.to_string_lossy().as_bytes(),
        );
        let hash = digest.as_ref()[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Ok(Self {
            #[cfg(target_os = "linux")]
            root,
            hash,
        })
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn launch_message() -> String {
    let args: Vec<String> = env::args().skip(1).collect();
    serde_json::to_string(&args).unwrap_or_default() + "\n"
}

/// Sends this launch to the running Sid. The exchange runs on its own thread because a
/// pipe read cannot time out.
#[cfg(any(target_os = "windows", target_os = "linux"))]
fn hand_off(key: &Key, message: &str, deadline: Instant) -> bool {
    let (done, wait) = mpsc::channel();
    let (key, message) = (key.clone(), message.to_owned());
    let sent = thread::Builder::new().spawn(move || {
        let _ = done.send(exchange(&key, &message));
    });
    sent.is_ok()
        && wait
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .is_ok_and(|accepted| accepted.is_ok())
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn exchange(key: &Key, message: &str) -> io::Result<()> {
    let mut stream = platform::connect(key)?;
    stream.write_all(message.as_bytes())?;
    stream.flush()?;
    let mut reply = String::new();
    BufReader::new(stream.take(ACCEPTED.len() as u64)).read_line(&mut reply)?;
    if reply == ACCEPTED {
        Ok(())
    } else {
        Err(io::Error::other("the running Sid did not take the launch"))
    }
}

/// Reads one launch from a connection, queues it for the GPUI thread and confirms it.
/// Once Sid is quitting nothing is confirmed, so the other launch starts on its own.
#[cfg(any(target_os = "windows", target_os = "linux"))]
fn serve(stream: &mut (impl Read + Write), launches: &Sender<Launch>) -> io::Result<()> {
    let mut line = String::new();
    BufReader::new(Read::take(&mut *stream, MESSAGE_LIMIT)).read_line(&mut line)?;
    let args: Vec<String> = serde_json::from_str(&line).map_err(io::Error::other)?;
    launches
        .send(Launch::parse(args))
        .map_err(|_| io::Error::other("Sid is quitting"))?;
    stream.write_all(ACCEPTED.as_bytes())?;
    stream.flush()
}
