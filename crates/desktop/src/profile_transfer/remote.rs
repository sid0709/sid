use std::{io::Read as _, time::Duration};

use base64::{Engine, engine::general_purpose::STANDARD};
use browser_core::ProfileTransfer;
use zeroize::Zeroizing;

use super::{LIMIT, seal, unseal};

pub(crate) struct Remote {
    endpoint: String,
    authorization: Option<Zeroizing<String>>,
}

impl Remote {
    pub(crate) fn new(endpoint: &str, user: &str, password: &str) -> Option<Self> {
        let mut url = url::Url::parse(endpoint.trim()).ok()?;
        if url.scheme() != "https"
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.path().ends_with('/')
            || user.contains(':')
            || user.len() > 256
            || password.len() > 1024
        {
            return None;
        }
        url.set_fragment(None);
        let authorization = if user.is_empty() && password.is_empty() {
            None
        } else {
            let credential = Zeroizing::new(format!("{user}:{password}"));
            Some(Zeroizing::new(format!(
                "Basic {}",
                STANDARD.encode(credential.as_bytes())
            )))
        };
        Some(Self {
            endpoint: url.into(),
            authorization,
        })
    }
}

pub(crate) fn synchronize(
    remote: Remote,
    mut local: ProfileTransfer,
    passphrase: &str,
) -> Result<ProfileTransfer, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut get = agent.get(&remote.endpoint);
    if let Some(header) = &remote.authorization {
        get = get.header("Authorization", header.as_str());
    }
    let mut response = get.call().map_err(|_| "Could not reach the sync server.")?;
    let revision = match response.status().as_u16() {
        200 => {
            let tag = response
                .headers()
                .get("ETag")
                .and_then(|value| value.to_str().ok())
                .filter(|tag| tag.starts_with('"') && tag.ends_with('"') && tag.len() > 2)
                .ok_or("The server must return a strong ETag for safe updates.")?
                .to_owned();
            let mut bytes = Vec::new();
            response
                .body_mut()
                .with_config()
                .limit(LIMIT)
                .reader()
                .read_to_end(&mut bytes)
                .map_err(|_| "Could not read the remote archive.")?;
            local.merge(&unseal(&bytes, passphrase)?);
            Some(tag)
        }
        404 => None,
        code => return Err(format!("The sync server returned HTTP {code}.")),
    };
    let archive = seal(&local, passphrase)?;
    let mut put = agent
        .put(&remote.endpoint)
        .header("Content-Type", "application/octet-stream");
    if let Some(header) = &remote.authorization {
        put = put.header("Authorization", header.as_str());
    }
    put = if let Some(tag) = revision {
        put.header("If-Match", &tag)
    } else {
        put.header("If-None-Match", "*")
    };
    let response = put
        .send(&archive)
        .map_err(|_| "Could not upload the encrypted archive.")?;
    match response.status().as_u16() {
        200 | 201 | 204 => Ok(local),
        409 | 412 => {
            Err("Another device updated the archive. Sync again to merge its changes.".into())
        }
        code => Err(format!(
            "The sync server could not save the archive (HTTP {code})."
        )),
    }
}
