//! Which program is on the other end of a control connection. The kernel names the peer's
//! process and user; the program asked about is the app that started it, found by walking up
//! from that process: the CLI and the MCP server are this very binary, run by a terminal or an
//! AI app, and it is that app the person allows or not.

use std::{
    io,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
};

/// Ancestors looked at, at most.
const DEEPEST: usize = 24;

/// A program that asks to control Sid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Program {
    /// What the person is shown: an app's name, or an executable's.
    pub name: String,
    /// What an approval is kept under: an app bundle's path, or an executable's.
    pub path: PathBuf,
}

/// The peer of a connection: its process and the program it acts for. `None` when the peer
/// runs as another user, or cannot be told.
pub(crate) fn peer(stream: &UnixStream) -> io::Result<Option<(i32, Program)>> {
    let (pid, uid) = os::peer(stream)?;
    // SAFETY: getuid has no preconditions and cannot fail.
    if uid != unsafe { libc::getuid() } {
        return Ok(None);
    }
    let own = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .unwrap_or_default();
    let mut chain = Vec::new();
    let mut current = pid;
    while chain.len() < DEEPEST && current > 1 {
        let Some((parent, path)) = os::process(current) else {
            break;
        };
        chain.push(path);
        current = parent;
    }
    Ok(choose(&chain, &own).map(|program| (pid, program)))
}

/// Shells run what the person or a program asked; the program asked about is above them.
const SHELLS: &[&str] = &[
    "sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "login", "env", "sudo",
];

/// The program a chain of processes (the peer first, then its parents) acts for: the first
/// app bundle above it on the Mac, else the first process that is neither Sid's own binary
/// nor a shell, else the peer itself.
fn choose(chain: &[PathBuf], own: &Path) -> Option<Program> {
    for path in chain {
        if let Some(bundle) = app_bundle(path) {
            if is_own_bundle(&bundle, own) {
                continue;
            }
            return Some(program(&bundle));
        }
    }
    chain
        .iter()
        .find(|path| {
            path.as_path() != own
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| !SHELLS.contains(&name))
        })
        .or_else(|| chain.first())
        .map(|path| program(path))
}

/// The `.app` bundle an executable lives in, as `/Applications/Claude.app`.
fn app_bundle(path: &Path) -> Option<PathBuf> {
    let mut bundle = None;
    for ancestor in path.ancestors() {
        if ancestor
            .extension()
            .is_some_and(|extension| extension == "app")
        {
            // The outermost bundle: helpers live inside their app's bundle.
            bundle = Some(ancestor.to_path_buf());
        }
    }
    bundle
}

fn is_own_bundle(bundle: &Path, own: &Path) -> bool {
    own.starts_with(bundle)
}

fn program(path: &Path) -> Program {
    let name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("A program")
        .to_owned();
    Program {
        name,
        path: path.to_path_buf(),
    }
}

#[cfg(target_os = "macos")]
mod os {
    use std::{
        io,
        os::{fd::AsRawFd as _, unix::net::UnixStream},
        path::PathBuf,
    };

    pub(super) fn peer(stream: &UnixStream) -> io::Result<(i32, u32)> {
        let fd = stream.as_raw_fd();
        let mut pid: libc::pid_t = 0;
        let mut length = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
        // SAFETY: the buffer and its length describe `pid`; the socket is open.
        let found = unsafe {
            libc::getsockopt(
                fd,
                libc::SOL_LOCAL,
                libc::LOCAL_PEERPID,
                (&raw mut pid).cast(),
                &mut length,
            )
        };
        if found != 0 {
            return Err(io::Error::last_os_error());
        }
        let (mut uid, mut gid) = (0, 0);
        // SAFETY: both out-pointers are valid; the socket is open.
        if unsafe { libc::getpeereid(fd, &mut uid, &mut gid) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((pid, uid))
    }

    /// A process's parent and executable.
    pub(super) fn process(pid: i32) -> Option<(i32, PathBuf)> {
        // SAFETY: proc_bsdinfo is plain data; zero is a valid value of each field.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
        // SAFETY: the buffer is a proc_bsdinfo of the size given.
        let read = unsafe {
            libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size)
        };
        if read != size {
            return None;
        }
        let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer holds PROC_PIDPATHINFO_MAXSIZE bytes.
        let length =
            unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
        if length <= 0 {
            return None;
        }
        buffer.truncate(length as usize);
        let path = PathBuf::from(String::from_utf8(buffer).ok()?);
        Some((info.pbi_ppid as i32, path))
    }
}

#[cfg(target_os = "linux")]
mod os {
    use std::{
        fs, io,
        os::{fd::AsRawFd as _, unix::net::UnixStream},
        path::PathBuf,
    };

    pub(super) fn peer(stream: &UnixStream) -> io::Result<(i32, u32)> {
        let mut credentials = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: the buffer and its length describe `credentials`; the socket is open.
        let found = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut credentials).cast(),
                &mut length,
            )
        };
        if found != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((credentials.pid, credentials.uid))
    }

    pub(super) fn process(pid: i32) -> Option<(i32, PathBuf)> {
        let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let parent = status
            .lines()
            .find_map(|line| line.strip_prefix("PPid:"))?
            .trim()
            .parse()
            .ok()?;
        let path = fs::read_link(format!("/proc/{pid}/exe")).ok()?;
        Some((parent, path))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod os {
    use std::{io, os::unix::net::UnixStream, path::PathBuf};

    pub(super) fn peer(_stream: &UnixStream) -> io::Result<(i32, u32)> {
        Err(io::Error::other(
            "Sid cannot tell which program connected here.",
        ))
    }

    pub(super) fn process(_pid: i32) -> Option<(i32, PathBuf)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn an_app_above_the_cli_is_the_program() {
        let own = Path::new("/Applications/Sid.app/Contents/MacOS/sid");
        let chain = paths(&[
            "/Applications/Sid.app/Contents/MacOS/sid",
            "/bin/zsh",
            "/Applications/Claude.app/Contents/Frameworks/Claude Helper.app/Contents/MacOS/Claude Helper",
            "/Applications/Claude.app/Contents/MacOS/Claude",
        ]);
        let program = choose(&chain, own).unwrap();
        assert_eq!(program.name, "Claude");
        assert_eq!(program.path, Path::new("/Applications/Claude.app"));
    }

    #[test]
    fn without_an_app_the_first_program_past_shells_is_asked_about() {
        let own = Path::new("/usr/local/bin/sid");
        let chain = paths(&[
            "/usr/local/bin/sid",
            "/usr/bin/bash",
            "/usr/bin/node",
            "/sbin/init",
        ]);
        assert_eq!(choose(&chain, own).unwrap().name, "node");
        let alone = paths(&["/usr/local/bin/sid"]);
        assert_eq!(choose(&alone, own).unwrap().name, "sid");
        assert!(choose(&[], own).is_none());
    }
}
