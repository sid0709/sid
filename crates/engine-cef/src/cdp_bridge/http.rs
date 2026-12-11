//! The plain HTTP side of the bridge: `/json/version`, `/json/list` and the other addresses of
//! Chromium's DevTools server, passed on with their targets typed (`rewrite.rs`), and the check
//! of who is asking that Chromium itself makes.

use std::{
    io::{self, Read, Write},
    net::{IpAddr, TcpStream},
    thread,
    time::{Duration, Instant},
};

use super::rewrite;

/// The most a request or an answer may be: the front-end Chromium serves is a few megabytes.
const LIMIT: usize = 128 << 20;

/// The start of a request: what was asked, and the headers it came with.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Head {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    /// Bytes of the request up to and including the blank line.
    pub length: usize,
}

impl Head {
    /// The first header called `name`, whatever its case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn is_upgrade(&self) -> bool {
        self.header("upgrade")
            .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
    }

    fn body_length(&self) -> usize {
        self.header("content-length")
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0)
    }
}

/// The head of the request in `bytes`: `Ok(None)` while it is not all there yet.
pub(super) fn parse_head(bytes: &[u8]) -> io::Result<Option<Head>> {
    let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&bytes[..end])
        .map_err(|_| io::Error::other("a request that is not text"))?;
    let mut lines = text.split("\r\n");
    let mut start = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(path), Some(version)) = (start.next(), start.next(), start.next())
    else {
        return Err(io::Error::other("not an HTTP request"));
    };
    if !version.starts_with("HTTP/1.") {
        return Err(io::Error::other("not an HTTP/1 request"));
    }
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        .collect();
    Ok(Some(Head {
        method: method.to_owned(),
        path: path.to_owned(),
        headers,
        length: end + 4,
    }))
}

/// Chromium's rule against a page that reaches the loopback by another name (DNS rebinding): the
/// `Host` of a request is an address or `localhost`.
pub(super) fn host_allowed(host: Option<&str>) -> bool {
    let Some(host) = host else { return true };
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    name.eq_ignore_ascii_case("localhost") || name.parse::<IpAddr>().is_ok()
}

/// A connection to Chromium's DevTools server, which may still be starting.
pub(super) fn connect_upstream(port: u16) -> io::Result<TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => return Ok(stream),
            Err(error) if Instant::now() >= deadline => return Err(error),
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Asks Chromium for `path`: the answer is its status line and headers, and the body.
fn ask(
    port: u16,
    method: &str,
    path: &str,
    host: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> io::Result<Vec<u8>> {
    let mut upstream = connect_upstream(port)?;
    upstream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    for (key, value) in headers {
        let skipped = ["host", "connection", "content-length", "accept-encoding"];
        if !skipped.iter().any(|name| key.eq_ignore_ascii_case(name)) {
            request.push_str(&format!("{key}: {value}\r\n"));
        }
    }
    request.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
    upstream.write_all(request.as_bytes())?;
    upstream.write_all(body)?;
    read_answer(&mut upstream)
}

/// The answer, to the end of its body: the length it says, since Chromium's server may keep the
/// connection open, or the end of the connection when it says none.
fn read_answer(upstream: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut answer = Vec::new();
    let mut chunk = [0; 16 << 10];
    let mut total = None;
    loop {
        if total.is_none()
            && let Some((head, _)) = split_answer(&answer)
        {
            let length = head
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .and_then(|(_, value)| value.trim().parse::<usize>().ok());
            total = Some(length.map(|length| head.len() + 4 + length));
        }
        if total.flatten().is_some_and(|total| answer.len() >= total) {
            return Ok(answer);
        }
        if answer.len() > LIMIT {
            return Err(io::Error::other("an answer too large"));
        }
        match upstream.read(&mut chunk)? {
            0 => return Ok(answer),
            read => answer.extend_from_slice(&chunk[..read]),
        }
    }
}

/// What a client asked for, answered with Chromium's answer: its targets typed when it is a
/// listing, and every other answer as it was.
pub(super) fn forward(port: u16, head: &Head, body: &[u8]) -> io::Result<Vec<u8>> {
    let host = head.header("host").unwrap_or("127.0.0.1");
    let answer = ask(port, &head.method, &head.path, host, &head.headers, body)?;
    Ok(fix_answer(answer))
}

/// The ids of the pages Chromium lists now.
pub(super) fn page_ids(port: u16) -> io::Result<Vec<String>> {
    let answer = ask(
        port,
        "GET",
        "/json/list",
        &format!("127.0.0.1:{port}"),
        &[],
        &[],
    )?;
    Ok(rewrite::page_ids(
        split_answer(&answer).map_or(&[], |(_, body)| body),
    ))
}

fn split_answer(answer: &[u8]) -> Option<(&str, &[u8])> {
    let end = answer.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&answer[..end]).ok()?;
    Some((head, &answer[end + 4..]))
}

