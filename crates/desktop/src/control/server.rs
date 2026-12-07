//! The control socket in Sid's data folder. Only the person's own processes reach it (the
//! folder and the socket are theirs alone, and the kernel names each peer's user); a program
//! the person has not always allowed is asked about before its first request, and every
//! request goes to the app, which answers it.

use std::{
    collections::HashMap,
    fs,
    io::{self, BufReader},
    os::unix::{
        fs::PermissionsExt as _,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

use serde_json::json;

use super::{
    identity::{self, Program},
    protocol::{self, Hello, Request, Response, VERSION},
};

/// How long a connection waits for the person to answer whether its program may control Sid.
const APPROVAL: Duration = Duration::from_secs(120);
/// How long a request waits for the app.
const ANSWER: Duration = Duration::from_secs(90);
/// How long a new connection has to say hello.
const HELLO: Duration = Duration::from_secs(10);
/// Connections at once.
const CONNECTIONS: usize = 8;

/// What the server tells the app.
pub(crate) enum Event {
    /// A program the person has not always allowed wants to connect. The answer goes back on
    /// `answer`; none in time is a no.
    Ask {
        program: Program,
        client: String,
        answer: mpsc::Sender<Decision>,
    },
    Connected {
        connection: u64,
        program: Program,
        client: String,
    },
    Request {
        request: Request,
        reply: mpsc::Sender<Response>,
    },
    Disconnected {
        connection: u64,
    },
    /// The program that started this Sid (`sid launch`) is gone: Sid quits with it.
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Deny,
    /// This connection only.
    Once,
    /// This one and every later one of the program.
    Always,
}

/// The listening socket; dropping it stops the server and closes its connections.
pub(crate) struct Server {
    path: PathBuf,
    stopped: Arc<AtomicBool>,
    open: Arc<Mutex<HashMap<u64, UnixStream>>>,
}

impl Server {
    /// Listens at `path`, which must not be served by another Sid. `allowed` says whether a
    /// program connects without being asked.
    pub(crate) fn start(
        path: &Path,
        events: mpsc::Sender<Event>,
        allowed: Arc<dyn Fn(&Program) -> bool + Send + Sync>,
    ) -> io::Result<Self> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        if path.exists() {
            // A socket no Sid answers on is left from a crash.
            if UnixStream::connect(path).is_ok() {
                return Err(io::Error::other(
                    "Another Sid already listens for programs.",
                ));
            }
            fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        let stopped = Arc::new(AtomicBool::new(false));
        let open: Arc<Mutex<HashMap<u64, UnixStream>>> = Arc::default();
        let next = Arc::new(AtomicU64::new(1));
        {
            let (stopped, open) = (stopped.clone(), open.clone());
            thread::Builder::new()
                .name("sid-control".into())
                .spawn(move || {
                    for stream in listener.incoming() {
                        if stopped.load(Ordering::Acquire) {
                            break;
                        }
                        let Ok(stream) = stream else {
                            continue;
                        };
                        let full = open.lock().map_or(true, |open| open.len() >= CONNECTIONS);
                        if full {
                            let _ = protocol::write(
                                &mut &stream,
                                &json!({ "error": "Too many programs are connected to Sid." }),
                            );
                            continue;
                        }
                        let connection = next.fetch_add(1, Ordering::Relaxed);
                        let (events, allowed, open, stopped) = (
                            events.clone(),
                            allowed.clone(),
                            open.clone(),
                            stopped.clone(),
                        );
                        let _ = thread::Builder::new()
                            .name("sid-control-connection".into())
                            .spawn(move || {
                                serve(stream, connection, &events, &*allowed, &open, &stopped)
                            });
                    }
                })?;
        }
        Ok(Self {
            path: path.to_path_buf(),
            stopped,
            open,
        })
    }

    /// Closes one connection, as the person asked from Sid.
    pub(crate) fn disconnect(&self, connection: u64) {
        if let Some(stream) = self
            .open
            .lock()
            .ok()
            .and_then(|mut open| open.remove(&connection))
        {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Ok(mut open) = self.open.lock() {
            for (_, stream) in open.drain() {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }
        // Wakes the accepting thread, which then sees the stop.
        let _ = UnixStream::connect(&self.path);
        let _ = fs::remove_file(&self.path);
    }
}

fn serve(
    stream: UnixStream,
    connection: u64,
    events: &mpsc::Sender<Event>,
    allowed: &(dyn Fn(&Program) -> bool + Send + Sync),
    open: &Mutex<HashMap<u64, UnixStream>>,
    stopped: &AtomicBool,
) {
    let refuse = |stream: &UnixStream, error: &str| {
        let _ = protocol::write(&mut &*stream, &json!({ "error": error }));
    };
    // Another user's process is not told anything.
    let Ok(Some((_, program))) = identity::peer(&stream) else {
        return;
    };
    let _ = stream.set_read_timeout(Some(HELLO));
    let Ok(reading) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reading);
    let hello = match protocol::read::<Hello>(&mut reader) {
        Ok(Some(hello)) => hello,
        _ => return refuse(&stream, "Say hello first."),
    };
    if hello.version != VERSION {
        return refuse(
            &stream,
            "This sid command and the running Sid are different versions: use the command of the Sid that is running.",
        );
    }
    let client: String = hello.client.chars().take(16).collect();
    if !allowed(&program) {
        let (answer, decision) = mpsc::channel();
        if events
            .send(Event::Ask {
                program: program.clone(),
                client: client.clone(),
                answer,
            })
            .is_err()
        {
            return;
        }
        match decision.recv_timeout(APPROVAL) {
            Ok(Decision::Once | Decision::Always) => {}
            _ => {
                return refuse(
                    &stream,
                    &format!("The person did not allow {} to control Sid.", program.name),
                );
            }
        }
    }
    if stopped.load(Ordering::Acquire) {
        return;
    }
    let Ok(kept) = stream.try_clone() else {
        return;
    };
    if let Ok(mut open) = open.lock() {
        open.insert(connection, kept);
    }
    let _ = stream.set_read_timeout(None);
    let ok = protocol::write(
        &mut &stream,
        &json!({ "ok": true, "sid": env!("CARGO_PKG_VERSION"), "program": program.name }),
    );
    if ok.is_err()
        || events
            .send(Event::Connected {
                connection,
                program,
                client,
            })
            .is_err()
    {
        return;
    }
    loop {
        let request = match protocol::read::<Request>(&mut reader) {
            Ok(Some(request)) => request,
            Ok(None) | Err(_) => break,
        };
        let id = request.id;
        let (reply, answer) = mpsc::channel();
        if events.send(Event::Request { request, reply }).is_err() {
            break;
        }
        let response = match answer.recv_timeout(ANSWER) {
            Ok(response) => response,
            Err(RecvTimeoutError::Timeout) => {
                Response::answer(id, Err("Sid did not answer in time.".into()))
            }
            Err(RecvTimeoutError::Disconnected) => {
                Response::answer(id, Err("Sid stopped answering.".into()))
            }
        };
        if protocol::write(&mut &stream, &response).is_err() {
            break;
        }
    }
    if let Ok(mut open) = open.lock() {
        open.remove(&connection);
    }
    let _ = events.send(Event::Disconnected { connection });
}

/// Where the socket is: `control.sock` in Sid's data folder.
pub(crate) fn socket_path(data: &Path) -> PathBuf {
    data.join("control.sock")
}
