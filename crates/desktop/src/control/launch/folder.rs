use super::*;

/// A data folder for one launch.
pub(super) struct Folder {
    pub(super) path: PathBuf,
    /// The temporary folder this launch made; dropping it deletes it.
    pub(super) temporary: Option<TempDir>,
}

impl Folder {
    pub(super) fn prepare(options: &Options) -> Result<Self, Failure> {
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
    pub(super) fn disposable(&self, options: &Options) -> bool {
        self.temporary.is_some() && !options.keep
    }

    /// What becomes of the folder when the launch is over: a temporary one goes, unless it was
    /// asked to stay (or was handed on to a detached Sid).
    pub(super) fn finish(mut self, keep: bool) {
        if keep && let Some(temporary) = self.temporary.take() {
            eprintln!(
                "sid: the data folder stays at {}",
                temporary.keep().display()
            );
        }
    }
}
