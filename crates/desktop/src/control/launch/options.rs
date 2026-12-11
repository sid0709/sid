use super::*;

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
