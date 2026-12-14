use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(in crate::services) struct Callback {
    listener: TcpListener,
    pub(in crate::services) url: String,
}

impl Callback {
    pub(in crate::services) fn bind() -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|_| "Could not open a local sign-in listener.")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Could not configure the sign-in listener.")?;
        let port = listener
            .local_addr()
            .map_err(|_| "Could not find the sign-in listener.")?
            .port();
        Ok(Self {
            listener,
            url: format!("http://127.0.0.1:{port}/callback"),
        })
    }

    pub(in crate::services) fn wait(
        &self,
        expected: &str,
        cancelled: &AtomicBool,
    ) -> Result<String, String> {
        let deadline = Instant::now() + Duration::from_secs(180);
        while Instant::now() < deadline && !cancelled.load(Ordering::Relaxed) {
            match self.listener.accept() {
                Ok((mut client, _)) => {
                    if let Some(result) = callback(&mut client, expected) {
                        return result;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => return Err("The sign-in listener closed.".into()),
            }
        }
        Err(if cancelled.load(Ordering::Relaxed) {
            "Sign-in canceled."
        } else {
            "Google sign-in timed out."
        }
        .into())
    }
}

fn callback(client: &mut TcpStream, expected: &str) -> Option<Result<String, String>> {
    client.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    client
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    let mut line = String::new();
    BufReader::new((&mut *client).take(8192))
        .read_line(&mut line)
        .ok()?;
    if !line.ends_with('\n') {
        return None;
    }
    let mut parts = line.split_whitespace();
    let target = parts
        .next()
        .filter(|method| *method == "GET")
        .and_then(|_| parts.next());
    let Some(query) = target.and_then(|part| part.strip_prefix("/callback?")) else {
        respond(
            client,
            "404 Not Found",
            "Sid is waiting for a Google sign-in.",
        );
        return None;
    };
    let params: Vec<_> = url::form_urlencoded::parse(query.as_bytes()).collect();
    let field = |name: &str| {
        let mut values = params
            .iter()
            .filter(|(key, _)| key == name)
            .map(|(_, value)| value.as_ref());
        let value = values.next()?;
        values.next().is_none().then_some(value)
    };
    if field("state") != Some(expected) {
        respond(
            client,
            "400 Bad Request",
            "This sign-in attempt has expired or does not match.",
        );
        return None;
    }
    if field("error").is_some() {
        respond(client, "200 OK", "Access was declined. Return to Sid.");
        return Some(Err("Google access was declined.".into()));
    }
    let code = field("code").filter(|code| !code.is_empty())?;
    respond(
        client,
        "200 OK",
        "Sid received the sign-in response. Return to Sid to finish connecting.",
    );
    Some(Ok(code.to_owned()))
}

fn respond(stream: &mut TcpStream, status: &str, message: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{message}",
        message.len()
    );
}
