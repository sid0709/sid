//! The server's address and the JSON calls over a [`Transport`].

use std::{sync::Arc, time::Duration};

use serde::{Serialize, de::DeserializeOwned};

use crate::{
    error::{Error, Result},
    protocol::ErrorEnvelope,
    transport::{HttpRequest, HttpResponse, Method, Transport},
};

/// How long an ordinary call may take.
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// A server address that is safe to send keys to: `https`, or `http` for a server on this machine.
pub(crate) fn normalize_server(address: &str) -> Result<String> {
    let address = address.trim().trim_end_matches('/');
    let (scheme, rest) = address.split_once("://").ok_or(Error::Invalid(
        "the server address needs http:// or https://",
    ))?;
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if rest.contains(['?', '#']) || authority.is_empty() || authority.contains('@') {
        return Err(Error::Invalid("the server address"));
    }
    let host = authority.strip_prefix('[').map_or_else(
        || {
            authority
                .split(':')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        },
        |inside| inside.split(']').next().unwrap_or("").to_ascii_lowercase(),
    );
    let on_this_machine =
        host == "localhost" || host == "127.0.0.1" || host == "::1" || host.ends_with(".localhost");
    match scheme.as_str() {
        "https" => {}
        "http" if on_this_machine => {}
        "http" => return Err(Error::Invalid("the server must use https")),
        _ => {
            return Err(Error::Invalid(
                "the server address needs http:// or https://",
            ));
        }
    }
    Ok(format!("{scheme}://{rest}"))
}

#[derive(Clone)]
pub(crate) struct Api {
    base: String,
    transport: Arc<dyn Transport>,
}

impl Api {
    pub fn new(server: &str, transport: Arc<dyn Transport>) -> Result<Self> {
        Ok(Self {
            base: normalize_server(server)?,
            transport,
        })
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Vec<u8>>,
    ) -> HttpRequest {
        let mut headers = vec![("Accept".to_owned(), "application/json".to_owned())];
        if body.is_some() {
            headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
        }
        if let Some(token) = token {
            headers.push(("Authorization".to_owned(), format!("Bearer {token}")));
        }
        HttpRequest {
            method,
            url: format!("{}{path}", self.base),
            headers,
            body,
            timeout: CALL_TIMEOUT,
        }
    }

    /// One call: the answer when its status is a success, the server's error otherwise.
    pub fn send(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<&impl Serialize>,
    ) -> Result<HttpResponse> {
        let body = body
            .map(|body| serde_json::to_vec(body).map_err(|_| Error::Invalid("request body")))
            .transpose()?;
        let response = self
            .transport
            .execute(self.request(method, path, token, body))?;
        if (200..300).contains(&response.status) {
            Ok(response)
        } else {
            Err(error_of(&response))
        }
    }

    /// A call whose answer is JSON.
    pub fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<&impl Serialize>,
    ) -> Result<T> {
        let response = self.send(method, path, token, body)?;
        serde_json::from_slice(&response.body)
            .map_err(|_| Error::Protocol("the answer is not what the protocol says".into()))
    }

    pub(crate) fn stream_request(&self, path: &str, token: &str, timeout: Duration) -> HttpRequest {
        let mut request = self.request(Method::Get, path, Some(token), None);
        request.headers[0].1 = "text/event-stream".into();
        request.timeout = timeout;
        request
    }

    pub(crate) fn open_stream(&self, request: HttpRequest) -> Result<crate::transport::HttpStream> {
        let stream = self.transport.stream(request)?;
        if (200..300).contains(&stream.status) {
            Ok(stream)
        } else {
            let mut body = Vec::new();
            let mut reader = stream.reader;
            let _ = std::io::Read::read_to_end(
                &mut std::io::Read::take(&mut reader, 16 * 1024),
                &mut body,
            );
            Err(error_of(&HttpResponse {
                status: stream.status,
                headers: Vec::new(),
                body,
            }))
        }
    }
}

/// The error an answer with a failing status stands for.
pub(crate) fn error_of(response: &HttpResponse) -> Error {
    let retry_header = response
        .header("retry-after")
        .and_then(|value| value.trim().parse().ok());
    match serde_json::from_slice::<ErrorEnvelope>(&response.body) {
        Ok(envelope) => Error::Api {
            status: response.status,
            code: envelope.error.code,
            message: envelope.error.message,
            retry_after: envelope.error.retry_after.or(retry_header),
        },
        Err(_) => Error::Api {
            status: response.status,
            code: "unknown".into(),
            message: String::new(),
            retry_after: retry_header,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_this_machine_carries_the_keys() {
        assert_eq!(
            normalize_server("https://sid.example/").unwrap(),
            "https://sid.example"
        );
        assert_eq!(
            normalize_server("HTTPS://Sid.Example:8443/api/").unwrap(),
            "https://Sid.Example:8443/api"
        );
        assert!(normalize_server("http://localhost:8787").is_ok());
        assert!(normalize_server("http://127.0.0.1:9").is_ok());
        assert!(normalize_server("http://[::1]:9").is_ok());
        assert!(normalize_server("http://dev.localhost").is_ok());
        for bad in [
            "http://sid.example",
            "ftp://sid.example",
            "sid.example",
            "",
            "https://",
            "https://user:pw@sid.example",
            "https://sid.example/?x=1",
            "http://localhost.evil.example",
        ] {
            assert!(normalize_server(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn error_answers_become_errors_with_their_code_and_retry_hint() {
        let response = HttpResponse {
            status: 429,
            headers: vec![("Retry-After".into(), "9".into())],
            body: br#"{"error":{"code":"locked","message":"wait"}}"#.to_vec(),
        };
        match error_of(&response) {
            Error::Api {
                status,
                code,
                retry_after,
                ..
            } => {
                assert_eq!(
                    (status, code.as_str(), retry_after),
                    (429, "locked", Some(9))
                );
            }
            other => panic!("{other:?}"),
        }
        let bare = HttpResponse {
            status: 502,
            headers: Vec::new(),
            body: b"<html>bad gateway</html>".to_vec(),
        };
        assert!(matches!(error_of(&bare), Error::Api { status: 502, .. }));
        assert!(error_of(&bare).is_transient());
    }
}
