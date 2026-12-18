//! Signing Sid in to a server (MCP's authorization, protocol 2025-11-25; docs/connected-apps.md
//! §7.1). A server that answers a request with no token by 401 names where its sign-in is
//! (`discover.rs`). Sid registers itself there: dynamically (RFC 7591), with the listener's exact
//! address; else, when the server registers no client or refuses Sid, by its client ID metadata
//! document when the server takes one and Sid's is on its website; else with a client registered
//! for it once by hand. The person signs in on the server's page in a Sid tab (PKCE
//! S256, a `state`, the server as `resource`, RFC 8707), and the code comes back to a listener of
//! Sid's on this computer, as Google's sign-in does (`google::loopback`), so it never leaves the
//! Mac. The tokens are kept with the server in the profile's private store; the access token is
//! renewed before it runs out, and the grant is revoked when the server is removed.

mod discover;
#[cfg(test)]
mod tests;

use std::{
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::{Zeroize, Zeroizing};

use self::discover::Metadata;
use crate::services::google::loopback::Callback;

/// Sid's client ID metadata document, on its website: its address is Sid's id with a server that
/// takes such documents.
pub(crate) const CLIENT_ID_DOCUMENT: &str = "https://helpmesid.com/oauth/client.json";
/// The redirect address the document lists for this computer's listener, whatever its port.
const LOOPBACK: &str = "http://127.0.0.1/callback";
/// The largest answer read from a sign-in's requests.
const ANSWER_BYTES: u64 = 512 * 1024;

/// What Sid keeps of a sign-in with a server, beside the access token: how to renew it and revoke
/// it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Grant {
    client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    client_secret: Option<String>,
    token_endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revocation_endpoint: Option<String>,
    resource: String,
    #[serde(default)]
    scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refresh_token: Option<String>,
    /// When the access token runs out, in seconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expires_at: Option<u64>,
}

impl Drop for Grant {
    fn drop(&mut self) {
        if let Some(secret) = self.client_secret.as_mut() {
            secret.zeroize();
        }
        if let Some(token) = self.refresh_token.as_mut() {
            token.zeroize();
        }
    }
}

/// A server that wants a sign-in, and where it is.
pub(crate) struct Found {
    metadata: Metadata,
}

/// A sign-in under way: the page the person opens, and what waits for the code.
pub(crate) struct SignIn {
    callback: Callback,
    client: Client,
    metadata: Metadata,
    verifier: Zeroizing<String>,
    state: String,
    /// The server's sign-in page, for a tab.
    pub(crate) url: String,
}

/// Sid as the server's sign-in knows it.
#[derive(Debug, PartialEq, Eq)]
struct Client {
    id: String,
    secret: Option<Zeroizing<String>>,
}

/// Whether the server wants a sign-in: where it is when the server answers a request with no token
/// by 401; none when it answers.
pub(crate) fn probe(endpoint: &str) -> Result<Option<Found>, String> {
    let url =
        discover::allowed(endpoint).ok_or("The server's address is not one Sid signs in to.")?;
    let agent = agent_for(endpoint);
    let initialize = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "Sid", "version": env!("CARGO_PKG_VERSION")}},
    });
    let response = agent
        .post(endpoint)
        .config()
        .http_status_as_error(false)
        .build()
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .send(initialize.to_string().as_bytes())
        .map_err(crate::services::http::network)?;
    if response.status().as_u16() != 401 {
        return Ok(None);
    }
    let header = response
        .headers()
        .get("WWW-Authenticate")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let (named, scope) = discover::challenge(header);
    let resource_metadata = named
        .into_iter()
        .chain(discover::resource_metadata_addresses(&url))
        .find_map(|address| discover::fetch_json(&agent, &address));
    // A server of the protocol's 2025-03-26 version has no such metadata: its own origin is where
    // its sign-in is.
    let origin = url.origin().ascii_serialization();
    let (issuers, resource, scope) = match &resource_metadata {
        Some(document) => {
            let issuers: Vec<String> = document["authorization_servers"]
                .as_array()
                .map(|servers| {
                    servers
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let resource = document["resource"]
                .as_str()
                .filter(|resource| {
                    discover::allowed(resource).is_some_and(|named| named.origin() == url.origin())
                })
                .unwrap_or(endpoint)
                .to_owned();
            (
                issuers,
                resource,
                scope.unwrap_or_else(|| discover::listed_scope(document)),
            )
        }
        None => (vec![origin], endpoint.to_owned(), scope.unwrap_or_default()),
    };
    for issuer in issuers
        .iter()
        .filter_map(|issuer| discover::allowed(issuer))
    {
        for address in discover::authorization_metadata_addresses(&issuer) {
            if let Some(document) = discover::fetch_json(&agent, &address) {
                return discover::metadata(&document, &resource, &scope)
                    .map(|metadata| Some(Found { metadata }));
            }
        }
    }
    Err("The server asks for a sign-in, but Sid found no description of where it is.".into())
}

impl Found {
    /// Registers Sid with the server's sign-in and makes the page the person opens. `registered` is
    /// a client registered for Sid by hand, for a server that takes no other.
    pub(crate) fn begin(self, registered: Option<&str>) -> Result<SignIn, String> {
        let callback = Callback::bind()?;
        let client = register(&self.metadata, &callback.url, registered, document_ready)?;
        let verifier = Zeroizing::new(random_text()?);
        let state = random_text()?;
        let url = authorization_url(&self.metadata, &client.id, &callback.url, &state, &verifier);
        Ok(SignIn {
            callback,
            client,
            metadata: self.metadata,
            verifier,
            state,
            url,
        })
    }
}

/// The page of the server's sign-in for this client.
fn authorization_url(
    metadata: &Metadata,
    client: &str,
    redirect: &str,
    state: &str,
    verifier: &str,
) -> String {
    let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()));
    let mut url = url::Url::parse(&metadata.authorization_endpoint).expect("an allowed address");
    {
        let mut query = url.query_pairs_mut();
        query
            .append_pair("response_type", "code")
            .append_pair("client_id", client)
            .append_pair("redirect_uri", redirect)
            .append_pair("state", state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("resource", &metadata.resource);
        if !metadata.scope.is_empty() {
            query.append_pair("scope", &metadata.scope);
        }
    }
    url.into()
}

