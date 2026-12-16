//! A function of a skill's in the page of a site kept out of sight (`sid_harness::browse::SitePage`,
//! `site_pages.rs` in the window): the page is opened on the first ask and waited for, the
//! function runs in a world of its own made on the page's document, and a document that changed
//! under it (a site's page that went on loading) is asked again.

use std::time::{Duration, Instant};

use engine_cef::PageRequest;
use serde_json::Value;
use sid_harness::browse::{PageError, SitePage};

use super::cef_page::CefPage;
use super::Event;

/// How long a site's page may take to open before the function is given up.
const OPEN_WAIT: Duration = Duration::from_secs(30);
/// How often a page that is opening is asked again.
const POLL: Duration = Duration::from_millis(250);
/// What the window answers while the page opens (`site_pages::OPENING`).
const OPENING: &str = "The site's page is still opening.";

impl CefPage {
    pub(super) fn site_function(&self, call: SitePage) -> Result<Value, PageError> {
        let site = (call.origin.clone(), call.path.clone());
        let ask = |request: PageRequest, wait: Duration| self.call_for(|reply| Event::SitePage(site.clone(), request, reply), wait);
        let opened_by = Instant::now() + OPEN_WAIT;
        let mut last_error = String::new();
        let mut frame_wait_ms = 0;
        let mut world_ms = 0;
        let mut probes = 0;
        for restarts in 0..3 {
            // The page's document, once it shows a web page: the site's, or where the site sent it
            // (a sign-in), which the function itself reads.
            let before_frame = Instant::now();
            let frame = loop {
                probes += 1;
                match ask(PageRequest::Frame, Duration::from_secs(10)) {
                    Ok(frame) if shows_a_page(&frame) => break frame,
                    Ok(_) => {}
                    Err(error) if error == OPENING => {}
                    Err(error) => return Err(PageError::new(error)),
                }
                if Instant::now() > opened_by {
                    return Err(PageError::no_answer(format!("The page of {} did not open in time.", call.origin)));
                }
                self.pace().wait(POLL)?;
            };
            frame_wait_ms += before_frame.elapsed().as_millis();
            let before_world = Instant::now();
            let frame_id = frame.pointer("/frameTree/frame/id").and_then(Value::as_str).unwrap_or_default().to_owned();
            let world = ask(PageRequest::World(frame_id), Duration::from_secs(10))
                .map_err(PageError::new)?
                .get("executionContextId")
                .and_then(Value::as_i64)
                .ok_or_else(|| PageError::new("Chromium could not inspect the site's page."))?;
            world_ms += before_world.elapsed().as_millis();
            let function = PageRequest::Function { world, source: call.function.clone(), argument: call.argument.clone() };
            let answer = ask(function, Duration::from_millis(call.timeout_ms.max(1_000)) + Duration::from_secs(5));
            let failure = match answer {
                Ok(value) => match value.get("exceptionDetails") {
                    None => {
                        let mut result = value.pointer("/result/value").cloned().unwrap_or(Value::Null);
                        if call.argument["editorTiming"] == true
                            && let Some(stats) = result.get_mut("diagnostics").and_then(Value::as_object_mut)
                        {
                            stats.insert("frameWaitMs".into(), serde_json::json!(frame_wait_ms));
                            stats.insert("worldMs".into(), serde_json::json!(world_ms));
                            stats.insert("frameProbes".into(), serde_json::json!(probes));
                            stats.insert("contextRestarts".into(), serde_json::json!(restarts));
                        }
                        return Ok(result);
                    }
                    Some(details) => details
                        .pointer("/exception/description")
                        .or_else(|| details.get("text"))
                        .and_then(Value::as_str)
                        .unwrap_or("the script threw")
                        .to_owned(),
                },
                Err(error) => error,
            };
            // A document can disappear after handling an input. The skill will
            // inspect the server before it retries any single-dispatch change.
            if call.argument["singleDispatch"] == true || !document_changed(&failure) {
                return Err(PageError::new(format!("The skill's script failed in the site's page: {failure}")));
            }
            last_error = failure;
        }
        Err(PageError::new(format!("The site's page kept changing under the skill's script: {last_error}")))
    }
}

/// Whether the frame shows a web page, not the blank one a new page starts with.
fn shows_a_page(frame: &Value) -> bool {
    frame
        .pointer("/frameTree/frame/url")
        .and_then(Value::as_str)
        .is_some_and(|url| url.starts_with("https://") || url.starts_with("http://"))
}

/// Whether a failure says the world went with the document it was made on.
fn document_changed(failure: &str) -> bool {
    let failure = failure.to_ascii_lowercase();
    failure.contains("context was destroyed") || failure.contains("cannot find context") || failure.contains("inspected target navigated")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_page_is_waited_for_until_it_shows_a_web_page_and_a_new_document_is_asked_again() {
        assert!(!shows_a_page(&json!({"frameTree": {"frame": {"url": "about:blank"}}})));
        assert!(shows_a_page(&json!({"frameTree": {"frame": {"url": "https://app.slack.com/robots.txt"}}})));
        assert!(document_changed("Execution context was destroyed."));
        assert!(document_changed("Cannot find context with specified id"));
        assert!(!document_changed("TypeError: x is not a function"));
    }
}
