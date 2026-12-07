//! The blocking HTTP seam. The library speaks JSON over a [`Transport`] it is given, so a host with its own network
//! stack (the desktop's proxy settings, a mobile app's `URLSession` through a wrapper) can supply it. With the
//! `ureq` feature the library brings one of its own.

use std::{io::Read, time::Duration};

use crate::error::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HttpRequest {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// How long the whole call may take. A stream's is how long it may stay open.
    pub timeout: Duration,
}

#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// A header's value, by name without regard to case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// An open response whose body is read as it arrives (the event stream).
pub struct HttpStream {
    pub status: u16,
    pub reader: Box<dyn Read + Send>,
}

/// Makes the HTTP calls. Every call blocks; an error is "no answer" (network, TLS, timeout), never an HTTP status:
/// a 4xx or 5xx is a successful call with that status.
pub trait Transport: Send + Sync {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse>;

    /// Like [`Transport::execute`] but returns once the headers are in, leaving the body to be read.
    fn stream(&self, request: HttpRequest) -> Result<HttpStream>;
}

/// The largest answer body read into memory.
pub const MAX_RESPONSE: u64 = 128 * 1024 * 1024;

#[cfg(feature = "ureq")]
pub use ureq_transport::UreqTransport;

#[cfg(feature = "ureq")]
mod ureq_transport {
    use std::sync::OnceLock;

    use super::{HttpRequest, HttpResponse, HttpStream, MAX_RESPONSE, Method, Result, Transport};
    use crate::error::Error;

    /// The library's own transport: `ureq` over rustls. The proxy of the environment (`HTTPS_PROXY`) is used for
    /// remote servers and never for one on this machine.
    pub struct UreqTransport {
        remote: ureq::Agent,
        local: ureq::Agent,
    }

    fn agent(proxy: Option<ureq::Proxy>) -> ureq::Agent {
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            // Credentials and proofs are only for the person's chosen account origin.
            .max_redirects(0)
            .user_agent(concat!("sid-account/", env!("CARGO_PKG_VERSION")))
            .proxy(proxy)
            .build()
            .into()
    }

    impl UreqTransport {
        pub fn new() -> Self {
            static PROXY: OnceLock<Option<ureq::Proxy>> = OnceLock::new();
            let proxy = PROXY.get_or_init(ureq::Proxy::try_from_env).clone();
            Self {
                remote: agent(proxy),
                local: agent(None),
            }
        }

        fn agent_for(&self, url: &str) -> &ureq::Agent {
            let host = url.split_once("://").map_or("", |(_, rest)| {
                rest.split(['/', '?', '#']).next().unwrap_or("")
            });
            let host = host.rsplit('@').next().unwrap_or("");
            let name = host.strip_prefix('[').map_or_else(
                || host.split(':').next().unwrap_or(""),
                |inside| inside.split(']').next().unwrap_or(""),
            );
            if name == "localhost"
                || name == "127.0.0.1"
                || name == "::1"
                || name.ends_with(".localhost")
            {
                &self.local
            } else {
                &self.remote
            }
        }

        fn send(&self, request: HttpRequest) -> Result<ureq::http::Response<ureq::Body>> {
            let agent = self.agent_for(&request.url);
            let timeout = Some(request.timeout);
            macro_rules! build {
                ($builder:expr) => {{
                    let mut builder = $builder.config().timeout_global(timeout).build();
                    for (name, value) in &request.headers {
                        builder = builder.header(name, value);
                    }
                    builder
                }};
            }
            let outcome = match request.method {
                Method::Get => build!(agent.get(&request.url)).call(),
                Method::Delete => build!(agent.delete(&request.url)).call(),
                Method::Post => {
                    let builder = build!(agent.post(&request.url));
                    match &request.body {
                        Some(body) => builder.send(body.as_slice()),
                        None => builder.send_empty(),
                    }
                }
                Method::Put => {
                    let builder = build!(agent.put(&request.url));
                    match &request.body {
                        Some(body) => builder.send(body.as_slice()),
                        None => builder.send_empty(),
                    }
                }
                Method::Patch => {
                    let builder = build!(agent.patch(&request.url));
                    match &request.body {
                        Some(body) => builder.send(body.as_slice()),
                        None => builder.send_empty(),
                    }
                }
            };
            outcome.map_err(|error| Error::Network(error.to_string()))
        }
    }

    impl Default for UreqTransport {
        fn default() -> Self {
            Self::new()
        }
    }

    fn headers_of(response: &ureq::http::Response<ureq::Body>) -> Vec<(String, String)> {
        response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            })
            .collect()
    }

    impl Transport for UreqTransport {
        fn execute(&self, request: HttpRequest) -> Result<HttpResponse> {
            let mut response = self.send(request)?;
            let status = response.status().as_u16();
            let headers = headers_of(&response);
            let body = response
                .body_mut()
                .with_config()
                .limit(MAX_RESPONSE)
                .read_to_vec()
                .map_err(|error| Error::Network(error.to_string()))?;
            Ok(HttpResponse {
                status,
                headers,
                body,
            })
        }

        fn stream(&self, request: HttpRequest) -> Result<HttpStream> {
            let response = self.send(request)?;
            let status = response.status().as_u16();
            Ok(HttpStream {
                status,
                reader: Box::new(response.into_body().into_reader()),
            })
        }
    }
}
