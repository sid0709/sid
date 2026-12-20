use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
};

use serde_json::json;

use super::discover::{
    authorization_metadata_addresses, challenge, metadata, resource_metadata_addresses,
};
use super::*;

/// One request a fixture server was sent: its method, its path and query, and its body.
#[derive(Clone, Debug)]
struct Sent {
    method: String,
    target: String,
    body: String,
}

/// A server on this computer that answers each request with what `answer` gives for it: a status,
/// headers and a body. What it was sent is kept.
struct Fixture {
    address: String,
    sent: Arc<Mutex<Vec<Sent>>>,
}

impl Fixture {
    fn start(
        answer: impl Fn(&Sent, &str) -> (u16, Vec<(String, String)>, String) + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let sent = Arc::new(Mutex::new(Vec::new()));
        let (kept, base) = (sent.clone(), address.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() || line.is_empty() {
                    continue;
                }
                let mut parts = line.split_whitespace();
                let (method, target) = (
                    parts.next().unwrap_or("").to_owned(),
                    parts.next().unwrap_or("").to_owned(),
                );
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:")
                    {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let request = Sent {
                    method,
                    target,
                    body: String::from_utf8_lossy(&body).into_owned(),
                };
                kept.lock().unwrap().push(request.clone());
                let (status, headers, text) = answer(&request, &base);
                let mut stream = stream;
                let mut head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                    text.len()
                );
                for (name, value) in headers {
                    head.push_str(&format!("{name}: {value}\r\n"));
                }
                let _ = write!(stream, "{head}\r\n{text}");
            }
        });
        Fixture { address, sent }
    }

    fn sent(&self) -> Vec<Sent> {
        self.sent.lock().unwrap().clone()
    }
}

fn json_answer(value: serde_json::Value) -> (u16, Vec<(String, String)>, String) {
    (
        200,
        vec![("Content-Type".into(), "application/json".into())],
        value.to_string(),
    )
}

/// A server that wants a sign-in, as MCP's authorization describes one: the 401 names its
/// metadata, which names its authorization server at the same address, which registers clients.
fn signing_server() -> Fixture {
    Fixture::start(|sent, base| {
        match (
            sent.method.as_str(),
            sent.target.split('?').next().unwrap_or(""),
        ) {
            ("POST", "/mcp") => (
                401,
                vec![(
                    "WWW-Authenticate".into(),
                    format!(
                        r#"Bearer resource_metadata="{base}/.well-known/oauth-protected-resource/mcp", scope="files:read""#
                    ),
                )],
                String::new(),
            ),
            ("GET", "/.well-known/oauth-protected-resource/mcp") => json_answer(
                json!({"resource": format!("{base}/mcp"), "authorization_servers": [base]}),
            ),
            ("GET", "/.well-known/oauth-authorization-server") => json_answer(json!({
                "issuer": base,
                "authorization_endpoint": format!("{base}/authorize"),
                "token_endpoint": format!("{base}/token"),
                "registration_endpoint": format!("{base}/register"),
                "revocation_endpoint": format!("{base}/revoke"),
                "code_challenge_methods_supported": ["S256"],
            })),
            ("POST", "/register") => json_answer(json!({"client_id": "sid-client-1"})),
            ("POST", "/token") if sent.body.contains("grant_type=authorization_code") => {
                json_answer(
                    json!({"access_token": "access-1", "token_type": "Bearer", "expires_in": 3600, "refresh_token": "refresh-1"}),
                )
            }
            ("POST", "/token") => json_answer(
                json!({"access_token": "access-2", "token_type": "bearer", "expires_in": 3600, "refresh_token": "refresh-2"}),
            ),
            ("POST", "/revoke") => (200, Vec::new(), String::new()),
            _ => (404, Vec::new(), String::new()),
        }
    })
}

#[test]
fn the_challenge_names_the_metadata_and_the_scope() {
    let (named, scope) = challenge(
        r#"Bearer error="invalid_token", resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource", scope="files:read files:write""#,
    );
    assert_eq!(
        named.as_deref(),
        Some("https://mcp.example.com/.well-known/oauth-protected-resource")
    );
    assert_eq!(scope.as_deref(), Some("files:read files:write"));
    assert_eq!(
        challenge("Bearer realm=example, Scope=read").1.as_deref(),
        Some("read")
    );
    assert_eq!(challenge(""), (None, None));
}

