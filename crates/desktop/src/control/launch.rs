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

mod folder;
mod options;
mod plan;
mod process;
mod quit;
mod ready;
mod report;
mod run;
#[cfg(test)]
mod tests;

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

pub(crate) use self::{
    options::{Options, parse},
    plan::Plan,
    process::process_exists,
    quit::quit,
    run::run,
};
use self::{
    folder::Folder,
    process::{catch_signals, exit_code, exited_within, run_command, stop},
    plan::free_port,
    ready::{Cdp, Ready, await_ready, devtools_websocket, http_get, log_tail},
    report::{ready_json, say_ready},
    run::{Outcome, launch, run_launch, see_through, watch},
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

