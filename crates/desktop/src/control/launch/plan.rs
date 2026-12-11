use super::*;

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
    pub(super) fn new(
        options: &Options,
        program: PathBuf,
        folder: &Folder,
    ) -> Result<Self, Failure> {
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

    pub(super) fn socket(&self) -> PathBuf {
        socket_path(&self.data_dir)
    }

    pub(super) fn log(&self) -> PathBuf {
        self.data_dir.join("sid.log")
    }

    /// The environment of the Sid: the owner's variables and nothing it should not inherit.
    pub(super) fn command(&self) -> io::Result<Command> {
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
pub(super) fn free_port() -> io::Result<u16> {
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port();
    if port < 1024 {
        return Err(io::Error::other("the system gave a port below 1024"));
    }
    Ok(port)
}
