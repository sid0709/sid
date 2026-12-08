use std::{sync::mpsc, thread};

use serde_json::json;
use sid_harness::ports::ToolPort;

use super::*;
use crate::sidebar::agent::tools::Tools;

#[test]
fn a_call_is_made_of_its_arguments_and_a_read_keeps_to_get_and_head() {
    let spec = spec(&json!({"url": "/api/search", "method": "post", "body": "{\"q\":1}", "headers": {"X-Client": "1"}, "like": "42"}), false).unwrap();
    assert_eq!(
        spec,
        json!({"url": "/api/search", "method": "POST", "body": "{\"q\":1}", "headers": {"x-client": "1"}, "like": "42"})
    );
    // A read sends no body, and only GET or HEAD.
    assert_eq!(spec_of_read("/api/page/1")["method"], "GET");
    assert!(
        super::spec(&json!({"url": "/api/x", "method": "DELETE"}), true)
            .unwrap_err()
            .contains("GET, HEAD")
    );
    assert!(
        super::spec(&json!({"method": "GET"}), true)
            .unwrap_err()
            .contains("\"url\"")
    );
    assert!(super::spec(&json!({"url": "/x", "headers": {"bad name": "v"}}), false).is_err());
    assert!(
        super::spec(
            &json!({"url": "/x", "headers": {"x-a": "line\r\nbreak"}}),
            false
        )
        .is_err()
    );
}

fn spec_of_read(url: &str) -> serde_json::Value {
    super::spec(&json!({"url": url, "body": "ignored"}), true).unwrap()
}

#[test]
fn an_answer_says_its_status_and_what_came_back_and_another_site_is_told_as_that() {
    let answered = json!({"result": {"value": {"status": 200, "type": "application/json", "text": "{\"ok\":true}", "cut": false}}});
    assert_eq!(
        present_call(&answered).unwrap(),
        "HTTP 200 application/json\n\n{\"ok\":true}"
    );
    let other = json!({"result": {"value": {"otherSite": "https://app.example"}}});
    assert!(
        present_call(&other)
            .unwrap_err()
            .contains("https://app.example")
    );
    let failed = json!({"result": {"value": {"failed": "Failed to fetch"}}});
    assert!(
        present_call(&failed)
            .unwrap_err()
            .contains("Failed to fetch")
    );
}

#[test]
fn the_site_tools_read_without_a_question_and_a_request_of_the_run_s_own_is_a_write_made_through_the_page()
 {
    let (events, window) = mpsc::channel();
    let (mut tools, _) = Tools::catalog(None).unwrap();
    let catalog = tools.with_site(events);
    let ids: Vec<&str> = catalog.iter().map(|tool| tool.id.as_str()).collect();
    assert_eq!(ids, [REQUESTS, READ, CALL]);
    assert!(
        tools.approved_read(&catalog[0])
            && tools.approved_read(&catalog[1])
            && !tools.approved_read(&catalog[2])
    );
    assert!(!tools.writes(&catalog[1]) && tools.writes(&catalog[2]));
    assert!(
        !crate::sidebar::agent::tools::has_connected(&catalog),
        "the site tools are no connected app"
    );
    // The window takes the request to the page in view, and the answer comes back to the model.
    let page = thread::spawn(move || {
        let Ok(Event::Page(PageRequest::SiteCall(spec), reply)) = window.recv() else {
            panic!("a site call")
        };
        assert_eq!(spec["method"], "POST");
        let _ = reply.send(Ok(
            json!({"result": {"value": {"status": 201, "type": "text/plain", "text": "made"}}}),
        ));
    });
    let answer = tools
        .call(
            &catalog[2],
            json!({"url": "/api/items", "method": "POST", "body": "{}"}),
        )
        .unwrap();
    page.join().unwrap();
    assert_eq!(answer, "HTTP 201 text/plain\n\nmade");
}
