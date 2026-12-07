//! A small loopback client for the DevTools port Sid opens with
//! `SID_REMOTE_DEBUGGING_PORT`.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket, client::IntoClientRequest};
use url::Url;

pub fn http_get(port: u16, path: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nAccept: application/json\r\n\r\n"
    )?;
    let bytes = read_response(&mut stream)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| std::io::Error::other("DevTools sent a response that is not UTF-8"))?;
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return Err(std::io::Error::other("DevTools sent no HTTP body"));
    };
    let status = head.lines().next().unwrap_or(head);
    if !status.contains(" 200 ") {
        return Err(std::io::Error::other(format!("DevTools replied {status}")));
    }
    Ok(body.to_owned())
}

fn read_response(stream: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        if response_complete(&bytes) {
            return Ok(bytes);
        }
        match stream.read(&mut buf) {
            Ok(0) => return Ok(bytes),
            Ok(size) => bytes.extend_from_slice(&buf[..size]),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if bytes.is_empty() {
                    return Err(error);
                }
                return Ok(bytes);
            }
            Err(error) => return Err(error),
        }
    }
}

fn response_complete(bytes: &[u8]) -> bool {
    let Some(end) = bytes.windows(4).position(|mark| mark == b"\r\n\r\n") else {
        return false;
    };
    let head = String::from_utf8_lossy(&bytes[..end]);
    let Some(length) = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("content-length") {
            value.trim().parse::<usize>().ok()
        } else {
            None
        }
    }) else {
        return false;
    };
    bytes.len() >= end + 4 + length
}

pub struct Page {
    socket: WebSocket<TcpStream>,
    next_id: i64,
}

impl Page {
    pub fn connect(websocket_url: &str) -> std::io::Result<Self> {
        let parsed = Url::parse(websocket_url)
            .map_err(|error| std::io::Error::other(format!("bad DevTools address: {error}")))?;
        let port = parsed.port_or_known_default().ok_or_else(|| {
            std::io::Error::other(format!("DevTools address has no port: {websocket_url}"))
        })?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream =
            TcpStream::connect_timeout(&address, Duration::from_secs(2)).map_err(|error| {
                std::io::Error::other(format!(
                    "could not open {websocket_url} at {address}: {error}"
                ))
            })?;
        stream.set_read_timeout(Some(Duration::from_secs(600)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let request = websocket_url
            .into_client_request()
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let (socket, _) = tungstenite::client(request, stream)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        Ok(Self { socket, next_id: 1 })
    }

    pub fn evaluate(&mut self, expression: &str) -> std::io::Result<Value> {
        let started = std::time::Instant::now();
        let result = self.call(
            "Runtime.evaluate",
            json!({
                "expression": expression,
                "returnByValue": true,
                "awaitPromise": true,
            }),
        )?;
        if let Some(details) = result.get("exceptionDetails") {
            let text = details
                .pointer("/exception/description")
                .or_else(|| details.get("text"))
                .map(|value| value.to_string())
                .unwrap_or_else(|| details.to_string());
            // #region agent log
            crate::debug_log::log(
                "M1",
                "cdp.rs:evaluate",
                "page script threw",
                serde_json::json!({
                    "elapsedMs": started.elapsed().as_millis(),
                    "expression": expression.chars().take(120).collect::<String>(),
                    "error": text,
                }),
            );
            // #endregion
            return Err(std::io::Error::other(format!("page script failed: {text}")));
        }
        Ok(result
            .pointer("/result/value")
            .cloned()
            .unwrap_or(Value::Null))
    }

    fn call(&mut self, method: &str, params: Value) -> std::io::Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let message = json!({ "id": id, "method": method, "params": params });
        self.socket
            .send(Message::Text(message.to_string().into()))
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let read_started = std::time::Instant::now();
        loop {
            let incoming = self.socket.read().map_err(|error| {
                // #region agent log
                crate::debug_log::log(
                    "J1",
                    "cdp.rs:call",
                    "devtools read failed",
                    serde_json::json!({
                        "method": method,
                        "elapsedMs": read_started.elapsed().as_millis(),
                        "error": error.to_string(),
                        "expression": params.get("expression").and_then(|value| value.as_str()).unwrap_or("").chars().take(80).collect::<String>(),
                    }),
                );
                // #endregion
                std::io::Error::other(error.to_string())
            })?;
            match incoming {
                Message::Text(text) => {
                    let value: Value = serde_json::from_str(text.as_ref())
                        .map_err(|error| std::io::Error::other(error.to_string()))?;
                    if value.get("id").and_then(Value::as_i64) != Some(id) {
                        continue;
                    }
                    if let Some(error) = value.get("error") {
                        return Err(std::io::Error::other(format!("{method} failed: {error}")));
                    }
                    return Ok(value.get("result").cloned().unwrap_or(Value::Null));
                }
                Message::Ping(payload) => {
                    self.socket
                        .send(Message::Pong(payload))
                        .map_err(|error| std::io::Error::other(error.to_string()))?;
                }
                Message::Close(_) => {
                    return Err(std::io::Error::other("DevTools closed the page connection"));
                }
                Message::Binary(_) | Message::Pong(_) | Message::Frame(_) => {}
            }
        }
    }
}