/// Sid's id with the server: one the server registers now, with the listener's exact `redirect`
/// (whatever its port, so that no server has to allow another port); else its document's address,
/// when the server takes one and the document is on Sid's website (`ready`, asked only then); else
/// the one registered by hand. A server that refuses to register Sid, and has no other way, says
/// why.
fn register(
    metadata: &Metadata,
    redirect: &str,
    registered: Option<&str>,
    ready: impl FnOnce() -> bool,
) -> Result<Client, String> {
    let refused = match &metadata.registration_endpoint {
        Some(endpoint) => match register_dynamically(endpoint, redirect) {
            Ok(client) => return Ok(client),
            Err(error) => Some(error),
        },
        None => None,
    };
    if metadata.id_documents && ready() {
        return Ok(Client {
            id: CLIENT_ID_DOCUMENT.into(),
            secret: None,
        });
    }
    if let Some(id) = registered.filter(|id| !id.is_empty()) {
        return Ok(Client {
            id: id.to_owned(),
            secret: None,
        });
    }
    Err(refused.unwrap_or_else(|| "The server's sign-in registers no new apps: it needs a client registered for Sid by hand, or a key.".into()))
}

/// Registers Sid with the server's sign-in now (RFC 7591), as a public client with this redirect.
fn register_dynamically(endpoint: &str, redirect: &str) -> Result<Client, String> {
    {
        let request = json!({
            "client_name": "Sid",
            "client_uri": "https://helpmesid.com",
            "redirect_uris": [redirect],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
        });
        let mut response = agent_for(endpoint)
            .post(endpoint)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send(request.to_string().as_bytes())
            .map_err(|error| {
                format!(
                    "The server would not register Sid. {}",
                    crate::services::http::network(error)
                )
            })?;
        let body: Value = serde_json::from_reader(
            response
                .body_mut()
                .with_config()
                .limit(ANSWER_BYTES)
                .reader(),
        )
        .map_err(|_| "The server's registration answer is not JSON.")?;
        let id = body["client_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or("The server registered Sid with no id.")?;
        let secret = body["client_secret"]
            .as_str()
            .filter(|secret| !secret.is_empty())
            .map(|secret| Zeroizing::new(secret.to_owned()));
        Ok(Client {
            id: id.to_owned(),
            secret,
        })
    }
}

/// Whether Sid's client ID metadata document is on its website, with this computer's redirect
/// address: read once a launch.
fn document_ready() -> bool {
    static READY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READY.get_or_init(|| {
        discover::fetch_json(&agent_for(CLIENT_ID_DOCUMENT), CLIENT_ID_DOCUMENT).is_some_and(
            |document| {
                document["client_id"] == CLIENT_ID_DOCUMENT
                    && document["redirect_uris"]
                        .as_array()
                        .is_some_and(|uris| uris.iter().any(|uri| uri == LOOPBACK))
            },
        )
    })
}

impl SignIn {
    /// Waits for the code at the listener, then trades it for the tokens: the grant, and the access
    /// token.
    pub(crate) fn finish(
        self,
        cancelled: &AtomicBool,
    ) -> Result<(Grant, Zeroizing<String>), String> {
        let code = Zeroizing::new(
            self.callback
                .wait(&self.state, cancelled)
                .map_err(|error| match error.as_str() {
                    "Google access was declined." => "The sign-in was declined.".to_owned(),
                    "Google sign-in timed out." => "The sign-in timed out.".to_owned(),
                    _ => error,
                })?,
        );
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", self.callback.url.as_str()),
            ("client_id", self.client.id.as_str()),
            ("code_verifier", self.verifier.as_str()),
            ("resource", self.metadata.resource.as_str()),
        ];
        if let Some(secret) = &self.client.secret {
            form.push(("client_secret", secret.as_str()));
        }
        let answer = post_form(&self.metadata.token_endpoint, &form)?;
        let Issued {
            access,
            refresh,
            expires_at,
        } = tokens(&answer)?;
        let grant = Grant {
            client_id: self.client.id.clone(),
            client_secret: self.client.secret.as_ref().map(|secret| secret.to_string()),
            token_endpoint: self.metadata.token_endpoint.clone(),
            revocation_endpoint: self.metadata.revocation_endpoint.clone(),
            resource: self.metadata.resource.clone(),
            scope: self.metadata.scope.clone(),
            refresh_token: refresh,
            expires_at,
        };
        Ok((grant, access))
    }
}

