//! The requests a page's own scripts make of its site (fetch and XHR), as DevTools' Network domain reports them while an agent works
//! in the page: the method, the address, what was sent and what came back. A run reads them to learn how the site asks for what it
//! needs, and makes such a request itself (`site_call.js`). The newest `MAX_EXCHANGES` are kept. A header that carries a secret is
//! listed by its name, and its value kept only to be sent again with a request `like` that one.

use std::collections::{HashMap, VecDeque};

use serde_json::{Value, json};

const MAX_EXCHANGES: usize = 60;
/// The most of a request's body and of its answer kept, against a page that sends or loads without end: what a run reads of one
/// request, asked for by its id, is all of what was kept.
const MAX_KEPT: usize = 2 * 1024 * 1024;
/// How much of each body the list of all of them shows, beside the address: the whole of one is asked for by its id.
const LISTED: usize = 300;

struct Exchange {
    id: String,
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    sent: String,
    status: Option<u64>,
    mime: String,
    answer: Option<String>,
}

#[derive(Default)]
pub(crate) struct Traffic {
    exchanges: VecDeque<Exchange>,
    /// Whether the page's Network domain has been turned on.
    pub(crate) watching: bool,
    /// The calls made for a response's body, by their DevTools id, with the request each is for.
    pub(crate) bodies: HashMap<i32, String>,
}

