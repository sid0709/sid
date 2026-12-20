//! What the update asks of Sid's download server: the feed that names the latest release, the files
//! of a release, and their checksums.

use super::*;

/// `latest.json`: what the server says the newest release is (`{"version": "1.2.3", ...}`), or
/// none when nothing has been published yet.
pub(super) fn latest_release(agent: &ureq::Agent) -> Result<Option<Value>, String> {
    let mut response = match get(agent, LATEST_RELEASE, Some(SMALL_FILE_TIME)).call() {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(_) => return Err("Could not check the download server for a Sid update.".into()),
    };
    serde_json::from_reader::<_, Value>(
        response
            .body_mut()
            .with_config()
            .limit(MAX_TEXT_BYTES)
            .reader(),
    )
    .map(Some)
    .map_err(|_| "The download server returned an invalid release.".into())
}

/// The version `latest.json` names.
pub(super) fn feed_version(feed: &Value) -> Result<Version, String> {
    let tag = feed["version"]
        .as_str()
        .ok_or("The download server did not name a release version.")?;
    Version::parse(tag.strip_prefix('v').unwrap_or(tag))
        .map_err(|_| "The published release has an invalid version.".into())
}

/// A request for `url` as Sid, over `agent`. The agent of a route follows no redirect
/// (`AppRoute::agent`) and a server may answer the address of a file with one, so up to
/// `REDIRECTS` are followed for this request alone; `limit` is how long it may take, or the
/// agent's own time when there is none.
pub(super) fn get(
    agent: &ureq::Agent,
    url: &str,
    limit: Option<Duration>,
) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    let mut config = agent.get(url).config().max_redirects(REDIRECTS);
    if let Some(limit) = limit {
        config = config.timeout_global(Some(limit));
    }
    config.build().header("User-Agent", "Sid")
}

/// This platform's package of the newest release, when this copy can be replaced in place.
pub(super) fn package_for() -> Option<Package> {
    let (installed, executable) = installed_copy().ok()?;
    Some(Package {
        archive: asset(&archive_name(env::consts::OS, env::consts::ARCH)?),
        checksums: asset(CHECKSUMS),
        signature: Some(asset(signature::SIGNATURE_ASSET)),
        installed,
        executable,
    })
}

/// The release file called `name`, which is only ever served from the download folder.
pub(super) fn asset(name: &str) -> Asset {
    Asset {
        name: name.to_owned(),
        url: format!("{DOWNLOAD_PREFIX}{name}"),
    }
}

/// Archive names produced by `packaging/build.py`.
pub(super) fn archive_name(os: &str, arch: &str) -> Option<String> {
    let arch = match arch {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => return None,
    };
    match os {
        "macos" => Some(format!("SID-macos-{arch}.zip")),
        "windows" => Some(format!("SID-windows-{arch}.zip")),
        "linux" => Some(format!("SID-linux-{arch}.tar.gz")),
        _ => None,
    }
}

/// A small file of the release, called `what` in the messages, of at most `limit` bytes.
pub(super) fn read_bytes(
    agent: &ureq::Agent,
    url: &str,
    limit: u64,
    what: &str,
) -> Result<Vec<u8>, String> {
    let mut response = get(agent, url, Some(SMALL_FILE_TIME))
        .call()
        .map_err(|_| format!("Could not download the {what}."))?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|_| format!("The {what} could not be read."))?;
    Ok(bytes)
}

pub(super) fn download_to(agent: &ureq::Agent, url: &str, path: &Path) -> Result<(), String> {
    let mut response = get(agent, url, Some(ARCHIVE_TIME))
        .call()
        .map_err(|_| "Could not download the Sid update.")?;
    let mut file = fs::File::create(path).map_err(|_| "Could not save the Sid update.")?;
    io::copy(
        &mut response
            .body_mut()
            .with_config()
            .limit(MAX_ARCHIVE_BYTES)
            .reader(),
        &mut file,
    )
    .map_err(|_| "The Sid update download failed or was too large.")?;
    Ok(())
}

/// Finds the expected digest in `sha256sum` output, which may use text or binary mode markers.
pub(super) fn checksum_for(sums: &str, name: &str) -> Result<String, String> {
    sums.lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let digest = parts.next()?;
            let file = parts.next()?.trim_start_matches('*');
            let well_formed =
                digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
            (file == name && well_formed).then(|| digest.to_ascii_lowercase())
        })
        .ok_or_else(|| format!("The release has no checksum for {name}."))
}

pub(super) fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|_| "Could not read the downloaded update.")?;
    let mut context = Context::new(&SHA256);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| "Could not read the downloaded update.")?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Ok(context
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}
