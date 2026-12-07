//! Tor as a child process of Sid: started on random loopback ports with a torrc of Sid's own,
//! watched through its control port until it can carry traffic, and stopped when Sid is done.
//!
//! `Tor::poll` never blocks: a thread follows the control port and the log, and tells the window
//! how far Tor has come. The window opens no page of a Tor window before `Phase::Ready`; until then
//! its pages have no way out (`ProxyRoute::Pending` in the engine).

use std::{
    collections::VecDeque,
    fs,
    io::{self, BufRead, BufReader},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    bootstrap::{self, Progress},
    control::{self, Control},
    torrc,
};

/// How long Tor is given to open its control port.
const CONTROL_WAIT: Duration = Duration::from_secs(30);
/// How long Tor is given to stop before it is ended.
const STOP_WAIT: Duration = Duration::from_secs(3);
/// The lines of Tor's log kept to say why it failed.
const KEPT_LINES: usize = 12;

/// Where Tor stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Started; nothing is known yet.
    Starting,
    /// Making its first circuit: how far.
    Bootstrapping(Progress),
    /// It carries traffic on this loopback port.
    Ready { socks_port: u16 },
    /// It stopped, or could not start. What is said is Tor's own, in English.
    Failed(String),
}

impl Phase {
    /// The phase after hearing `next`: progress only goes forward, and an end stays an end.
    fn then(self, next: Phase, socks_port: u16) -> Phase {
        match (&self, next) {
            (Phase::Failed(_), _) => self,
            (_, failed @ Phase::Failed(_)) => failed,
            (Phase::Ready { .. }, _) => self,
            (_, Phase::Bootstrapping(progress)) if progress.is_done() => {
                Phase::Ready { socks_port }
            }
            (Phase::Bootstrapping(known), Phase::Bootstrapping(progress))
                if progress.percent < known.percent =>
            {
                self
            }
            (_, next) => next,
        }
    }
}

/// A running Tor.
pub struct Tor {
    child: Child,
    updates: Receiver<Phase>,
    phase: Phase,
    socks_port: u16,
    /// A second hand on the control connection, for saying "shut down".
    control: Arc<Mutex<Option<TcpStream>>>,
    stopping: Arc<AtomicBool>,
    log: Arc<Mutex<VecDeque<String>>>,
}

impl Tor {
    /// Starts Tor from `binary`, with its own folder `data_dir`. Where the bundle came with geoip
    /// files, they are named.
    pub fn start(
        binary: &Path,
        data_dir: &Path,
        geoip: Option<&Path>,
        geoip6: Option<&Path>,
    ) -> io::Result<Self> {
        fs::create_dir_all(data_dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Tor refuses a data folder others can read; the cookie is in it.
            fs::set_permissions(data_dir, fs::Permissions::from_mode(0o700))?;
        }
        // An old cookie is not trusted: Tor writes a new one.
        let _ = fs::remove_file(data_dir.join(torrc::COOKIE_FILE));
        let (socks_port, control_port) = torrc::pick_ports()?;
        let file = data_dir.join("torrc");
        fs::write(
            &file,
            torrc::render(&torrc::Settings {
                data_dir,
                socks_port,
                control_port,
                owner_pid: std::process::id(),
                geoip,
                geoip6,
            }),
        )?;
        let mut command = Command::new(binary);
        command
            .arg("-f")
            .arg(&file)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(folder) = binary.parent() {
            command.current_dir(folder);
            // The bundle's libraries are beside the program.
            #[cfg(target_os = "linux")]
            command.env("LD_LIBRARY_PATH", folder);
            #[cfg(target_os = "macos")]
            command.env("DYLD_LIBRARY_PATH", folder);
        }
        let mut child = command.spawn()?;
        let (send, updates) = mpsc::channel();
        let log = Arc::new(Mutex::new(VecDeque::new()));
        let stopping = Arc::new(AtomicBool::new(false));
        let control_slot = Arc::new(Mutex::new(None));
        if let Some(stdout) = child.stdout.take() {
            follow_log(stdout, send.clone(), log.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            follow_log(stderr, send.clone(), log.clone());
        }
        {
            let (stopping, slot) = (stopping.clone(), control_slot.clone());
            let cookie = data_dir.join(torrc::COOKIE_FILE);
            thread::Builder::new()
                .name("sid-tor-control".into())
                .spawn(move || {
                    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, control_port));
                    if let Err(error) = monitor(address, &cookie, &send, &stopping, &slot)
                        && !stopping.load(Ordering::Acquire)
                    {
                        let _ = send.send(Phase::Failed(error.to_string()));
                    }
                })?;
        }
        Ok(Self {
            child,
            updates,
            phase: Phase::Starting,
            socks_port,
            control: control_slot,
            stopping,
            log,
        })
    }

    /// Where Tor stands now. Does not wait.
    pub fn poll(&mut self) -> &Phase {
        while let Ok(next) = self.updates.try_recv() {
            self.phase =
                std::mem::replace(&mut self.phase, Phase::Starting).then(next, self.socks_port);
        }
        if !matches!(self.phase, Phase::Failed(_))
            && let Ok(Some(status)) = self.child.try_wait()
        {
            let said = self.said();
            self.phase = Phase::Failed(if said.is_empty() {
                format!("Tor stopped ({status}).")
            } else {
                said
            });
        }
        &self.phase
    }

    /// The loopback port Tor's SOCKS listener is on, once it is ready.
    pub fn socks_port(&self) -> Option<u16> {
        matches!(self.phase, Phase::Ready { .. }).then_some(self.socks_port)
    }

    /// What Tor last said that looks like a problem, or its last lines.
    fn said(&self) -> String {
        let log = self.log.lock().unwrap_or_else(|error| error.into_inner());
        let problems: Vec<&str> = log
            .iter()
            .map(String::as_str)
            .filter(|line| line.contains("[err]") || line.contains("[warn]"))
            .collect();
        let lines: Vec<&str> = if problems.is_empty() {
            log.iter().map(String::as_str).collect()
        } else {
            problems
        };
        lines
            .iter()
            .rev()
            .take(3)
            .rev()
            .copied()
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Stops Tor: it is asked to, and ended if it does not.
    pub fn shutdown(&mut self) {
        if self.stopping.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(stream) = self
            .control
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
        {
            let mut stream = stream;
            let _ = io::Write::write_all(&mut stream, b"SIGNAL SHUTDOWN\r\n");
        }
        let started = Instant::now();
        while started.elapsed() < STOP_WAIT {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(40));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Tor {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Reads Tor's output line by line: progress is told, and the last lines are kept.
fn follow_log(
    stream: impl io::Read + Send + 'static,
    send: Sender<Phase>,
    log: Arc<Mutex<VecDeque<String>>>,
) {
    let _ = thread::Builder::new()
        .name("sid-tor-log".into())
        .spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                if let Some(progress) = bootstrap::parse_log_line(&line) {
                    let _ = send.send(Phase::Bootstrapping(progress));
                }
                let mut log = log.lock().unwrap_or_else(|error| error.into_inner());
                if log.len() == KEPT_LINES {
                    log.pop_front();
                }
                log.push_back(line);
            }
        });
}

