//! The platform's HTTP stack as a transport, and the small helpers around it.

use super::*;

pub(super) struct PlatformTransport(pub(super) Arc<dyn MobileAccountTransport>);

impl Transport for PlatformTransport {
    fn execute(&self, request: HttpRequest) -> account::Result<HttpResponse> {
        let response = self
            .0
            .request(MobileAccountRequest {
                method: request.method.as_str().into(),
                url: request.url,
                headers: request.headers.into_iter().collect(),
                body: request.body.unwrap_or_default(),
                timeout_seconds: request.timeout.as_secs().try_into().unwrap_or(u32::MAX),
            })
            .map_err(|_| Error::Network("mobile account request did not complete".into()))?;
        if response.body.len() as u64 > account::transport::MAX_RESPONSE {
            return Err(Error::Network(
                "mobile account response was too large".into(),
            ));
        }
        Ok(HttpResponse {
            status: response.status,
            headers: response.headers.into_iter().collect(),
            body: response.body,
        })
    }

    fn stream(&self, _: HttpRequest) -> account::Result<HttpStream> {
        Err(Error::Network(
            "mobile calls use foreground and background polling".into(),
        ))
    }
}

pub(super) fn error(error: Error) -> SyncError {
    match error.kind() {
        ErrorKind::SignedOut => SyncError::NotSignedIn,
        ErrorKind::Offline => SyncError::Unavailable,
        kind => SyncError::Failed {
            reason: format!("{kind:?}"),
        },
    }
}

pub(super) fn server_address(value: &str) -> Option<String> {
    let value = value.trim();
    if value.len() > 400 || value.contains('\\') {
        return None;
    }
    let url = Url::parse(value).ok()?;
    if !valid_page(url.as_str()) || url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    let loopback = match url.host()? {
        Host::Domain(host) => host == "localhost" || host.ends_with(".localhost"),
        Host::Ipv4(host) => host == std::net::Ipv4Addr::LOCALHOST,
        Host::Ipv6(host) => host.is_loopback(),
    };
    (url.scheme() == "https" || loopback).then(|| url.as_str().trim_end_matches('/').to_owned())
}

pub(super) fn valid_page(address: &str) -> bool {
    address.len() <= 4096
        && Url::parse(address).is_ok_and(|url| {
            matches!(url.scheme(), "https" | "http")
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

pub(super) fn safe_title(title: &str) -> String {
    title
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect()
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

pub(super) fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}
