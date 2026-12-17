//! How a server says it wants a sign-in, and where: the 401 of a request with no token and its
//! `WWW-Authenticate` (`resource_metadata`, `scope`), the server's protected-resource metadata (RFC
//! 9728) and its authorization server's metadata (RFC 8414, or OpenID's), in the order MCP's
//! authorization (protocol 2025-11-25) asks a client to try them.

use serde_json::Value;

/// The largest metadata document read.
const METADATA_BYTES: u64 = 256 * 1024;

/// What the authorization server of a server says of itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Metadata {
    pub(super) authorization_endpoint: String,
    pub(super) token_endpoint: String,
    pub(super) registration_endpoint: Option<String>,
    pub(super) revocation_endpoint: Option<String>,
    /// It takes a client ID metadata document's address as a client's id.
    pub(super) id_documents: bool,
    /// The server's own address as the token's audience (`resource`).
    pub(super) resource: String,
    /// What to ask for: the 401's `scope`, else what the server lists.
    pub(super) scope: String,
}

/// A `WWW-Authenticate` header's `Bearer` parameters that matter here: `resource_metadata` and
/// `scope`.
pub(super) fn challenge(header: &str) -> (Option<String>, Option<String>) {
    let mut metadata = None;
    let mut scope = None;
    let rest = header.trim();
    let rest = rest
        .strip_prefix("Bearer")
        .or_else(|| rest.strip_prefix("bearer"))
        .unwrap_or(rest);
    let mut chars = rest.char_indices().peekable();
    let text = rest;
    while let Some((at, c)) = chars.next() {
        if !(c.is_ascii_alphabetic() || c == '_') {
            continue;
        }
        let start = at;
        let mut end = at + c.len_utf8();
        while let Some(&(next_at, next)) = chars.peek() {
            if next.is_ascii_alphanumeric() || next == '_' || next == '-' {
                end = next_at + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let name = &text[start..end];
        if chars.peek().map(|(_, next)| *next) != Some('=') {
            continue;
        }
        chars.next();
        let value = if chars.peek().map(|(_, next)| *next) == Some('"') {
            chars.next();
            let mut value = String::new();
            while let Some((_, next)) = chars.next() {
                match next {
                    '\\' => {
                        if let Some((_, escaped)) = chars.next() {
                            value.push(escaped);
                        }
                    }
                    '"' => break,
                    other => value.push(other),
                }
            }
            value
        } else {
            let mut value = String::new();
            while let Some(&(_, next)) = chars.peek() {
                if next == ',' || next.is_whitespace() {
                    break;
                }
                value.push(next);
                chars.next();
            }
            value
        };
        match name.to_ascii_lowercase().as_str() {
            "resource_metadata" => metadata = Some(value),
            "scope" => scope = Some(value),
            _ => {}
        }
    }
    (metadata, scope)
}

/// Where a server's protected-resource metadata may be, in order: at its path, then at its root.
pub(super) fn resource_metadata_addresses(endpoint: &url::Url) -> Vec<String> {
    let origin = endpoint.origin().ascii_serialization();
    let path = endpoint.path().trim_end_matches('/');
    let mut addresses = Vec::new();
    if !path.is_empty() {
        addresses.push(format!(
            "{origin}/.well-known/oauth-protected-resource{path}"
        ));
    }
    addresses.push(format!("{origin}/.well-known/oauth-protected-resource"));
    addresses
}

/// Where an authorization server's metadata may be, in order: OAuth's then OpenID's, each with the
/// issuer's path inserted after the well-known part, then OpenID's appended to the path.
pub(super) fn authorization_metadata_addresses(issuer: &url::Url) -> Vec<String> {
    let origin = issuer.origin().ascii_serialization();
    let path = issuer.path().trim_end_matches('/');
    if path.is_empty() {
        vec![
            format!("{origin}/.well-known/oauth-authorization-server"),
            format!("{origin}/.well-known/openid-configuration"),
        ]
    } else {
        vec![
            format!("{origin}/.well-known/oauth-authorization-server{path}"),
            format!("{origin}/.well-known/openid-configuration{path}"),
            format!("{origin}{path}/.well-known/openid-configuration"),
        ]
    }
}

/// An address Sid may send a sign-in's requests to: HTTPS, or HTTP to this computer.
pub(super) fn allowed(address: &str) -> Option<url::Url> {
    let url = url::Url::parse(address).ok()?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let fine = url.scheme() == "https" || (url.scheme() == "http" && local);
    (fine && url.has_host() && url.username().is_empty() && url.password().is_none()).then_some(url)
}

/// The authorization server's metadata from its JSON, when it can sign Sid in: its endpoints are
/// allowed addresses, and it does PKCE with S256 (MCP's clients refuse a server that does not say
/// so).
pub(super) fn metadata(document: &Value, resource: &str, scope: &str) -> Result<Metadata, String> {
    let address = |key: &str| {
        document[key]
            .as_str()
            .filter(|value| allowed(value).is_some())
            .map(str::to_owned)
    };
    let authorization_endpoint = address("authorization_endpoint")
        .ok_or("The server's sign-in has no authorization address.")?;
    let token_endpoint =
        address("token_endpoint").ok_or("The server's sign-in has no token address.")?;
    let s256 = document["code_challenge_methods_supported"]
        .as_array()
        .is_some_and(|methods| methods.iter().any(|method| method == "S256"));
    if !s256 {
        return Err("The server's sign-in does not say it protects the code with PKCE (S256), so Sid does not use it.".into());
    }
    Ok(Metadata {
        authorization_endpoint,
        token_endpoint,
        registration_endpoint: address("registration_endpoint"),
        revocation_endpoint: address("revocation_endpoint"),
        id_documents: document["client_id_metadata_document_supported"] == true,
        resource: resource.to_owned(),
        scope: scope.to_owned(),
    })
}

/// The scope a server lists, when the 401 named none.
pub(super) fn listed_scope(resource_metadata: &Value) -> String {
    resource_metadata["scopes_supported"]
        .as_array()
        .map(|scopes| {
            scopes
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

/// Reads a JSON document of metadata; none for an answer that is not one.
pub(super) fn fetch_json(agent: &ureq::Agent, address: &str) -> Option<Value> {
    allowed(address)?;
    let mut response = agent
        .get(address)
        .header("Accept", "application/json")
        .call()
        .ok()?;
    let body = response
        .body_mut()
        .with_config()
        .limit(METADATA_BYTES)
        .reader();
    serde_json::from_reader(body).ok().filter(Value::is_object)
}
