//! Linux: a locked file marks the running Sid, and a Unix socket carries launches to it.

use std::{
    env,
    fs::{self, File, OpenOptions, Permissions, TryLockError},
    io,
    os::unix::{
        fs::PermissionsExt as _,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    sync::mpsc::Sender,
    thread,
    time::Duration,
};

use super::{Key, Launch, RETRY, serve};

/// Linux socket paths hold 107 bytes before their closing NUL.
const SOCKET_PATH_LIMIT: usize = 107;
const READ_TIMEOUT: Duration = Duration::from_secs(2);

/// Holds the lock while this Sid runs and removes its socket when it quits.
pub(super) struct Guard {
    socket: PathBuf,
    _lock: File,
}

impl Drop for Guard {
    fn drop(&mut self) {
        // Runs before the lock is released, so it never removes a later Sid's socket.
        let _ = fs::remove_file(&self.socket);
    }
}

/// Takes the lock, or `None` while another Sid holds it. The kernel releases it when that
/// Sid exits, however it exits.
pub(super) fn lock(key: &Key) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(key.root.join("instance.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

pub(super) fn listen(lock: File, key: &Key, launches: Sender<Launch>) -> io::Result<Guard> {
    let socket = socket_path(key)?;
    // The lock was free, so a socket left here belongs to a Sid that is gone.
    if let Err(error) = fs::remove_file(&socket)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error);
    }
    let listener = UnixListener::bind(&socket)?;
    let guard = Guard {
        socket,
        _lock: lock,
    };
    fs::set_permissions(&guard.socket, Permissions::from_mode(0o600))?;
    thread::Builder::new()
        .name("sid-launches".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(mut stream) => {
                        if stream.set_read_timeout(Some(READ_TIMEOUT)).is_ok() {
                            let _ = serve(&mut stream, &launches);
                        }
                    }
                    Err(_) => thread::sleep(RETRY),
                }
            }
        })?;
    Ok(guard)
}

pub(super) fn connect(key: &Key) -> io::Result<UnixStream> {
    UnixStream::connect(socket_path(key)?)
}

/// Prefers the data folder. A deeper folder falls back to the private runtime folder,
/// because a longer path cannot name a socket.
fn socket_path(key: &Key) -> io::Result<PathBuf> {
    let local = key.root.join("instance.sock");
    if local.as_os_str().len() <= SOCKET_PATH_LIMIT {
        return Ok(local);
    }
    env::var_os("XDG_RUNTIME_DIR")
        .map(|folder| PathBuf::from(folder).join(format!("sid-{}.sock", key.hash)))
        .filter(|path| path.as_os_str().len() <= SOCKET_PATH_LIMIT)
        .ok_or_else(|| io::Error::other("the data folder's path is too long for a socket"))
}
