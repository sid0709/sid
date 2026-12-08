use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
};

use serde_json::{Value, json};

use super::super::Event;
use super::{
    channel::{Channel, OPENING},
    hidden::{Hidden, Need},
    origin_of, signed_in,
};
use crate::services::notion_session::{Transport, WRITE_ENDPOINT};

const APP: &str = "https://app.notion.com";

fn value(inner: Value) -> Result<Value, String> {
    Ok(json!({"result": {"type": "object", "value": inner}}))
}

fn answer(status: u64, text: &str) -> Result<Value, String> {
    value(json!({"status": status, "ok": status < 300, "text": text, "cut": false}))
}

/// The channel of a run, what the window it talks to was asked (the origin and the call of each), and the run's stop flag.
type Run = (
    Channel,
    thread::JoinHandle<Vec<(String, String)>>,
    Arc<AtomicBool>,
);

/// A window that answers each session call with the next of `script` and tells what it was asked.
fn window(script: Vec<Result<Value, String>>) -> Run {
    let (events, calls) = mpsc::channel();
    let cancelled = Arc::new(AtomicBool::new(false));
    let channel = Channel::new(events, cancelled.clone(), "https://app.notion.com").quick();
    let seen = thread::spawn(move || {
        let mut seen = Vec::new();
        for reply in script {
            let Ok(Event::Session(call, sender)) = calls.recv() else {
                break;
            };
            seen.push((call.origin().to_owned(), format!("{call:?}")));
            let _ = sender.send(reply);
        }
        seen
    });
    (channel, seen, cancelled)
}

