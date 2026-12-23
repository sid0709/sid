//! The harness's browser on Chromium, as the window answers for it.

use std::{
    sync::{Arc, atomic::AtomicBool, mpsc},
    thread,
    time::Duration,
};

use engine_cef::PageRequest;
use serde_json::json;
use sid_harness::{
    action::{Action, Kind},
    browse::{Asked, Pace, Page, PageId},
    observe::Viewport,
    ports::Browser,
};

use super::{super::Event, cef_page::CefPage, tab_browser};

/// Pages read out of sight are asked of the window at once, each on a page of its own, and the
/// run's tab is left alone (docs/agent-core.md H3.4: the reading is the harness's).
#[test]
fn background_reads_start_together_on_pages_of_their_own() {
    let (send, events) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut browser =
            tab_browser(send, Arc::new(AtomicBool::new(false)), None, None).with_tabs(true);
        browser.act(&[Action::new(
            "r1",
            Kind::ReadPages {
                extract: vec![],
                urls: (0..40)
                    .map(|i| format!("https://source{i}.example/"))
                    .collect(),
            },
        )])
    });
    // What the browser tells the person is no page request.
    let wait = || loop {
        match events.recv_timeout(Duration::from_secs(3)).unwrap() {
            Event::Told(_) => {}
            event => return event,
        }
    };
    let Event::OpenResearch(urls, opened) = wait() else {
        panic!("the browser must open the batch first")
    };
    assert_eq!(urls.len(), 40);
    opened.send(Ok(json!({}))).unwrap();

    let mut pending = Vec::new();
    for _ in 0..40 {
        let Event::ResearchPage(index, PageRequest::Frame, reply) = wait() else {
            panic!("all reads must start before any finishes")
        };
        pending.push((index, reply));
    }
    assert_eq!(
        pending
            .iter()
            .map(|(i, _)| *i)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        40
    );
    for (_, reply) in pending {
        reply
            .send(Ok(json!({"frameTree":{"frame":{"id":"main"}}})))
            .unwrap();
    }
    loop {
        match wait() {
            Event::ResearchPage(index, request, reply) => {
                let url = &urls[index];
                let response = match request {
                    PageRequest::World(_) => json!({"executionContextId":1}),
                    PageRequest::Snapshot(_) => json!({"result":{"value":{
                        "screenshot":"","url":url,"title":url,"load":{"drawn":true,"idle":true},
                        "viewport":Viewport::default(),
                        "page":{"nodes":[{"id":1,"role":"heading","name":url,"depth":0,"x":0,"y":0,"w":10,"h":10}]}
                    }}}),
                    PageRequest::Measure(_) => json!({"result":{"value":{"url":url}}}),
                    _ => panic!("research must only issue document reads"),
                };
                reply.send(Ok(response)).unwrap();
            }
            Event::CloseResearch => break,
            _ => panic!("research must not switch the active tab"),
        }
    }
    let results = worker.join().unwrap().unwrap();
    assert!(
        results[0].detail.contains("Read 40 of 40"),
        "{}",
        results[0].error
    );
}

/// What the page asks the network for is asked of the window with the main frame and the document that it showed last.
#[test]
fn what_a_page_still_asks_for_is_told_for_the_document_it_shows() {
    let (send, events) = mpsc::channel();
    let worker = thread::spawn(move || {
        let page = CefPage::new(send, Pace::default());
        let before = page.asked(PageId::Run);
        page.frame(PageId::Run).unwrap();
        (before, page.asked(PageId::Run), page.asked(PageId::Run))
    });
    let next = || events.recv_timeout(Duration::from_secs(3)).unwrap();
    let Event::Page(PageRequest::Frame, reply) = next() else { panic!("nothing is asked for before the page is known") };
    let tree = json!({"frameTree": {"frame": {"id": "main", "loaderId": "d1", "url": "https://desk.example/"}}});
    reply.send(Ok(tree)).unwrap();
    let told = |answer| {
        let Event::Page(PageRequest::Asked { frame, document }, reply) = next() else { panic!("what the page asked for") };
        assert_eq!([frame, document], ["main", "d1"]);
        reply.send(Ok(answer)).unwrap();
    };
    told(json!([
        {"began": 900, "ended": 120, "leaves": false, "stays": false},
        {"began": 40, "ended": null, "leaves": true, "stays": false},
        {"began": 5000, "ended": null, "leaves": false, "stays": true},
    ]));
    told(json!(null));
    let (before, known, unknown) = worker.join().unwrap();
    let ms = Duration::from_millis;
    assert_eq!(before, None);
    assert_eq!(unknown, None, "the window has not listened for long enough");
    assert_eq!(known.unwrap(), [
        Asked { began: ms(900), ended: Some(ms(120)), leaves: false, stays: false },
        Asked { began: ms(40), ended: None, leaves: true, stays: false },
        Asked { began: ms(5000), ended: None, leaves: false, stays: true },
    ]);
}