impl Traffic {
    /// Takes in a Network event; says the request whose body to ask for, once it has finished loading.
    pub(crate) fn event(&mut self, method: &str, params: &Value) -> Option<String> {
        let id = params["requestId"].as_str()?.to_owned();
        match method {
            "Network.requestWillBeSent" => {
                if !matches!(params["type"].as_str(), Some("XHR" | "Fetch")) {
                    return None;
                }
                let request = &params["request"];
                let headers = request["headers"]
                    .as_object()
                    .map(|map| {
                        map.iter()
                            .map(|(name, value)| {
                                (
                                    name.to_ascii_lowercase(),
                                    value.as_str().unwrap_or_default().to_owned(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.exchanges.retain(|exchange| exchange.id != id);
                self.exchanges.push_back(Exchange {
                    id,
                    method: request["method"].as_str().unwrap_or("GET").to_owned(),
                    url: request["url"].as_str().unwrap_or_default().to_owned(),
                    headers,
                    sent: clip(request["postData"].as_str().unwrap_or_default(), MAX_KEPT),
                    status: None,
                    mime: String::new(),
                    answer: None,
                });
                while self.exchanges.len() > MAX_EXCHANGES {
                    self.exchanges.pop_front();
                }
                None
            }
            "Network.responseReceived" => {
                let exchange = self.find(&id)?;
                exchange.status = params["response"]["status"].as_u64();
                exchange.mime = params["response"]["mimeType"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                None
            }
            "Network.loadingFinished" => {
                let exchange = self.find(&id)?;
                let words = exchange.mime.contains("json")
                    || exchange.mime.starts_with("text/")
                    || exchange.mime.contains("javascript");
                words.then_some(id)
            }
            _ => None,
        }
    }

    fn find(&mut self, id: &str) -> Option<&mut Exchange> {
        self.exchanges.iter_mut().find(|exchange| exchange.id == id)
    }

    /// Takes in the body DevTools gave for a request (`Network.getResponseBody`).
    pub(crate) fn body(&mut self, id: &str, result: &Value) {
        if result["base64Encoded"].as_bool() == Some(true) {
            return;
        }
        if let Some(exchange) = self.find(id) {
            exchange.answer = result["body"].as_str().map(|text| clip(text, MAX_KEPT));
        }
    }

    /// The requests kept, the newest last, each with the start of what it sent and of what came back; with `id`, that one whole.
    pub(crate) fn listing(&self, id: Option<&str>) -> Value {
        if let Some(id) = id {
            return match self.exchanges.iter().find(|exchange| exchange.id == id) {
                Some(exchange) => shown(exchange, usize::MAX),
                None => {
                    json!({"error": format!("No request {id} is kept for this page: list them again.")})
                }
            };
        }
        json!({"requests": self.exchanges.iter().map(|exchange| shown(exchange, LISTED)).collect::<Vec<_>>()})
    }

    /// The headers a page's script set on a request kept, to send again with one `like` it; none the browser sets itself.
    pub(crate) fn headers_like(&self, id: &str) -> Option<Vec<(String, String)>> {
        let exchange = self.exchanges.iter().find(|exchange| exchange.id == id)?;
        Some(
            exchange
                .headers
                .iter()
                .filter(|(name, _)| !browser_owned(name))
                .cloned()
                .collect(),
        )
    }
}

/// A request as a run reads it: a secret header by its name only, and each body to `limit` characters, said when cut.
fn shown(exchange: &Exchange, limit: usize) -> Value {
    let headers: Vec<String> = exchange
        .headers
        .iter()
        .filter(|(name, _)| !browser_owned(name))
        .map(|(name, value)| {
            if secret(name) {
                format!("{name}: (kept; sent again with \"like\")")
            } else {
                format!("{name}: {value}")
            }
        })
        .collect();
    let part = |text: &str| -> Value {
        let total = text.chars().count();
        if total <= limit {
            json!(text)
        } else {
            json!(format!(
                "{}… ({total} characters: ask for this request by its id for all of it)",
                clip(text, limit)
            ))
        }
    };
    json!({
        "id": exchange.id,
        "method": exchange.method,
        "url": exchange.url,
        "status": exchange.status,
        "type": exchange.mime,
        "headers": headers,
        "sent": part(&exchange.sent),
        "answer": exchange.answer.as_deref().map(part),
    })
}

/// Whether the browser sets the header itself: a page's script cannot send it, and a request of the run's own does not.
pub(crate) fn browser_owned(name: &str) -> bool {
    matches!(
        name,
        "cookie"
            | "host"
            | "origin"
            | "referer"
            | "user-agent"
            | "content-length"
            | "connection"
            | "accept-encoding"
            | "accept-language"
    ) || name.starts_with("sec-")
        || name.starts_with(':')
}

/// Whether the header's value is a secret of the person's session, never shown to the model.
fn secret(name: &str) -> bool {
    [
        "auth",
        "token",
        "csrf",
        "xsrf",
        "secret",
        "key",
        "session",
        "signature",
        "cookie",
        "password",
    ]
    .iter()
    .any(|word| name.contains(word))
}

fn clip(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((end, _)) => text[..end].to_owned(),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(traffic: &mut Traffic, id: &str, kind: &str) -> Option<String> {
        traffic.event(
            "Network.requestWillBeSent",
            &json!({"requestId": id, "type": kind, "request": {
                "method": "POST", "url": "https://app.example/api/search", "postData": "{\"query\":\"plan\"}",
                "headers": {"Content-Type": "application/json", "X-Client-Version": "23.1", "Authorization": "Bearer s3cret", "User-Agent": "UA"}
            }}),
        )
    }

    #[test]
    fn a_request_of_the_page_s_own_is_kept_with_its_answer_and_its_secrets_are_named_not_shown() {
        let mut traffic = Traffic::default();
        assert!(sent(&mut traffic, "1", "Document").is_none());
        sent(&mut traffic, "2", "Fetch");
        traffic.event(
            "Network.responseReceived",
            &json!({"requestId": "2", "response": {"status": 200, "mimeType": "application/json"}}),
        );
        let asked = traffic.event("Network.loadingFinished", &json!({"requestId": "2"}));
        assert_eq!(asked.as_deref(), Some("2"));
        traffic.body(
            "2",
            &json!({"body": "{\"results\":[1]}", "base64Encoded": false}),
        );
        let listed = traffic.listing(None);
        let requests = listed["requests"].as_array().unwrap();
        assert_eq!(
            requests.len(),
            1,
            "a page load is not one of its scripts' requests"
        );
        assert_eq!(requests[0]["status"], 200);
        assert_eq!(requests[0]["answer"], "{\"results\":[1]}");
        let headers = requests[0]["headers"].to_string();
        assert!(
            headers.contains("x-client-version: 23.1") && headers.contains("authorization: (kept"),
            "{headers}"
        );
        assert!(
            !headers.contains("s3cret") && !headers.contains("user-agent"),
            "{headers}"
        );
        // Sent again with one like it: the secret goes, never through what the model reads.
        let like = traffic.headers_like("2").unwrap();
        assert!(like.contains(&("authorization".into(), "Bearer s3cret".into())));
        assert!(!like.iter().any(|(name, _)| name == "user-agent"));
    }

    #[test]
    fn the_list_shows_the_start_of_a_long_answer_and_one_request_asked_for_shows_all_of_it() {
        let mut traffic = Traffic::default();
        sent(&mut traffic, "7", "XHR");
        traffic.event(
            "Network.responseReceived",
            &json!({"requestId": "7", "response": {"status": 200, "mimeType": "text/plain"}}),
        );
        traffic.body("7", &json!({"body": "x".repeat(1000)}));
        let listed = traffic.listing(None)["requests"][0]["answer"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            listed.contains("1000 characters") && listed.starts_with(&"x".repeat(LISTED)),
            "{listed}"
        );
        assert_eq!(traffic.listing(Some("7"))["answer"], "x".repeat(1000));
        assert!(
            traffic.listing(Some("nope"))["error"]
                .as_str()
                .unwrap()
                .contains("No request nope")
        );
    }
}