/// Connects to the control port, proves the cookie, and tells progress until the connection ends.
fn monitor(
    address: SocketAddr,
    cookie: &Path,
    send: &Sender<Phase>,
    stopping: &AtomicBool,
    slot: &Mutex<Option<TcpStream>>,
) -> io::Result<()> {
    let started = Instant::now();
    let stream = loop {
        match TcpStream::connect_timeout(&address, Duration::from_millis(500)) {
            Ok(stream) => break stream,
            Err(error) if started.elapsed() > CONTROL_WAIT => {
                return Err(io::Error::new(
                    error.kind(),
                    "Tor did not open its control port in time",
                ));
            }
            Err(_) => thread::sleep(Duration::from_millis(150)),
        }
        if stopping.load(Ordering::Acquire) {
            return Ok(());
        }
    };
    let cookie = read_cookie(cookie, started)?;
    *slot.lock().unwrap_or_else(|error| error.into_inner()) = Some(stream.try_clone()?);
    let mut control = Control::new(BufReader::new(stream.try_clone()?), stream);
    control.authenticate(&cookie)?;
    control.take_ownership()?;
    control.watch_bootstrap()?;
    if let Some(progress) = control.bootstrap_phase()? {
        let _ = send.send(Phase::Bootstrapping(progress));
    }
    for event in control.take_events() {
        if let Some(progress) = control::event_progress(&event) {
            let _ = send.send(Phase::Bootstrapping(progress));
        }
    }
    loop {
        let event = control.next_event()?;
        if let Some(progress) = control::event_progress(&event) {
            let _ = send.send(Phase::Bootstrapping(progress));
        }
    }
}