#[test]
fn a_call_waits_for_the_hidden_page_and_returns_the_json_it_got() {
    let (channel, seen, _) = window(vec![
        Err(OPENING.into()),
        value(json!({"wrongOrigin": "about:blank"})),
        answer(200, r#"{"recordMap":{}}"#),
    ]);
    let reply = channel
        .post("loadPageChunk", &json!({"pageId": "x"}))
        .unwrap();
    assert_eq!(reply, json!({"recordMap": {}}));
    let seen = seen.join().unwrap();
    assert_eq!(seen.len(), 3, "one look each while the page came up");
    assert!(
        seen.iter()
            .all(|(origin, call)| origin == APP && call.contains("/api/v3/loadPageChunk"))
    );
}

#[test]
fn a_signed_out_answer_tells_the_run_what_to_do_and_is_not_tried_again() {
    let (channel, seen, _) = window(vec![answer(401, r#"{"name":"UnauthorizedError"}"#)]);
    let error = channel.post("getSpaces", &json!({})).unwrap_err();
    assert!(
        error.contains("signed out") && error.contains("HTTP 401"),
        "{error}"
    );
    assert!(
        error.contains("need_person") && error.contains("credentials"),
        "{error}"
    );
    assert_eq!(seen.join().unwrap().len(), 1);
}

#[test]
fn a_page_the_person_may_not_see_is_not_taken_for_a_signed_out_browser() {
    let (channel, seen, _) = window(vec![answer(
        403,
        r#"{"name":"PermissionError","message":"No access."}"#,
    )]);
    let error = channel.post("loadPageChunk", &json!({})).unwrap_err();
    assert!(
        error.contains("HTTP 403 for loadPageChunk: PermissionError: No access."),
        "{error}"
    );
    assert!(
        error.contains("may not have access") && !error.contains("signed out"),
        "{error}"
    );
    assert_eq!(seen.join().unwrap().len(), 1);
}

#[test]
fn a_write_notion_took_answers_with_nothing_and_that_is_an_empty_object() {
    let (channel, _seen, _) = window(vec![answer(200, ""), answer(200, "  \n")]);
    assert_eq!(channel.post(WRITE_ENDPOINT, &json!({})).unwrap(), json!({}));
    assert_eq!(channel.post(WRITE_ENDPOINT, &json!({})).unwrap(), json!({}));
}

#[test]
fn a_busy_read_is_tried_again_and_a_busy_write_never_is() {
    let (channel, seen, _) = window(vec![
        answer(429, "{}"),
        answer(503, "{}"),
        answer(200, "{\"ok\":1}"),
    ]);
    assert_eq!(
        channel.post("getSpaces", &json!({})).unwrap(),
        json!({"ok": 1})
    );
    assert_eq!(seen.join().unwrap().len(), 3);

    // Two more tries and no more.
    let (channel, seen, _) = window(vec![
        answer(429, "{}"),
        answer(429, "{}"),
        answer(429, "{}"),
        answer(200, "{}"),
    ]);
    let error = channel.post("getSpaces", &json!({})).unwrap_err();
    assert!(error.contains("HTTP 429"), "{error}");
    drop(channel);
    assert_eq!(
        seen.join().unwrap().len(),
        3,
        "the fourth answer was never asked for"
    );

    // A write that may or may not have been taken is never sent twice: the tool that made it says to look first.
    let (channel, seen, _) = window(vec![answer(503, "{}"), answer(200, "{}")]);
    let error = channel.post(WRITE_ENDPOINT, &json!({})).unwrap_err();
    assert!(
        error.contains(&format!("HTTP 503 for {WRITE_ENDPOINT}")),
        "{error}"
    );
    drop(channel);
    assert_eq!(
        seen.join().unwrap().len(),
        1,
        "the second answer was never asked for"
    );
}

#[test]
fn an_error_of_notion_is_told_by_its_name_and_message_and_nothing_else_of_the_body() {
    let (channel, _seen, _) = window(vec![answer(
        400,
        r#"{"name":"ValidationError","message":"Invalid input.","token_v2":"SECRET","debug":"x"}"#,
    )]);
    let error = channel.post("search", &json!({})).unwrap_err();
    assert!(
        error.contains("HTTP 400 for search: ValidationError: Invalid input."),
        "{error}"
    );
    assert!(
        !error.contains("SECRET") && !error.contains("debug"),
        "{error}"
    );
}

#[test]
fn a_failure_that_carries_no_words_is_told_by_the_shape_of_its_answer() {
    // The 404 of a request that is no request of the site: its answer may hold nothing at all.
    let (channel, _s, _) = window(vec![
        answer(404, ""),
        answer(404, "<!DOCTYPE html><html><body>Not found</body></html>"),
        answer(400, r#"{"errorId":"e1","token_v2":"SECRET","status":400}"#),
        answer(400, "{}"),
    ]);
    let empty = channel.post(WRITE_ENDPOINT, &json!({})).unwrap_err();
    assert_eq!(
        empty,
        format!("Notion answered HTTP 404 for {WRITE_ENDPOINT} (empty answer)")
    );
    let page = channel.post("loadPageChunk", &json!({})).unwrap_err();
    assert!(
        page.contains("HTTP 404 for loadPageChunk (answer is not JSON; starts: <!DOCTYPE html>"),
        "{page}"
    );
    // The keys of the answer are told, never what they hold.
    let keys = channel.post("search", &json!({})).unwrap_err();
    assert!(
        keys.contains("(answer keys: errorId, status, token_v2)"),
        "{keys}"
    );
    assert!(!keys.contains("SECRET"), "{keys}");
    let none = channel.post("search", &json!({})).unwrap_err();
    assert!(none.contains("(answer has no message)"), "{none}");
}

#[test]
fn an_answer_that_is_not_json_or_too_large_or_failed_is_an_error_that_says_so() {
    let (channel, _s, _) = window(vec![answer(200, "<html>sign in</html>")]);
    let error = channel.post("getSpaces", &json!({})).unwrap_err();
    assert!(
        error.contains("not JSON") && error.contains("<html>"),
        "{error}"
    );

    let (channel, _s, _) = window(vec![value(
        json!({"status": 200, "ok": true, "text": "{", "cut": true}),
    )]);
    assert!(
        channel
            .post("loadPageChunk", &json!({}))
            .unwrap_err()
            .contains("larger than Sid reads")
    );

    let (channel, _s, _) = window(vec![value(
        json!({"failed": "Failed to fetch", "blocked": null}),
    )]);
    let error = channel.post("getSpaces", &json!({})).unwrap_err();
    assert!(
        error.contains("failed in the browser: Failed to fetch"),
        "{error}"
    );

    let (channel, _s, _) = window(vec![value(
        json!({"failed": "Failed to fetch", "blocked": "connect-src"}),
    )]);
    let error = channel.post("getSpaces", &json!({})).unwrap_err();
    assert!(
        error.contains("content security policy (connect-src) forbids it"),
        "{error}"
    );
}

#[test]
fn a_page_that_never_opens_ends_the_call_with_what_it_showed() {
    let script = (0..200)
        .map(|_| value(json!({"wrongOrigin": "https://elsewhere.example"})))
        .collect();
    let (channel, _s, _) = window(script);
    let error = channel.post("getSpaces", &json!({})).unwrap_err();
    assert!(
        error.contains("could not be opened") && error.contains("https://elsewhere.example"),
        "{error}"
    );
}

#[test]
fn a_stopped_run_ends_the_call_and_a_closed_window_is_told() {
    let (channel, _s, cancelled) = window(vec![Err(OPENING.into()); 50]);
    cancelled.store(true, Ordering::Release);
    assert_eq!(
        channel.post("getSpaces", &json!({})).unwrap_err(),
        "Stopped."
    );

    let (events, calls) = mpsc::channel();
    let channel = Channel::new(events, Arc::default(), APP_STATIC).quick();
    drop(calls);
    assert_eq!(
        channel.post("getSpaces", &json!({})).unwrap_err(),
        "The window closed."
    );
}

const APP_STATIC: &str = "https://app.notion.com";

#[test]
fn only_the_api_names_of_the_site_can_be_called() {
    let (channel, _s, _) = window(vec![]);
    for endpoint in ["../users/me", "getSpaces?x=1", ""] {
        assert!(channel.post(endpoint, &json!({})).is_err(), "{endpoint}");
    }
}

#[test]
fn a_session_is_told_by_the_names_of_its_cookies_and_the_app_under_notion_com_comes_first() {
    let cookies = |list: &[(&str, &str)]| json!({"cookies": list.iter().map(|(name, domain)| json!({"name": name, "domain": domain})).collect::<Vec<_>>()});
    assert_eq!(
        origin_of(&cookies(&[("token_v2", ".notion.com")])),
        Some(APP)
    );
    assert_eq!(
        origin_of(&cookies(&[("notion_user_id", "app.notion.com")])),
        Some(APP)
    );
    assert_eq!(
        origin_of(&cookies(&[("token_v2", ".notion.so")])),
        Some("https://www.notion.so")
    );
    assert_eq!(
        origin_of(&cookies(&[
            ("token_v2", ".notion.so"),
            ("token_v2", ".notion.com")
        ])),
        Some(APP)
    );
    // Another cookie of the site is no session, and nor is a look-alike domain.
    assert_eq!(
        origin_of(&cookies(&[("notion_locale", ".notion.com")])),
        None
    );
    assert_eq!(
        origin_of(&cookies(&[("token_v2", ".notion.com.evil.example")])),
        None
    );
    assert_eq!(
        origin_of(&cookies(&[("token_v2", ".evilnotion.com")])),
        None
    );
    assert_eq!(origin_of(&cookies(&[])), None);
    assert_eq!(origin_of(&json!({})), None);
}

fn cookie_window(
    reply: Result<Value, String>,
) -> (mpsc::Sender<Event>, thread::JoinHandle<Vec<String>>) {
    let (events, calls): (_, Receiver<Event>) = mpsc::channel();
    let asked = thread::spawn(move || {
        let Ok(Event::SessionCookies(urls, sender)) = calls.recv() else {
            return Vec::new();
        };
        let _ = sender.send(reply);
        urls
    });
    (events, asked)
}

#[test]
fn the_run_asks_the_window_for_cookie_names_at_both_sites_and_has_no_tools_without_a_session() {
    let (events, asked) = cookie_window(Ok(
        json!({"cookies": [{"name": "token_v2", "domain": ".notion.com"}]}),
    ));
    assert_eq!(signed_in(&events), Some(APP));
    assert_eq!(
        asked.join().unwrap(),
        ["https://app.notion.com/", "https://www.notion.so/"]
    );

    let (events, _asked) = cookie_window(Ok(json!({"cookies": []})));
    assert_eq!(signed_in(&events), None);
    let (events, _asked) = cookie_window(Err("The browser is still starting.".into()));
    assert_eq!(signed_in(&events), None);
    let (events, calls) = mpsc::channel();
    drop(calls);
    assert_eq!(
        signed_in(&events),
        None,
        "a window that closed has no session to offer"
    );
}

#[test]
fn a_call_needs_a_hidden_page_of_its_own_site_that_is_up() {
    let held = |origin: &str| Hidden::held_for_test(origin);
    assert_eq!(Hidden::need(None, APP, false), Need::Make);
    assert_eq!(Hidden::need(Some(&held(APP)), APP, false), Need::Wait);
    assert_eq!(Hidden::need(Some(&held(APP)), APP, true), Need::Ready);
    // A page of another site is not the one to call from.
    assert_eq!(
        Hidden::need(Some(&held("https://www.notion.so")), APP, true),
        Need::Make
    );
}
