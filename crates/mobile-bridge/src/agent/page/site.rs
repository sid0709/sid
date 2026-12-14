//! The pages of the sites the skills reach, out of sight in the app (`sid_harness::browse::SitePage`):
//! the harness's function as the body the app runs in the agent's content world of a web view of
//! its own (with the run's tab's data store, so the person's login holds there), and a session
//! script's request made from such a page of the request's own site, so that the site's cookies go
//! with it as they go with its pages. Nothing of the session comes out: only what the function
//! returned, as JSON text.

use serde_json::{Value, json};
use sid_harness::browse::{PageError, SessionFetch, SitePage};

use super::MobilePage;

/// A small file of a site: enough for a page of its origin, with its storage and cookies.
const SMALL_FILE: &str = "/robots.txt";
/// How long a session script's request may take.
const FETCH_MS: u64 = 30_000;
/// The most of an answer a request gives back, as the desktop's does.
const MAX_ANSWER: usize = 4 * 1024 * 1024;

/// The body of an async function that calls `function` with `argument` and returns its value as
/// JSON text, or nothing when it returned nothing.
pub(super) fn body(function: &str, argument: &Value) -> String {
    format!("const value = await ({function})({argument}); return value === undefined ? undefined : JSON.stringify(value);")
}

/// Runs the harness's function in the page of a site, out of sight.
pub(super) fn run(page: &dyn MobilePage, call: SitePage) -> Result<Value, PageError> {
    let text = page.site_page(call.origin, call.path, body(&call.function, &call.argument), call.timeout_ms)?;
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|error| PageError::new(error.to_string()))
}

/// The page function of a session script's request: sent from a page of its own site with the
/// site's cookies, its answer's status and text.
const FETCH: &str = r#"async (request) => {
  const init = { method: request.method, headers: request.headers, credentials: 'include', cache: 'no-store' };
  if (!['GET', 'HEAD'].includes(request.method) && request.body) init.body = request.body;
  const response = await fetch(request.url, init);
  const text = await response.text();
  return { status: response.status, text: text.slice(0, request.limit), cut: text.length > request.limit };
}"#;

/// A session script's request, made from a page of its own site.
pub(super) fn fetch(page: &dyn MobilePage, request: SessionFetch) -> Result<Value, PageError> {
    let origin = url::Url::parse(&request.url)
        .ok()
        .filter(|url| url.scheme() == "https" && url.host_str().is_some())
        .map(|url| url.origin().ascii_serialization())
        .ok_or_else(|| PageError::new(format!("{} is not an https address", request.url)))?;
    let headers: serde_json::Map<String, Value> = request.headers.into_iter().map(|(name, value)| (name, json!(value))).collect();
    let argument = json!({"url": request.url, "method": request.method, "headers": headers, "body": request.body, "limit": MAX_ANSWER});
    run(page, SitePage { origin, path: SMALL_FILE.into(), function: FETCH.into(), argument, timeout_ms: FETCH_MS })
}