/// The answer with its body's targets typed, and its length and connection said again: the
/// bridge closes the connection after every answer, which a client that keeps its own open (the
/// one a WebSocket then reuses) has to be told.
fn fix_answer(answer: Vec<u8>) -> Vec<u8> {
    let Some((head, body)) = split_answer(&answer) else {
        return answer;
    };
    let lowered = head.to_ascii_lowercase();
    let json = lowered.contains("content-type:") && lowered.contains("json");
    if lowered.contains("transfer-encoding:") {
        return answer;
    }
    let fixed = json.then(|| rewrite::fix_listing(body)).flatten();
    let body = fixed.as_deref().unwrap_or(body);
    let mut out = String::new();
    for line in head.lines() {
        let name = line
            .split(':')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name != "content-length" && name != "connection" {
            out.push_str(line);
            out.push_str("\r\n");
        }
    }
    out.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ));
    [out.into_bytes(), body.to_vec()].concat()
}

/// Takes the request off `stream` (its head, then its body) and returns the body.
pub(super) fn read_body(stream: &mut TcpStream, head: &Head) -> io::Result<Vec<u8>> {
    let mut all = vec![0; head.length];
    stream.read_exact(&mut all)?;
    let length = head.body_length();
    if length > LIMIT {
        return Err(io::Error::other("a request too large"));
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    Ok(body)
}

/// A short answer of the bridge's own, to a request that is read first: a connection closed with
/// the request unread is reset, and the answer with it.
pub(super) fn refuse(
    stream: &mut TcpStream,
    head: &Head,
    status: &str,
    why: &str,
) -> io::Result<()> {
    read_body(stream, head)?;
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{why}",
        why.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_once_it_is_all_there() {
        let text = b"GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:9333\r\nUpgrade: WebSocket\r\n\r\n";
        assert_eq!(parse_head(&text[..20]).unwrap(), None);
        let head = parse_head(text).unwrap().unwrap();
        assert_eq!(
            (head.method.as_str(), head.path.as_str()),
            ("GET", "/json/list")
        );
        assert_eq!(head.header("HOST"), Some("127.0.0.1:9333"));
        assert!(head.is_upgrade());
        assert_eq!(head.length, text.len());
        assert!(parse_head(b"hello\r\n\r\n").is_err());
        assert!(parse_head(b"GET / SPDY/3\r\n\r\n").is_err());
    }

    #[test]
    fn only_the_loopback_and_its_addresses_may_be_the_host() {
        for host in [
            None,
            Some("127.0.0.1:9333"),
            Some("localhost"),
            Some("LOCALHOST:1"),
            Some("[::1]:9333"),
            Some("10.0.0.5"),
        ] {
            assert!(host_allowed(host), "{host:?}");
        }
        for host in [
            "evil.example",
            "evil.example:9333",
            "127.0.0.1.evil.example",
            "",
        ] {
            assert!(!host_allowed(Some(host)), "{host}");
        }
    }

    #[test]
    fn an_answer_with_targets_is_typed_and_measured_again() {
        let body = br#"[{"id":"A","type":"other","url":"","webSocketDebuggerUrl":"ws://x"}]"#;
        let answer = [
            format!("HTTP/1.1 200 OK\r\nContent-Type:application/json; charset=UTF-8\r\nContent-Length:{}\r\n\r\n", body.len())
                .into_bytes(),
            body.to_vec(),
        ]
        .concat();
        let fixed = fix_answer(answer.clone());
        let (head, new_body) = split_answer(&fixed).unwrap();
        assert!(std::str::from_utf8(new_body).unwrap().contains("\"page\""));
        assert!(head.contains(&format!("Content-Length: {}", new_body.len())));
        assert_eq!(head.matches("Content-Length").count(), 1);
        // Not JSON, or nothing to change: the body as it came, and the connection said to close.
        let page = b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 6\r\nConnection: keep-alive\r\n\r\n<html>";
        let fixed = fix_answer(page.to_vec());
        let (head, body) = split_answer(&fixed).unwrap();
        assert_eq!(body, b"<html>");
        assert!(head.contains("Connection: close") && !head.contains("keep-alive"));
        assert_eq!(head.matches("Content-Length").count(), 1);
        let chunked =
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\n<html>\r\n0\r\n\r\n"
                .to_vec();
        assert_eq!(fix_answer(chunked.clone()), chunked);
    }
}