impl Grant {
    /// Whether the access token runs out within a minute.
    pub(crate) fn expired(&self) -> bool {
        self.expires_at
            .is_some_and(|at| now().saturating_add(60) >= at)
    }

    /// A new access token, with the refresh token (and the new one, when the server turns them).
    pub(crate) fn renew(&mut self) -> Result<Zeroizing<String>, String> {
        let refresh = self
            .refresh_token
            .clone()
            .map(Zeroizing::new)
            .ok_or("The sign-in has run out: sign in to the server again.")?;
        let mut form = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh.as_str()),
            ("client_id", self.client_id.as_str()),
            ("resource", self.resource.as_str()),
        ];
        if let Some(secret) = &self.client_secret {
            form.push(("client_secret", secret.as_str()));
        }
        let answer = post_form(&self.token_endpoint, &form)
            .map_err(|_| "The sign-in has run out: sign in to the server again.".to_owned())?;
        let Issued {
            access,
            refresh: turned,
            expires_at,
        } = tokens(&answer)?;
        if let Some(turned) = turned {
            self.refresh_token = Some(turned);
        }
        self.expires_at = expires_at;
        Ok(access)
    }

    /// Takes the grant back at the server, where it offers that; whatever it answers, Sid forgets it.
    pub(crate) fn revoke(&self, access: &str) {
        let Some(endpoint) = &self.revocation_endpoint else {
            return;
        };
        let (token, hint) = match &self.refresh_token {
            Some(refresh) => (refresh.as_str(), "refresh_token"),
            None => (access, "access_token"),
        };
        let _ = post_form(
            endpoint,
            &[
                ("token", token),
                ("token_type_hint", hint),
                ("client_id", self.client_id.as_str()),
            ],
        );
    }
}

/// What a token answer issued.
struct Issued {
    access: Zeroizing<String>,
    refresh: Option<String>,
    expires_at: Option<u64>,
}

/// The access token, the refresh token and when the access token runs out, from a token answer.
fn tokens(answer: &Value) -> Result<Issued, String> {
    let access = answer["access_token"]
        .as_str()
        .filter(|token| !token.is_empty())
        .ok_or("The server issued no access token.")?;
    if answer["token_type"]
        .as_str()
        .is_some_and(|kind| !kind.eq_ignore_ascii_case("bearer"))
    {
        return Err("The server issued a token Sid cannot send.".into());
    }
    Ok(Issued {
        access: Zeroizing::new(access.to_owned()),
        refresh: answer["refresh_token"]
            .as_str()
            .filter(|token| !token.is_empty())
            .map(str::to_owned),
        expires_at: answer["expires_in"]
            .as_u64()
            .map(|seconds| now().saturating_add(seconds)),
    })
}

/// A form posted to a sign-in's address, its JSON answer read.
fn post_form(address: &str, fields: &[(&str, &str)]) -> Result<Value, String> {
    discover::allowed(address).ok_or("The server's sign-in address is not one Sid sends to.")?;
    let body = Zeroizing::new(
        url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(fields)
            .finish(),
    );
    let mut response = agent_for(address)
        .post(address)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .send(body.as_bytes())
        .map_err(crate::services::http::network)?;
    if response.status().as_u16() == 204 {
        return Ok(Value::Null);
    }
    serde_json::from_reader(
        response
            .body_mut()
            .with_config()
            .limit(ANSWER_BYTES)
            .reader(),
    )
    .map_err(|_| "The server's answer is not JSON.".into())
}

/// The way a sign-in's requests go: HTTP to this computer goes straight, past any proxy.
fn agent_for(address: &str) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0);
    if address.starts_with("http://") {
        config.proxy(None).build().into()
    } else {
        config.build().into()
    }
}

fn random_text() -> Result<String, String> {
    let mut bytes = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *bytes).map_err(|_| "Could not start a secure sign-in.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_slice()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