#[test]
fn the_metadata_is_looked_for_where_mcp_says_in_its_order() {
    let endpoint = url::Url::parse("https://mcp.example.com/v1/mcp").unwrap();
    assert_eq!(
        resource_metadata_addresses(&endpoint),
        [
            "https://mcp.example.com/.well-known/oauth-protected-resource/v1/mcp",
            "https://mcp.example.com/.well-known/oauth-protected-resource",
        ]
    );
    let issuer = url::Url::parse("https://auth.example.com/tenant1").unwrap();
    assert_eq!(
        authorization_metadata_addresses(&issuer),
        [
            "https://auth.example.com/.well-known/oauth-authorization-server/tenant1",
            "https://auth.example.com/.well-known/openid-configuration/tenant1",
            "https://auth.example.com/tenant1/.well-known/openid-configuration",
        ]
    );
    assert_eq!(
        authorization_metadata_addresses(&url::Url::parse("https://auth.example.com").unwrap())
            .len(),
        2
    );
}

#[test]
fn a_sign_in_without_pkce_or_with_an_address_outside_https_is_not_used() {
    let fine = json!({"authorization_endpoint": "https://a.example/authorize", "token_endpoint": "https://a.example/token", "code_challenge_methods_supported": ["S256"], "client_id_metadata_document_supported": true});
    let read = metadata(&fine, "https://mcp.example/mcp", "read").unwrap();
    assert!(read.id_documents && read.registration_endpoint.is_none());
    let mut plain = fine.clone();
    plain["code_challenge_methods_supported"] = json!(["plain"]);
    assert!(metadata(&plain, "r", "").unwrap_err().contains("PKCE"));
    let mut open = fine.clone();
    open["token_endpoint"] = json!("http://a.example/token");
    assert!(metadata(&open, "r", "").is_err());
}

#[test]
fn the_page_of_the_sign_in_carries_pkce_the_state_the_resource_and_the_scope() {
    let found = metadata(&json!({"authorization_endpoint": "https://a.example/authorize?tenant=1", "token_endpoint": "https://a.example/token", "code_challenge_methods_supported": ["S256"]}), "https://mcp.example/mcp", "files:read").unwrap();
    let url = url::Url::parse(&authorization_url(
        &found,
        "client-1",
        "http://127.0.0.1:5000/callback",
        "state-1",
        "verifier-1",
    ))
    .unwrap();
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["tenant"], "1");
    assert_eq!(query["response_type"], "code");
    assert_eq!(query["client_id"], "client-1");
    assert_eq!(query["redirect_uri"], "http://127.0.0.1:5000/callback");
    assert_eq!(query["state"], "state-1");
    assert_eq!(query["code_challenge_method"], "S256");
    assert_eq!(
        query["code_challenge"],
        URL_SAFE_NO_PAD.encode(digest(&SHA256, b"verifier-1"))
    );
    assert_eq!(query["resource"], "https://mcp.example/mcp");
    assert_eq!(query["scope"], "files:read");
}

#[test]
fn sid_registers_dynamically_then_by_its_document_then_with_a_client_made_by_hand() {
    let base = metadata(&json!({"authorization_endpoint": "https://a.example/authorize", "token_endpoint": "https://a.example/token", "code_challenge_methods_supported": ["S256"], "client_id_metadata_document_supported": true}), "r", "").unwrap();
    // A server that registers clients registers Sid with the listener's exact address, before the document is looked at.
    let server = signing_server();
    let both = Metadata {
        registration_endpoint: Some(format!("{}/register", server.address)),
        ..base.clone()
    };
    let mut asked = false;
    let client = register(
        &both,
        "http://127.0.0.1:7/callback",
        Some("by-hand"),
        || {
            asked = true;
            true
        },
    )
    .unwrap();
    assert_eq!(client.id, "sid-client-1");
    assert!(
        !asked,
        "the document is not looked for when the server registers Sid"
    );
    let registration: serde_json::Value = serde_json::from_str(&server.sent()[0].body).unwrap();
    assert_eq!(
        registration["redirect_uris"],
        json!(["http://127.0.0.1:7/callback"])
    );
    assert_eq!(registration["token_endpoint_auth_method"], "none");
    // One that refuses Sid, or registers no client, gets the document when it takes one and the document is up.
    let refusing = Fixture::start(|_, _| {
        (
            400,
            Vec::new(),
            r#"{"error":"invalid_client_metadata"}"#.to_owned(),
        )
    });
    let refused = Metadata {
        registration_endpoint: Some(format!("{}/register", refusing.address)),
        ..base.clone()
    };
    assert_eq!(
        register(&refused, "x", None, || true).unwrap().id,
        CLIENT_ID_DOCUMENT
    );
    assert!(
        register(&refused, "x", None, || false)
            .unwrap_err()
            .contains("would not register Sid"),
        "the refusal is said"
    );
    assert_eq!(
        register(&base, "x", None, || true).unwrap().id,
        CLIENT_ID_DOCUMENT
    );
    // Then a client made by hand; with none of these, the server needs one.
    assert_eq!(
        register(
            &Metadata {
                id_documents: false,
                ..base.clone()
            },
            "x",
            Some("by-hand"),
            || true
        )
        .unwrap()
        .id,
        "by-hand"
    );
    assert!(
        register(
            &Metadata {
                id_documents: true,
                ..base
            },
            "x",
            None,
            || false
        )
        .unwrap_err()
        .contains("by hand")
    );
}

