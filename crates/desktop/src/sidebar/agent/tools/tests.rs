//! The window's half of the run's tools: a request of the page in view goes to the page through
//! the run's channel, and the page's address is the one the tab strip shows.

use std::{sync::mpsc, thread};

use engine_cef::PageRequest;
use serde_json::json;
use sid_harness::ports::ToolPort;

use super::{Event, toolbox};

#[test]
fn the_window_takes_a_request_of_the_run_s_own_to_the_page_in_view() {
    let (events, window) = mpsc::channel();
    let (mut tools, _) = toolbox(None, &events).unwrap();
    let catalog = tools.with_site();
    let page = thread::spawn(move || {
        let Ok(Event::TabState(reply)) = window.recv() else {
            panic!("the tab as the tab strip shows it")
        };
        let _ = reply.send(Ok(
            json!({"address": "https://www.example.com/pricing?plan=1", "title": "Pricing"}),
        ));
        let Ok(Event::Page(PageRequest::SiteCall(spec), reply)) = window.recv() else {
            panic!("a site call")
        };
        assert_eq!(spec["method"], "POST");
        let _ = reply.send(Ok(
            json!({"result": {"value": {"status": 201, "type": "text/plain", "text": "made"}}}),
        ));
    });
    let other = json!({"url": "https://app.example/api/x", "method": "POST"});
    assert!(tools.refusal(&catalog[2], &other).is_some());
    let answer = tools
        .call(
            &catalog[2],
            json!({"url": "/api/items", "method": "POST", "body": "{}"}),
        )
        .unwrap();
    page.join().unwrap();
    assert_eq!(answer, "HTTP 201 text/plain\n\nmade");
}
