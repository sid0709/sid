//! The WebSocket of a client (`/devtools/browser/<id>` or a page's) joined to Chromium's.
//!
//! Messages go through as they are, except the ones that name a target (typed as `rewrite.rs`
//! types them), and `Target.createTarget`, which Chromium answers with a window of its own: here
//! Sid opens a tab, and the client is told about it before it gets its answer, as a client
//! expects.

use std::{
    collections::HashSet,
    io,
    net::{Shutdown, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use tungstenite::{Message, WebSocket, protocol::Role};

use super::{http, rewrite, tabs};

/// How long Sid has to open a tab a client asked for.
const OPENING: Duration = Duration::from_secs(10);
/// How long the client may wait for its tab to be announced before it is answered anyway.
const ANNOUNCING: Duration = Duration::from_millis(1500);

/// Why `Target.createTarget` (and so Playwright's `context.newPage()`, which always asks for
/// `about:blank`) fails: documented in `docs/webdriver.md`.
const START_PAGE: &str = "Sid's blank tab is its Start Page, which is not a web page: \
    Target.createTarget needs a web address (http or https), and context.newPage() is not \
    supported; open a tab with `sid open <address> --new-tab` instead";

type Writer = Arc<Mutex<WebSocket<TcpStream>>>;

/// What the client has been told exists.
type Told = Arc<Mutex<HashSet<String>>>;

fn send(writer: &Writer, text: String) -> io::Result<()> {
    let mut socket = writer.lock().map_err(|_| io::Error::other("poisoned"))?;
    socket.send(Message::text(text)).map_err(io::Error::other)
}

/// Joins `client` (which has asked for `path`) to Chromium's `path`, until either ends.
pub(super) fn run(client: TcpStream, path: &str, internal: u16) -> io::Result<()> {
    let upstream = http::connect_upstream(internal)?;
    let url = format!("ws://127.0.0.1:{internal}{path}");
    let (up_writer, _) = match tungstenite::client(url, upstream.try_clone()?) {
        Ok(joined) => joined,
        Err(error) => return Err(io::Error::other(error)),
    };
    let client_reader = client.try_clone()?;
    let closers = (client.try_clone()?, upstream.try_clone()?);
    let client_writer: Writer = Arc::new(Mutex::new(
        tungstenite::accept(client).map_err(io::Error::other)?,
    ));
    let told: Told = Arc::default();

    let backward = {
        let (writer, told) = (client_writer.clone(), told.clone());
        let mut reader = WebSocket::from_raw_socket(upstream.try_clone()?, Role::Client, None);
        let closers = (closers.0.try_clone()?, closers.1.try_clone()?);
        thread::spawn(move || {
            backward(&mut reader, &writer, &told);
            close(&closers);
        })
    };
    let mut reader = WebSocket::from_raw_socket(client_reader, Role::Server, None);
    forward(&mut reader, up_writer, &client_writer, &told, internal);
    close(&closers);
    let _ = backward.join();
    let _ = upstream.shutdown(Shutdown::Both);
    Ok(())
}

fn close((client, upstream): &(TcpStream, TcpStream)) {
    let _ = client.shutdown(Shutdown::Both);
    let _ = upstream.shutdown(Shutdown::Both);
}

/// Chromium to the client.
fn backward(reader: &mut WebSocket<TcpStream>, writer: &Writer, told: &Told) {
    while let Ok(message) = reader.read() {
        let sent = match message {
            Message::Text(text) => {
                let text = text.as_str();
                if let Some(target) = rewrite::announced_target(text)
                    && let Ok(mut told) = told.lock()
                {
                    told.insert(target);
                }
                send(
                    writer,
                    rewrite::fix_message(text).unwrap_or_else(|| text.to_owned()),
                )
            }
            Message::Binary(bytes) => writer
                .lock()
                .map_err(|_| io::Error::other("poisoned"))
                .and_then(|mut socket| {
                    socket
                        .send(Message::Binary(bytes))
                        .map_err(io::Error::other)
                }),
            Message::Close(_) => break,
            _ => Ok(()),
        };
        if sent.is_err() {
            break;
        }
    }
}

/// The client to Chromium.
fn forward(
    reader: &mut WebSocket<TcpStream>,
    mut upstream: WebSocket<TcpStream>,
    client: &Writer,
    told: &Told,
    internal: u16,
) {
    while let Ok(message) = reader.read() {
        let sent = match message {
            Message::Text(text) => match rewrite::create_target_call(text.as_str()) {
                Some(call) => {
                    let made = open_tab(&call.address, told, internal);
                    send(client, call.reply(made))
                }
                None => upstream.send(Message::Text(text)).map_err(io::Error::other),
            },
            Message::Binary(bytes) => upstream
                .send(Message::Binary(bytes))
                .map_err(io::Error::other),
            Message::Close(_) => break,
            _ => Ok(()),
        };
        if sent.is_err() {
            break;
        }
    }
    let _ = upstream.close(None);
}

/// A tab of Sid's at `address`, and the id of the page that appeared for it.
fn open_tab(address: &str, told: &Told, internal: u16) -> Result<String, String> {
    if rewrite::is_start_page(address) {
        return Err(START_PAGE.into());
    }
    let before: HashSet<String> = http::page_ids(internal)
        .map_err(|error| format!("Sid could not list its pages: {error}"))?
        .into_iter()
        .collect();
    if !tabs::open(address) {
        return Err("Sid has no window to open a tab in".into());
    }
    let started = Instant::now();
    let target = loop {
        thread::sleep(Duration::from_millis(50));
        let now = http::page_ids(internal).unwrap_or_default();
        if let Some(new) = now.into_iter().find(|id| !before.contains(id)) {
            break new;
        }
        if started.elapsed() > OPENING {
            return Err("Sid did not open the tab in time".into());
        }
    };
    // A client that follows targets was told of this one before the answer reaches it.
    let found = Instant::now();
    while found.elapsed() < ANNOUNCING && !told.lock().is_ok_and(|told| told.contains(&target)) {
        thread::sleep(Duration::from_millis(20));
    }
    Ok(target)
}
