//! A request of a session script (`sid_harness::repl`), sent with no page: Chromium sends it over the network of a tab's storage,
//! with that storage's cookies and the profile's proxy, and keeps any cookie the site sets in its answer. No cookie value comes out
//! of Chromium: the answer is the status and the text.

use std::sync::{Arc, Mutex, mpsc::Sender};

use cef::sys::cef_urlrequest_flags_t as Flags;
use cef::*;
use serde_json::json;

use crate::PageReply;

/// What a session script asks to send. The login is never part of it: Chromium adds its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionRequest {
    pub url: String,
    pub method: String,
    pub body: String,
    pub headers: Vec<(String, String)>,
}

/// How long a request may take, and the most of its answer that comes back: as for a request of the agent's own from a page
/// (`SITE_CALL_MS`, `SITE_CALL_LIMIT` in `automation.rs`).
const WAIT_MS: i64 = 30_000;
const MAX_ANSWER: usize = 4 * 1024 * 1024;

/// What has come back so far. The answer is sent once: when Chromium is done with the request, or gives it up.
struct Download {
    body: Vec<u8>,
    cut: bool,
    late: bool,
    answer: Option<Sender<PageReply>>,
}

impl Download {
    fn send(&mut self, reply: PageReply) {
        if let Some(answer) = self.answer.take() {
            let _ = answer.send(reply);
        }
    }
}

wrap_urlrequest_client! {
    struct Client { download: Arc<Mutex<Download>> }

    impl UrlrequestClient {
        fn on_download_data(&self, _request: Option<&mut Urlrequest>, data: *const u8, data_length: usize) {
            let Ok(mut download) = self.download.lock() else { return };
            if data.is_null() || data_length == 0 {
                return;
            }
            // SAFETY: Chromium hands `data_length` bytes at `data`, valid for the length of this call.
            let bytes = unsafe { std::slice::from_raw_parts(data, data_length) };
            let room = MAX_ANSWER.saturating_sub(download.body.len());
            download.cut |= bytes.len() > room;
            download.body.extend_from_slice(&bytes[..bytes.len().min(room)]);
        }

        fn on_request_complete(&self, request: Option<&mut Urlrequest>) {
            let Ok(mut download) = self.download.lock() else { return };
            let reply = answer_of(request.as_deref(), &download);
            download.send(reply);
        }
    }
}

wrap_task! {
    struct GiveUp { request: Urlrequest, download: Arc<Mutex<Download>> }

    impl Task {
        fn execute(&self) {
            let waiting = self.download.lock().is_ok_and(|mut download| {
                download.late = download.answer.is_some();
                download.late
            });
            if waiting {
                self.request.cancel();
            }
        }
    }
}

fn answer_of(request: Option<&Urlrequest>, download: &Download) -> PageReply {
    let Some(request) = request else {
        return Err("Chromium lost the request.".into());
    };
    if download.late {
        return Err(format!(
            "The site did not answer in {} seconds.",
            WAIT_MS / 1000
        ));
    }
    if request.request_status() != UrlrequestStatus::SUCCESS {
        return Err(format!(
            "The request did not reach the site (Chromium error {}).",
            request.request_error().get_raw()
        ));
    }
    let status = request.response().map_or(0, |response| response.status());
    Ok(
        json!({ "status": status, "text": String::from_utf8_lossy(&download.body), "cut": download.cut }),
    )
}

/// The page whose site the cookies are sent for: the request's own origin, so that the site's cookies go with it as they go with
/// its own pages.
fn first_party(url: &str) -> String {
    url::Url::parse(url).map_or_else(
        |_| url.to_owned(),
        |url| format!("{}/", url.origin().ascii_serialization()),
    )
}

/// Sends `call` with `context` and answers `answer` with its status, text and whether it was cut.
pub(crate) fn send(context: &mut RequestContext, call: &SessionRequest, answer: Sender<PageReply>) {
    let Some(request) = request_create() else {
        let _ = answer.send(Err("Chromium would not make the request.".into()));
        return;
    };
    request.set_url(Some(&CefString::from(call.url.as_str())));
    request.set_method(Some(&CefString::from(call.method.as_str())));
    request.set_first_party_for_cookies(Some(&CefString::from(first_party(&call.url).as_str())));
    for (name, value) in &call.headers {
        request.set_header_by_name(
            Some(&CefString::from(name.as_str())),
            Some(&CefString::from(value.as_str())),
            1,
        );
    }
    if !call.body.is_empty() {
        let (Some(mut data), Some(mut element)) = (post_data_create(), post_data_element_create())
        else {
            let _ = answer.send(Err(
                "Chromium would not take the body of the request.".into()
            ));
            return;
        };
        element.set_to_bytes(call.body.len(), call.body.as_ptr());
        data.add_element(Some(&mut element));
        request.set_post_data(Some(&mut data));
    }
    // The stored login goes with it, and the answer is the site's, never a copy kept from before.
    request.set_flags(
        (Flags::UR_FLAG_ALLOW_STORED_CREDENTIALS.0 | Flags::UR_FLAG_SKIP_CACHE.0) as i32,
    );
    let download = Arc::new(Mutex::new(Download {
        body: Vec::new(),
        cut: false,
        late: false,
        answer: Some(answer),
    }));
    let mut client = Client::new(download.clone());
    let mut request = request;
    let Some(sent) = urlrequest_create(Some(&mut request), Some(&mut client), Some(context)) else {
        if let Ok(mut download) = download.lock() {
            download.send(Err("Chromium would not send the request.".into()));
        }
        return;
    };
    let mut give_up = GiveUp::new(sent, download);
    post_delayed_task(ThreadId::UI, Some(&mut give_up), WAIT_MS);
}
