use std::{env, time::Duration};

use url::{Host, Url};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Error {
    Retry(Duration),
    Refused,
}

pub(super) fn endpoint(text: &str) -> Option<Url> {
    let url = Url::parse(text.trim()).ok()?;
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
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| Error::Refused)?;
    let boundary = format!("SidCrash-{:032x}", u128::from_ne_bytes(random));
    let body = multipart(&boundary, dump);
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
    let mut response = agent
        .post(url.as_str())
        .header("X-Sid-Key", key)
        .header(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send(body.as_slice())
        .map_err(|_| Error::Retry(Duration::ZERO))?;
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
        use std::{
            io::{BufRead as _, BufReader, Read as _, Write as _},
            net::TcpListener,
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = endpoint(&format!("http://{}/submit", listener.local_addr().unwrap())).unwrap();
        let server = std::thread::spawn(move || {
            for (status, extra, receipt) in [
                ("429 Too Many Requests", "Retry-After: 45\r\n", ""),
                ("200 OK", "", "42f41bce03d60926"),
            ] {
                let (stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut connection = BufReader::new(stream);
                let mut header = String::new();
                while !header.ends_with("\r\n\r\n") {
                    assert!(connection.read_line(&mut header).unwrap() > 0);
                }
                let lower = header.to_ascii_lowercase();
                assert!(lower.starts_with("post /submit http/1.1\r\n"));
                assert!(lower.contains("x-sid-key: fake-ingest-test-key\r\n"));
                let length: usize = lower
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .unwrap()
                    .parse()
                    .unwrap();
                let mut body = vec![0; length];
                connection.read_exact(&mut body).unwrap();
                assert!(body.windows(4).any(|window| window == b"MDMP"));
                write!(connection.get_mut(), "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{receipt}", receipt.len()).unwrap();
            }
        });
        let key = "fake-ingest-test-key";
        let dump = b"MDMP synthetic test dump with no app memory";
        assert_eq!(
            send(&url, key, dump),
            Err(Error::Retry(Duration::from_secs(45)))
        );
        assert_eq!(send(&url, key, dump), Ok(()));
        server.join().unwrap();
    }
}
