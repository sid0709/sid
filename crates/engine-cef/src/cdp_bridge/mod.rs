//! The address that programs attach to (`SID_REMOTE_DEBUGGING_PORT`, `sid launch --cdp`).
//!
//! Chromium's own DevTools server runs on a loopback port of its own and this listens on the one
//! that was asked for, passing everything on with two changes (`rewrite.rs`): Sid's tabs are
//! reported as `page`s (Chromium says `other` for a page that is in no tab strip, which Playwright
//! detaches from for good), and `Target.createTarget` opens a tab of Sid's, not a Chrome window
//! that Sid would have to close again. Who may ask is as Chromium has it: a `Host` that is an
//! address, and no `Origin` on a WebSocket, so that a web page cannot drive the browser.
//!
//! `SID_CDP_RAW=1` leaves all of this out and gives Chromium's server the port itself.

mod http;
mod relay;
mod rewrite;
mod tabs;
#[cfg(test)]
mod tests;

use std::{
    io::Write,
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};

pub(crate) use tabs::name as name_tab_target;

/// Whether the program asked for Chromium's own server (`SID_CDP_RAW=1`).
pub(crate) fn raw() -> bool {
    std::env::var("SID_CDP_RAW").is_ok_and(|value| value == "1")
}

/// Where Chromium's DevTools server is to listen, and what listens on the address asked for.
pub(crate) struct Bridge {
    listener: Option<TcpListener>,
    /// Chromium's setting: its own port, or the one asked for when there is no bridge.
    chromium: i32,
}

impl Bridge {
    /// Takes the address asked for in the environment, if any.
    pub(crate) fn new() -> Self {
        let asked = browser_core::remote_debugging_port();
        let direct = Self {
            listener: None,
            chromium: asked.map_or(0, i32::from),
        };
        let Some(port) = asked.filter(|_| !raw()) else {
            return direct;
        };
        let listener = TcpListener::bind(("127.0.0.1", port)).inspect_err(|error| {
            eprintln!("Sid: remote debugging cannot listen on 127.0.0.1:{port}: {error}");
        });
        // Chromium's own port: free now, and the only thing that will ask for it.
        let chromium = TcpListener::bind(("127.0.0.1", 0))
            .and_then(|own| own.local_addr())
            .map(|address| i32::from(address.port()));
        match (listener, chromium) {
            (Ok(listener), Ok(chromium)) => Self {
                listener: Some(listener),
                chromium,
            },
            _ => direct,
        }
    }

    /// The port Chromium's DevTools server is to listen on (0: none).
    pub(crate) fn chromium_port(&self) -> i32 {
        self.chromium
    }

    /// Starts answering, once Chromium has started.
    pub(crate) fn serve(self) {
        let Some(listener) = self.listener else {
            if let Some(port @ 1..) = browser_core::remote_debugging_port() {
                eprintln!(
                    "Sid: remote debugging is on at 127.0.0.1:{port} (SID_REMOTE_DEBUGGING_PORT)"
                );
            }
            return;
        };
        let internal = u16::try_from(self.chromium).unwrap_or_default();
        if let Ok(address) = listener.local_addr() {
            eprintln!(
                "Sid: remote debugging is on at 127.0.0.1:{} (SID_REMOTE_DEBUGGING_PORT)",
                address.port()
            );
        }
        accept(listener, internal);
    }
}

/// Answers every client that comes to `listener`, each on a thread of its own.
fn accept(listener: TcpListener, internal: u16) {
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                if let Err(error) = handle(stream, internal) {
                    crate::diagnostics::line("cdp", &format!("a client was dropped: {error}"));
                }
            });
        }
    });
}

/// One client: a request for an address of the DevTools server, or a WebSocket to a target.
fn handle(mut stream: TcpStream, internal: u16) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut buffer = vec![0; 16 << 10];
    let head = loop {
        let read = stream.peek(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        match http::parse_head(&buffer[..read]) {
            Ok(Some(head)) => break head,
            Ok(None) if read < buffer.len() => thread::sleep(Duration::from_millis(5)),
            Ok(None) | Err(_) => {
                let _ = stream.write_all(
                    b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
                return Ok(());
            }
        }
    };
    if !http::host_allowed(head.header("host")) {
        return http::refuse(
            &mut stream,
            &head,
            "403 Forbidden",
            "Host header is specified and is not an IP address or localhost.",
        );
    }
    if head.is_upgrade() {
        if let Some(origin) = head.header("origin") {
            let why =
                format!("Rejected an incoming WebSocket connection from the {origin} origin.");
            return http::refuse(&mut stream, &head, "403 Forbidden", &why);
        }
        stream.set_read_timeout(None)?;
        return relay::run(stream, &head.path, internal);
    }
    let body = http::read_body(&mut stream, &head)?;
    let answer = http::forward(internal, &head, &body)?;
    stream.write_all(&answer)
}
