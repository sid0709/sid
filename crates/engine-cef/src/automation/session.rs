//! An API call made from inside a page of the site it goes to (`session.js`). The browser sends the
//! profile's own session with such a call, as it does for the site's own scripts, so a person who
//! is signed in to the site in Sid needs no token, and the cookies stay in the browser: only the
//! response's status and text come back. This is no general fetch: the address is the one site's
//! API folder, on an origin of the list below, and nothing the model writes reaches it unchecked.

use serde_json::{Value, json};

/// The sites whose own API a signed-in page may be asked to call.
const ORIGINS: &[&str] = &[
    "https://app.notion.com",
    "https://www.notion.so",
    "https://www.notion.com",
];
/// The only folder of paths a call may go to.
const API_FOLDER: &str = "/api/v3/";
/// A small static page of the site, which gives a document of its origin without starting its app.
const DOCUMENT: &str = "/robots.txt";
const MAX_BODY: usize = 256 * 1024;
const MAX_RESPONSE: usize = 4 * 1024 * 1024;
const TIMEOUT_MS: u64 = 30_000;

#[derive(Clone, Debug, PartialEq)]
pub struct SessionCall {
    origin: String,
    path: String,
    body: String,
}

impl SessionCall {
    pub const SOURCE: &'static str = include_str!("session.js");

    /// A POST of `body` as JSON to `endpoint` (a bare name such as `loadPageChunk`) in the API folder
    /// of `origin`. Anything else is refused.
    pub fn post(origin: &str, endpoint: &str, body: &Value) -> Result<Self, String> {
        if !ORIGINS.contains(&origin) {
            return Err("This site is not one a signed-in page may be asked to call.".into());
        }
        let name_ok = !endpoint.is_empty()
            && endpoint.len() <= 64
            && endpoint.starts_with(|c: char| c.is_ascii_alphabetic())
            && endpoint.bytes().all(|byte| byte.is_ascii_alphanumeric());
        if !name_ok {
            return Err("The endpoint must be a bare API name.".into());
        }
        let body = body.to_string();
        if body.len() > MAX_BODY {
            return Err("The request is too large to send.".into());
        }
        Ok(Self {
            origin: origin.to_owned(),
            path: format!("{API_FOLDER}{endpoint}"),
            body,
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// The path the call goes to, in the API folder of its origin.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The JSON the call sends.
    pub fn body(&self) -> &str {
        &self.body
    }

    /// The small page of the site this call is made from.
    pub fn document(&self) -> String {
        format!("{}{DOCUMENT}", self.origin)
    }

    pub(super) fn protocol(self) -> (&'static str, Value) {
        let spec = json!({
            "origin": self.origin,
            "path": self.path,
            "body": self.body,
            "timeoutMs": TIMEOUT_MS,
            "limit": MAX_RESPONSE,
        });
        (
            "Runtime.evaluate",
            json!({
                "expression": format!("({})({spec})", Self::SOURCE),
                "awaitPromise": true,
                "returnByValue": true,
                "silent": true,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_the_script_run_in_the_page_with_the_request_it_names() {
        let call = SessionCall::post(
            "https://app.notion.com",
            "loadPageChunk",
            &json!({"pageId": "abc", "note": "a \"quote\"\u{2028}"}),
        )
        .unwrap();
        assert_eq!(call.document(), "https://app.notion.com/robots.txt");
        let (method, params) = call.protocol();
        assert_eq!(method, "Runtime.evaluate");
        // The answer is waited for, and comes back as data rather than as a handle to the page.
        assert_eq!(params["awaitPromise"], json!(true));
        assert_eq!(params["returnByValue"], json!(true));
        // It runs in the page's own world, which is the one with the site's origin and session.
        assert!(params.get("contextId").is_none());
        let expression = params["expression"].as_str().unwrap();
        assert!(expression.contains("async (spec) =>"));
        // The spec is the last argument of the call; its body is the request as one string, quotes and all.
        let spec: Value = serde_json::from_str(
            &expression[expression.rfind(")(").unwrap() + 2..expression.len() - 1],
        )
        .unwrap();
        assert_eq!(spec["path"], "/api/v3/loadPageChunk");
        assert_eq!(spec["origin"], "https://app.notion.com");
        let body: Value = serde_json::from_str(spec["body"].as_str().unwrap()).unwrap();
        assert_eq!(body["note"], "a \"quote\"\u{2028}");
    }

    #[test]
    fn only_the_listed_sites_and_their_api_names_are_called() {
        let body = json!({});
        for origin in [
            "https://evil.example",
            "http://app.notion.com",
            "https://app.notion.com.evil.example",
            "https://app.notion.com/",
            "",
        ] {
            assert!(
                SessionCall::post(origin, "getSpaces", &body).is_err(),
                "{origin}"
            );
        }
        for endpoint in [
            "",
            "../users/me",
            "getSpaces?x=1",
            "a/b",
            "9getSpaces",
            "get Spaces",
            &"a".repeat(65),
        ] {
            assert!(
                SessionCall::post("https://www.notion.so", endpoint, &body).is_err(),
                "{endpoint}"
            );
        }
        assert!(SessionCall::post("https://www.notion.so", "getSpaces", &body).is_ok());
    }

    #[test]
    fn an_oversize_request_is_refused() {
        let body = json!({"markdown": "x".repeat(MAX_BODY)});
        assert!(
            SessionCall::post("https://app.notion.com", "saveTransactionsFanout", &body).is_err()
        );
    }

    #[test]
    fn the_script_never_writes_or_returns_the_sessions_cookies() {
        let script = SessionCall::SOURCE;
        // It reads one account name, and writes no cookie.
        assert!(!script.contains("document.cookie ="));
        assert!(!script.contains("document.cookie="));
        assert!(!script.contains("token_v2"));
        // The answer holds a status and text, never a header or a cookie.
        assert!(!script.contains("headers.get"));
        assert!(!script.contains("set-cookie"));
    }
}