/// The cookie Tor wrote, which appears a moment after it starts.
fn read_cookie(path: &Path, started: Instant) -> io::Result<Vec<u8>> {
    loop {
        match fs::read(path) {
            Ok(cookie) if cookie.len() == 32 => return Ok(cookie),
            _ if started.elapsed() > CONTROL_WAIT => {
                return Err(io::Error::other("Tor did not write its control cookie"));
            }
            _ => thread::sleep(Duration::from_millis(100)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    use super::*;

    fn progress(percent: u8) -> Phase {
        Phase::Bootstrapping(Progress {
            percent,
            tag: "x".into(),
            summary: String::new(),
        })
    }

    #[test]
    fn progress_only_goes_forward_and_a_hundred_is_ready() {
        let mut phase = Phase::Starting;
        for (next, expected) in [
            (progress(10), progress(10)),
            (progress(45), progress(45)),
            (progress(30), progress(45)),
            (progress(100), Phase::Ready { socks_port: 9050 }),
            (progress(50), Phase::Ready { socks_port: 9050 }),
        ] {
            phase = phase.then(next, 9050);
            assert_eq!(phase, expected);
        }
    }

    #[test]
    fn a_failure_is_final_and_cuts_in_at_any_time() {
        let failed = Phase::Failed("it stopped".into());
        assert_eq!(failed.clone().then(progress(100), 1), failed);
        assert_eq!(progress(40).then(failed.clone(), 1), failed);
        assert_eq!(
            Phase::Ready { socks_port: 1 }.then(failed.clone(), 1),
            failed
        );
    }

    #[test]
    fn a_program_that_is_not_there_does_not_start() {
        let folder = tempfile::tempdir().unwrap();
        assert!(Tor::start(Path::new("/nonexistent/tor"), folder.path(), None, None).is_err());
    }

    /// A control port of a Tor that is pretending: it takes the cookie, answers what is asked, and
    /// tells bootstrap events.
    fn pretend_tor(cookie: Vec<u8>) -> (SocketAddr, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            let mut heard = Vec::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                let line = line.trim_end().to_owned();
                heard.push(line.clone());
                let reply: String = if line.starts_with("AUTHENTICATE") {
                    let hex: String = cookie.iter().map(|byte| format!("{byte:02x}")).collect();
                    if line == format!("AUTHENTICATE {hex}") {
                        "250 OK\r\n".into()
                    } else {
                        "515 Authentication failed\r\n".into()
                    }
                } else if line.starts_with("GETINFO status/bootstrap-phase") {
                    "250-status/bootstrap-phase=NOTICE BOOTSTRAP PROGRESS=10 TAG=conn_done SUMMARY=\"Connected\"\r\n250 OK\r\n".into()
                } else if line == "SIGNAL SHUTDOWN" {
                    break;
                } else {
                    "250 OK\r\n".into()
                };
                writer.write_all(reply.as_bytes()).unwrap();
                if line.starts_with("SETEVENTS") {
                    for percent in [50, 100] {
                        writer
                            .write_all(
                                format!("650 STATUS_CLIENT NOTICE BOOTSTRAP PROGRESS={percent} TAG=t SUMMARY=\"s\"\r\n")
                                    .as_bytes(),
                            )
                            .unwrap();
                    }
                }
            }
            heard
        });
        (address, handle)
    }

    #[test]
    fn the_monitor_proves_the_cookie_asks_for_progress_and_tells_it() {
        let folder = tempfile::tempdir().unwrap();
        let cookie: Vec<u8> = (0u8..32).collect();
        fs::write(folder.path().join(torrc::COOKIE_FILE), &cookie).unwrap();
        let (address, server) = pretend_tor(cookie);
        let (send, receive) = mpsc::channel();
        let stopping = Arc::new(AtomicBool::new(false));
        let slot = Arc::new(Mutex::new(None));
        let monitor_thread = {
            let (send, stopping, slot) = (send.clone(), stopping.clone(), slot.clone());
            let cookie = folder.path().join(torrc::COOKIE_FILE);
            thread::spawn(move || monitor(address, &cookie, &send, &stopping, &slot))
        };
        let mut seen = Vec::new();
        let mut phase = Phase::Starting;
        while !matches!(phase, Phase::Ready { .. }) {
            let next = receive
                .recv_timeout(Duration::from_secs(5))
                .expect("progress");
            if let Phase::Bootstrapping(progress) = &next {
                seen.push(progress.percent);
            }
            phase = phase.then(next, 4242);
        }
        assert_eq!(phase, Phase::Ready { socks_port: 4242 });
        assert_eq!(seen, [10, 50, 100]);
        // Shut down the way Tor::shutdown does: through the second hand on the connection.
        let mut stream = slot.lock().unwrap().take().unwrap();
        stopping.store(true, Ordering::Release);
        stream.write_all(b"SIGNAL SHUTDOWN\r\n").unwrap();
        let heard = server.join().unwrap();
        assert!(heard[0].starts_with("AUTHENTICATE "));
        assert_eq!(
            &heard[1..4],
            [
                "TAKEOWNERSHIP",
                "SETEVENTS STATUS_CLIENT",
                "GETINFO status/bootstrap-phase"
            ]
        );
        assert_eq!(heard.last().unwrap(), "SIGNAL SHUTDOWN");
        // The monitor ends when the connection does.
        let ended = monitor_thread.join().unwrap();
        assert!(ended.is_err());
        let mut rest = Vec::new();
        let _ = stream.read_to_end(&mut rest);
    }

    #[test]
    fn a_wrong_cookie_is_refused_and_said() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(torrc::COOKIE_FILE), [7u8; 32]).unwrap();
        let (address, server) = pretend_tor(vec![9u8; 32]);
        let (send, _receive) = mpsc::channel();
        let slot = Mutex::new(None);
        let error = monitor(
            address,
            &folder.path().join(torrc::COOKIE_FILE),
            &send,
            &AtomicBool::new(false),
            &slot,
        )
        .unwrap_err();
        assert!(error.to_string().contains("515"), "{error}");
        drop(slot);
        let _ = server.join();
    }
}