#[test]
fn a_server_that_answers_with_no_token_wants_no_sign_in() {
    let open = Fixture::start(|_, _| json_answer(json!({"jsonrpc": "2.0", "id": 1, "result": {}})));
    assert!(probe(&format!("{}/mcp", open.address)).unwrap().is_none());
    assert!(probe("ftp://example.com/mcp").is_err());
}

#[test]
fn a_whole_sign_in_registers_signs_in_at_the_listener_trades_the_code_renews_and_revokes() {
    let server = signing_server();
    let found = probe(&format!("{}/mcp", server.address))
        .unwrap()
        .expect("a sign-in");
    assert_eq!(found.metadata.scope, "files:read");
    assert_eq!(found.metadata.resource, format!("{}/mcp", server.address));
    let sign_in = found.begin(None).unwrap();
    let page = url::Url::parse(&sign_in.url).unwrap();
    let query: std::collections::HashMap<_, _> = page.query_pairs().into_owned().collect();
    assert_eq!(query["client_id"], "sid-client-1");
    // The browser comes back to the listener with the code, as the server's page sends it.
    let back = format!(
        "{}?code=the-code&state={}",
        query["redirect_uri"], query["state"]
    );
    let browser = thread::spawn(move || {
        let _ = ureq::Agent::config_builder()
            .proxy(None)
            .build()
            .new_agent()
            .get(&back)
            .call();
    });
    let (mut grant, access) = sign_in.finish(&AtomicBool::new(false)).unwrap();
    browser.join().unwrap();
    assert_eq!(access.as_str(), "access-1");
    assert!(!grant.expired());
    let traded = server
        .sent()
        .into_iter()
        .find(|sent| sent.target == "/token")
        .unwrap();
    assert!(
        traded.body.contains("code=the-code")
            && traded.body.contains("code_verifier=")
            && traded.body.contains("client_id=sid-client-1")
    );
    assert!(traded.body.contains(&format!(
            "resource={}",
            url::form_urlencoded::byte_serialize(format!("{}/mcp", server.address).as_bytes())
                .collect::<String>()
        )));
    assert_eq!(grant.renew().unwrap().as_str(), "access-2");
    assert_eq!(
        grant.refresh_token.as_deref(),
        Some("refresh-2"),
        "the refresh token the server turned"
    );
    grant.revoke("access-2");
    let revoked = server
        .sent()
        .into_iter()
        .find(|sent| sent.target == "/revoke")
        .unwrap();
    assert!(
        revoked.body.contains("token=refresh-2")
            && revoked.body.contains("token_type_hint=refresh_token")
    );
    let kept: serde_json::Value = serde_json::to_value(&grant).unwrap();
    assert!(
        kept.get("client_secret").is_none(),
        "nothing kept for a client with no secret"
    );
}

#[test]
fn a_token_answer_gives_the_access_token_and_when_it_runs_out() {
    let issued =
        tokens(&json!({"access_token": "a", "token_type": "Bearer", "expires_in": 60})).unwrap();
    assert_eq!(issued.access.as_str(), "a");
    assert!(issued.refresh.is_none() && issued.expires_at.is_some());
    assert!(tokens(&json!({"access_token": "a", "token_type": "mac"})).is_err());
    assert!(tokens(&json!({"token_type": "Bearer"})).is_err());
}
