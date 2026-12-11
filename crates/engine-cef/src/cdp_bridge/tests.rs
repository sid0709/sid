//! The bridge between a client and a stand-in for Chromium's DevTools server: what a client of
//! Sid sees through it, over the same HTTP and WebSocket a Playwright or Puppeteer speaks.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use tungstenite::{Message, client::IntoClientRequest};

use super::{accept, http, tabs};

/// Pages the stand-in has, as `/json/list` shows them: `(id, type, url)`.
type Pages = Arc<Mutex<Vec<(String, &'static str, String)>>>;

fn listing(pages: &Pages) -> Value {
    Value::Array(
        pages
            .lock()
            .unwrap()
            .iter()
            .map(|(id, kind, url)| json!({"id": id, "type": kind, "url": url, "title": ""}))
            .collect(),
    )
}

fn info(id: &str, kind: &str, url: &str) -> Value {
    json!({"targetId": id, "type": kind, "url": url, "browserContextId": "C"})
}

/// A server that answers like Chromium's for the few things a client does when it attaches.
fn chromium(pages: Pages) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let pages = pages.clone();
            thread::spawn(move || {
                let mut peek = [0; 4096];
                let read = stream.peek(&mut peek).unwrap();
                let head = http::parse_head(&peek[..read]).unwrap().unwrap();
                if !head.is_upgrade() {
                    http::read_body(&mut stream, &head).unwrap();
                }
                if head.is_upgrade() {
                    let mut socket = tungstenite::accept(stream).unwrap();
                    while let Ok(Message::Text(text)) = socket.read() {
                        let call: Value = serde_json::from_str(text.as_str()).unwrap();
                        let result = match call["method"].as_str() {
                            Some("Target.getTargets") => {
                                let all = pages.lock().unwrap().clone();
                                let infos: Vec<Value> = all
                                    .iter()
                                    .map(|(id, kind, url)| info(id, kind, url))
                                    .collect();
                                json!({"targetInfos": infos})
                            }
                            _ => json!({}),
                        };
                        socket
                            .send(Message::text(
                                json!({"id": call["id"], "result": result}).to_string(),
                            ))
                            .unwrap();
                        if call["method"] == "Target.setAutoAttach" {
                            let attached = json!({"method": "Target.attachedToTarget", "params": {
                                "sessionId": "S1", "waitingForDebugger": true,
                                "targetInfo": info("TAB1", "other", "")}});
                            socket.send(Message::text(attached.to_string())).unwrap();
                        }
                    }
                } else {
                    let body = listing(&pages).to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Type:application/json; charset=UTF-8\r\nContent-Length:{}\r\n\r\n{body}",
                        body.len()
                    );
                }
            });
        }
    });
    port
}

fn bridge(pages: &Pages) -> u16 {
    let internal = chromium(pages.clone());
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let public = listener.local_addr().unwrap().port();
    accept(listener, internal);
    public
}

fn get(port: u16, host: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "GET /json/list HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

fn pages() -> Pages {
    Arc::new(Mutex::new(vec![(
        "TAB1".into(),
        "other",
        "https://example.com/".into(),
    )]))
}

#[test]
fn the_listing_shows_a_tab_of_sids_as_a_page() {
    let public = bridge(&pages());
    let answer = get(public, &format!("127.0.0.1:{public}"));
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("\"type\": \"page\""), "{answer}");
    assert!(answer.contains("https://example.com/"));
}

#[test]
fn a_page_that_names_the_loopback_another_way_is_refused() {
    let public = bridge(&pages());
    let answer = get(public, "evil.example");
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
}

#[test]
fn a_web_page_cannot_open_the_websocket() {
    let public = bridge(&pages());
    let mut request = format!("ws://127.0.0.1:{public}/devtools/browser/x")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("Origin", "https://evil.example".parse().unwrap());
    let stream = TcpStream::connect(("127.0.0.1", public)).unwrap();
    assert!(tungstenite::client(request, stream).is_err());
}

#[test]
fn a_client_that_attaches_is_told_of_the_tab_as_a_page() {
    let public = bridge(&pages());
    let url = format!("ws://127.0.0.1:{public}/devtools/browser/x");
    let (mut socket, _) = tungstenite::connect(url).unwrap();
    let send = |socket: &mut tungstenite::WebSocket<_>, id: u32, method: &str| {
        socket
            .send(Message::text(
                json!({"id": id, "method": method}).to_string(),
            ))
            .unwrap();
    };
    send(&mut socket, 1, "Target.setAutoAttach");
    send(&mut socket, 2, "Target.getTargets");
    let (mut attached, mut targets) = (None, None);
    while attached.is_none() || targets.is_none() {
        let Message::Text(text) = socket.read().unwrap() else {
            continue;
        };
        let message: Value = serde_json::from_str(text.as_str()).unwrap();
        if message["method"] == "Target.attachedToTarget" {
            attached = Some(message["params"]["targetInfo"]["type"].clone());
        } else if message["id"] == 2 {
            targets = Some(message["result"]["targetInfos"][0]["type"].clone());
        }
    }
    assert_eq!(
        (attached, targets),
        (Some(json!("page")), Some(json!("page")))
    );
}

#[test]
fn a_new_page_is_a_tab_of_sids_and_the_client_gets_its_id() {
    let pages = pages();
    let public = bridge(&pages);
    // Sid, as far as the bridge can tell: the window that is asked for a tab makes one.
    let mut browser_tabs = browser_core::Tabs::default();
    let first = browser_tabs.open("https://example.com/".into());
    let (sender, asked) = mpsc::channel();
    tabs::name(&sender, first);
    let made = pages.clone();
    thread::spawn(move || {
        if let Ok(browser_core::EngineEvent::OpenTab(_, address)) = asked.recv() {
            thread::sleep(Duration::from_millis(150));
            made.lock().unwrap().push(("TAB2".into(), "other", address));
        }
    });
    let (mut socket, _) =
        tungstenite::connect(format!("ws://127.0.0.1:{public}/devtools/browser/x")).unwrap();
    let call =
        json!({"id": 5, "method": "Target.createTarget", "params": {"url": "https://a.example/"}});
    socket.send(Message::text(call.to_string())).unwrap();
    let Message::Text(text) = socket.read().unwrap() else {
        panic!("no answer")
    };
    let answer: Value = serde_json::from_str(text.as_str()).unwrap();
    assert_eq!(answer["id"], 5);
    assert_eq!(answer["result"]["targetId"], "TAB2", "{answer}");
    // A blank tab is Sid's Start Page, which is no page for a program to drive: said so.
    let blank = json!({"id": 6, "method": "Target.createTarget", "params": {"url": "about:blank"}});
    socket.send(Message::text(blank.to_string())).unwrap();
    let Message::Text(text) = socket.read().unwrap() else {
        panic!("no answer")
    };
    let answer: Value = serde_json::from_str(text.as_str()).unwrap();
    assert!(
        answer["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Start Page"),
        "{answer}"
    );
}
