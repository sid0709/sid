use std::{env, time::Duration};

use url::{Host, Url};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Error {
    Retry(Duration),
    Refused,
}

pub(super) fn endpoint(text: &str) -> Option<Url> {
    let text = text.trim();
    if text.len() > 400 || text.contains('\\') {
        return None;
    }
    let url = Url::parse(text).ok()?;
    (url.host().is_some()
        && (url.scheme() == "https" || (url.scheme() == "http" && loopback(&url)))
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain("localhost")) => true,
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    }
}

pub(super) fn valid_key(key: &str) -> bool {
    (16..=128).contains(&key.len())
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.~-".contains(&byte))
}

pub(super) fn send(url: &Url, key: &str, dump: &[u8]) -> Result<(), Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(if loopback(url) {
            None
        } else {
            ureq::Proxy::try_from_env()
        })
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into();
    send_using(url, key, dump, |request| agent.run(request))
}

fn send_using(
    url: &Url,
    key: &str,
    dump: &[u8],
    post: impl FnOnce(
        ureq::http::Request<&[u8]>,
    ) -> Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<(), Error> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| Error::Refused)?;
    let boundary = format!("SidCrash-{:032x}", u128::from_ne_bytes(random));
    let body = zeroize::Zeroizing::new(multipart(&boundary, dump));
    let request = ureq::http::Request::post(url.as_str())
        .header("X-Sid-Key", key)
        .header(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body.as_slice())
        .map_err(|_| Error::Refused)?;
    let mut response = post(request).map_err(|_| Error::Retry(Duration::ZERO))?;
    match response.status().as_u16() {
        200 => {
            let id = response
                .body_mut()
                .with_config()
                .limit(64)
                .read_to_string()
                .map_err(|_| Error::Refused)?;
            let id = id.trim();
            if id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                Ok(())
            } else {
                Err(Error::Refused)
            }
        }
        408 | 429 | 500..=599 => {
            let delay = response
                .headers()
                .get("Retry-After")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or_default();
            Err(Error::Retry(Duration::from_secs(delay.min(86_400))))
        }
        _ => Err(Error::Refused),
    }
}

fn multipart(boundary: &str, dump: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(dump.len() + 1024);
    for (name, value) in [("prod", "Sid"), ("ver", VERSION), ("plat", env::consts::OS)] {
        let part = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
        body.extend_from_slice(part.as_bytes());
    }
    let file = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"upload_file_minidump\"; filename=\"report.dmp\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    );
    body.extend_from_slice(file.as_bytes());
    body.extend_from_slice(dump);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_accepts_https_and_loopback_http_without_credentials() {
        for address in [
            "https://example.com/submit",
            "http://127.0.0.1:8080/submit",
            "http://[::1]:8080/submit",
        ] {
            assert!(endpoint(address).is_some(), "{address}");
        }
        for address in [
            "http://localhost.example.com/submit",
            "https://example.com/submit?key=private",
            "https://user:password@example.com/submit",
            "file:///tmp/submit",
        ] {
            assert!(endpoint(address).is_none(), "{address}");
        }
    }

    #[test]
    fn multipart_contains_only_the_report_and_build_annotations() {
        let made = multipart("known", b"MDMP\x00\xff");
        assert!(made.windows(6).any(|window| window == b"MDMP\x00\xff"));
        let text = String::from_utf8_lossy(&made);
        assert!(text.contains("name=\"upload_file_minidump\"; filename=\"report.dmp\""));
        assert!(text.contains("name=\"prod\"\r\n\r\nSid\r\n"));
        assert!(text.contains("name=\"plat\"\r\n\r\n"));
        assert!(text.ends_with("\r\n--known--\r\n"));
        assert!(!text.contains("guid"));
        assert!(!text.contains("sid_key"));
    }

    #[test]
    fn sends_only_to_the_configured_endpoint_and_reads_backoff() {
        let url = endpoint("https://ingest.example.test/submit").unwrap();
        let key = "fake-ingest-test-key";
        let dump = b"MDMP synthetic test dump with no app memory";
        for (status, receipt, expected) in [
            (429, "", Err(Error::Retry(Duration::from_secs(45)))),
            (200, "42f41bce03d60926", Ok(())),
            (200, "not a receipt", Err(Error::Refused)),
            (302, "", Err(Error::Refused)),
        ] {
            let result = send_using(&url, key, dump, |request| {
                assert_eq!(request.method(), ureq::http::Method::POST);
                assert_eq!(request.uri().to_string(), url.as_str());
                assert_eq!(request.headers().get("X-Sid-Key").unwrap(), key);
                assert!(
                    request.headers()["Content-Type"]
                        .to_str()
                        .unwrap()
                        .starts_with("multipart/form-data; boundary=SidCrash-")
                );
                assert!(
                    request
                        .body()
                        .windows(dump.len())
                        .any(|window| window == dump)
                );
                Ok(ureq::http::Response::builder()
                    .status(status)
                    .header("Retry-After", "45")
                    .body(ureq::Body::builder().data(receipt.as_bytes().to_vec()))
                    .unwrap())
            });
            assert_eq!(result, expected);
        }
    }
}
