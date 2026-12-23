//! Printing, with a stand-in for the window: it answers about the page as the browser does.

use std::{path::PathBuf, sync::mpsc::Receiver, thread::JoinHandle};

use serde_json::json;

use super::*;

/// What the stand-in was asked, by name, and the addresses of the pages it was told to close.
#[derive(Default)]
struct Asked {
    requests: Vec<&'static str>,
    address: String,
    left: Vec<String>,
}

/// A window that opens the page at the third ask and has it at rest at the third look, naming `missing`.
fn window(asked: Receiver<Event>, missing: Value, pdf: &'static [u8]) -> JoinHandle<Asked> {
    std::thread::spawn(move || {
        let (mut kept, mut looks) = (Asked::default(), 0);
        for event in asked {
            let (address, request, reply) = match event {
                Event::SitePage((address, path), request, reply) => {
                    assert_eq!(path, "");
                    (address, request, reply)
                }
                Event::LeavePage(address) => {
                    kept.left.push(address);
                    continue;
                }
                event => panic!("asked for {}", event.name()),
            };
            kept.address.clone_from(&address);
            let (name, answer) = match request {
                PageRequest::Frame => (
                    "frame",
                    match kept.requests.len() {
                        0 => Err(OPENING.to_owned()),
                        1 => Ok(json!({"frameTree": {"frame": {"id": "F", "url": "about:blank"}}})),
                        _ => Ok(json!({"frameTree": {"frame": {"id": "F", "url": address}}})),
                    },
                ),
                PageRequest::AsPrinted => ("as printed", Ok(json!({}))),
                PageRequest::World(frame) => {
                    assert_eq!(frame, "F");
                    ("world", Ok(json!({"executionContextId": 7})))
                }
                PageRequest::Function { world, source, .. } => {
                    assert_eq!((world, source.as_str()), (7, AT_REST));
                    looks += 1;
                    (
                        "look",
                        Ok(
                            json!({"result": {"value": if looks < 3 { Value::Null } else { missing.clone() }}}),
                        ),
                    )
                }
                PageRequest::Print => ("print", Ok(json!({"data": STANDARD.encode(pdf)}))),
                _ => panic!("no such request is part of printing"),
            };
            kept.requests.push(name);
            let _ = reply.send(answer);
        }
        kept
    })
}

/// A folder with a page in it, and where its PDF goes.
fn page() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let (page, pdf) = (
        folder.path().join("plan.html"),
        folder.path().join("plan.pdf"),
    );
    std::fs::write(&page, "<h1>Plan</h1>").unwrap();
    (folder, page, pdf)
}

#[test]
fn a_page_is_printed_once_it_is_open_and_has_all_that_it_shows() {
    let (_folder, page, pdf) = page();
    let (events, asked) = mpsc::channel();
    let window = window(asked, json!(["lost.png"]), b"%PDF-1.7 the plan");
    let missing = print(&page, &pdf, &events, &Arc::default()).unwrap();
    drop(events);
    let asked = window.join().unwrap();
    assert_eq!(missing, ["lost.png"]);
    assert_eq!(std::fs::read(&pdf).unwrap(), b"%PDF-1.7 the plan");
    // Shown as it prints before it is waited for, and at rest twice before it is printed.
    assert_eq!(
        asked.requests,
        [
            "frame",
            "frame",
            "frame",
            "as printed",
            "world",
            "look",
            "look",
            "look",
            "look",
            "print"
        ]
    );
    assert!(asked.address.starts_with("sid://paper/"));
    assert_eq!(asked.left, [asked.address], "its page is closed");
}

#[test]
fn a_page_that_cannot_be_printed_leaves_no_file_and_is_closed() {
    let (_folder, page, pdf) = page();
    let (events, asked) = mpsc::channel();
    let window = window(asked, json!([]), b"no document");
    let why = print(&page, &pdf, &events, &Arc::default()).unwrap_err();
    drop(events);
    assert_eq!(why, "The browser printed nothing.");
    assert!(!pdf.exists());
    assert_eq!(window.join().unwrap().left.len(), 1);
}

/// What the browser says of a page it cannot open, or cannot look at, is told at once and not waited over.
#[test]
fn a_page_that_does_not_open_or_cannot_be_looked_at_is_told_of_at_once() {
    fn open(address: &str) -> PageReply {
        Ok(json!({"frameTree": {"frame": {"id": "F", "url": address}}}))
    }
    let why = |answer: fn(PageRequest, &str) -> PageReply| {
        let (_folder, page, pdf) = page();
        let (events, asked) = mpsc::channel();
        let window = std::thread::spawn(move || {
            for event in asked {
                if let Event::SitePage((address, _), request, reply) = event {
                    let _ = reply.send(answer(request, &address));
                }
            }
        });
        let begun = Instant::now();
        let why = print(&page, &pdf, &events, &Arc::default()).unwrap_err();
        drop(events);
        window.join().unwrap();
        assert!(!pdf.exists() && begun.elapsed() < Duration::from_secs(5));
        why
    };
    let unreachable = why(|_, address| {
        let frame =
            json!({"id": "F", "url": "chrome-error://chromewebdata/", "unreachableUrl": address});
        Ok(json!({"frameTree": {"frame": frame}}))
    });
    assert_eq!(unreachable, "The page to be printed could not be opened.");
    assert_eq!(why(|_, _| Err("It crashed.".into())), "It crashed.");
    let unread = "The page to be printed could not be read.";
    assert_eq!(why(|_, address| open(address)), unread, "it has no world");
    let broken = why(|request, address| match request {
        PageRequest::Frame => open(address),
        PageRequest::World(_) => Ok(json!({"executionContextId": 7})),
        PageRequest::Function { .. } => Ok(json!({"exceptionDetails": {"text": "Uncaught"}})),
        _ => Ok(json!({})),
    });
    assert_eq!(broken, unread);
}

#[test]
fn a_run_that_is_stopped_or_a_window_that_is_gone_ends_it_at_once() {
    let (_folder, page, pdf) = page();
    let begun = Instant::now();
    // The window is there and answers nothing.
    let (events, asked) = mpsc::channel();
    let why = print(&page, &pdf, &events, &Arc::new(AtomicBool::new(true))).unwrap_err();
    assert_eq!(why, "It was stopped.");
    assert!(
        matches!(asked.try_iter().last(), Some(Event::LeavePage(_))),
        "its page is closed"
    );
    drop(asked);
    let why = print(&page, &pdf, &events, &Arc::default()).unwrap_err();
    assert_eq!(why, "The browser window closed.");
    let none = print(
        &page.with_file_name("none.html"),
        &pdf,
        &events,
        &Arc::default(),
    );
    assert!(
        none.unwrap_err()
            .starts_with("The page could not be opened")
    );
    assert!(begun.elapsed() < Duration::from_secs(5));
}
