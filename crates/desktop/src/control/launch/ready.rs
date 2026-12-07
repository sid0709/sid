use super::*;

/// What a ready Sid told.
pub(super) struct Ready {
    pub(super) status: Value,
    pub(super) cdp: Option<Cdp>,
}

pub(super) struct Cdp {
    pub(super) port: u16,
    /// `ws://127.0.0.1:<port>/devtools/browser/<id>`, when DevTools answered.
    pub(super) websocket: Option<String>,
}

impl Cdp {
    pub(super) fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

pub(super) fn log_tail(path: &Path) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.len().saturating_sub(12);
    let tail = lines[from..].join("\n");
    if tail.trim().is_empty() {
        String::new()
    } else {
        format!("\nThe end of {}:\n{tail}", path.display())
    }
}

/// Waits until Sid has a window with a tab, answers on its control socket, and (with `--cdp`)
/// on DevTools. Fails when Sid exits first, the time is up, or `signal` says this command was
/// told to stop.
pub(super) fn await_ready(
    child: &mut Child,
    plan: &Plan,
    patience: Duration,
    signal: &dyn Fn() -> i32,
) -> Result<Ready, Failure> {
    let deadline = Instant::now() + patience;
    let waited = |what: &str| {
        Failure::new(
            TIMEOUT,
            "timeout",
            format!(
                "Sid was not ready after {} s ({what}).{}",
                patience.as_secs_f32().round(),
                log_tail(&plan.log())
            ),
        )
    };
    let interrupted = || Failure::new(FAILED, "interrupted", "Stopped before Sid was ready.");
    let status = loop {
        if signal() != 0 {
            return Err(interrupted());
        }
        if let Some(code) = child.try_wait().map_err(|error| {
            Failure::new(
                FAILED,
                "failed",
                format!("Sid could not be watched: {error}"),
            )
        })? {
            return Err(Failure::new(
                FAILED,
                "exited",
                format!(
                    "Sid exited ({code}) before it was ready.{}",
                    log_tail(&plan.log())
                ),
            ));
        }
        if let Ok(mut client) = Client::connect(&plan.socket(), "launch")
            && let Ok(status) = client.call("status", json!({}))
            && status["tabs"].as_u64().is_some_and(|tabs| tabs > 0)
        {
            break status;
        }
        if Instant::now() >= deadline {
            return Err(waited("no window with a tab on its control socket"));
        }
        thread::sleep(STEP * 2);
    };
    let Some(port) = plan.cdp_port else {
        return Ok(Ready { status, cdp: None });
    };
    loop {
        if signal() != 0 {
            return Err(interrupted());
        }
        match devtools_websocket(port) {
            Ok(websocket) => {
                return Ok(Ready {
                    status,
                    cdp: Some(Cdp {
                        port,
                        websocket: Some(websocket),
                    }),
                });
            }
            Err(_) if Instant::now() < deadline => thread::sleep(STEP * 2),
            Err(error) => {
                return Err(waited(&format!(
                    "DevTools on port {port} did not answer: {error}"
                )));
            }
        }
    }
}

/// `GET path` on the loopback, as plain HTTP/1.0 so the body is not chunked.
pub(super) fn http_get(port: u16, path: &str) -> io::Result<String> {
    let patience = Duration::from_secs(2);
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), patience)?;
    stream.set_read_timeout(Some(patience))?;
    stream.set_write_timeout(Some(patience))?;
    // In one piece: a server that answers and closes after the first bytes it reads must not
    // find the rest of the request unread, which would reset the connection under the answer.
    let request = format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes())?;
    let mut text = String::new();
    stream.take(1 << 20).read_to_string(&mut text)?;
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| io::Error::other("not an HTTP answer"))?;
    if !head
        .lines()
        .next()
        .is_some_and(|line| line.starts_with("HTTP/1.") && line.contains(" 200"))
    {
        return Err(io::Error::other(format!(
            "DevTools answered {}",
            head.lines().next().unwrap_or_default()
        )));
    }
    Ok(body.to_owned())
}

/// The browser-level websocket of DevTools on `port`, from `/json/version`.
pub(super) fn devtools_websocket(port: u16) -> io::Result<String> {
    let body = http_get(port, "/json/version")?;
    serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|version| version["webSocketDebuggerUrl"].as_str().map(str::to_owned))
        .ok_or_else(|| io::Error::other("no webSocketDebuggerUrl in /json/version"))
}
