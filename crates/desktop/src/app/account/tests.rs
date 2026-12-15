use super::*;
use account::{
    HttpRequest, HttpResponse, KdfParams, SessionState,
    transport::{HttpStream, Method},
};

#[derive(Default)]
struct MemoryCredentials(Mutex<Option<SessionState>>);

impl credentials::Credentials for MemoryCredentials {
    fn load(&self) -> account::Result<Option<SessionState>> {
        Ok(lock(&self.0).clone())
    }

    fn keep(&self, state: Option<&SessionState>) -> account::Result<()> {
        *lock(&self.0) = state.cloned();
        Ok(())
    }
}

struct FakeServer(Mutex<Vec<(Method, String)>>);

impl Transport for FakeServer {
    fn execute(&self, request: HttpRequest) -> account::Result<HttpResponse> {
        let answer = match (request.method, request.url.as_str()) {
            (Method::Delete, "https://sync.example/v1/sessions") => (204, ""),
            (Method::Get, "https://sync.example/v1/devices") => (200, r#"{"devices":[]}"#),
            (_, _) => return Err(Error::Network("unexpected request".into())),
        };
        lock(&self.0).push((request.method, request.url));
        Ok(HttpResponse {
            status: answer.0,
            headers: vec![],
            body: answer.1.as_bytes().to_vec(),
        })
    }

    fn stream(&self, _: HttpRequest) -> account::Result<HttpStream> {
        Err(Error::Network("no event stream".into()))
    }
}

#[test]
fn endpoints_use_https_or_loopback_without_credentials() {
    assert_eq!(
        server_address(" https://SYNC.Example/api/ "),
        Some("https://sync.example/api".into())
    );
    assert!(server_address("http://[::1]:8080").is_some());
    assert!(server_address("http://localhost:8080").is_some());
    for invalid in [
        "http://sync.example",
        "ftp://localhost",
        "https://a.example?x=1",
        "https://bob:pass@example.org",
        "http://localhost.example",
        "https://example.org#fragment",
        "https://example.org\\localhost",
    ] {
        assert!(server_address(invalid).is_none(), "{invalid}");
    }
}

fn form(invite: &'static str) -> impl Fn(&str) -> String + Copy {
    move |name| match name {
        "server" => "https://sync.example".to_owned(),
        "email" => "a@b.example".to_owned(),
        "password" => "correct horse battery".to_owned(),
        "invite" => invite.to_owned(),
        _ => String::new(),
    }
}

fn invite_of(action: &str, invite: &'static str) -> Option<Option<String>> {
    match Command::parse(action, form(invite)) {
        Some(Command::Authenticate(credentials)) => Some(credentials.invite),
        _ => None,
    }
}

#[test]
fn only_a_registration_carries_the_invite_code() {
    assert_eq!(
        invite_of("account-register", " beta-123 "),
        Some(Some("beta-123".into()))
    );
    assert_eq!(invite_of("account-register", ""), Some(None));
    assert_eq!(invite_of("account-login", "beta-123"), Some(None));
}

#[test]
fn an_invite_code_that_is_too_long_or_has_control_characters_is_refused() {
    let long: &'static str = Box::leak("x".repeat(129).into_boxed_str());
    assert_eq!(invite_of("account-register", long), None);
    assert_eq!(invite_of("account-register", "a\nb"), None);
}

#[test]
fn a_page_can_open_or_refuse_a_join_request_but_never_grant_one() {
    let fields = |value: &'static str| {
        move |name: &str| match name {
            "value" => value.to_owned(),
            "recovery" => "ABCD-EFGH".to_owned(),
            _ => String::new(),
        }
    };
    assert!(matches!(
        Command::parse("account-join-open", fields("j-1_A")),
        Some(Command::OpenJoin(id)) if id == "j-1_A"
    ));
    assert!(matches!(
        Command::parse("account-join-deny", fields("j1")),
        Some(Command::DenyJoin(_))
    ));
    // Granting needs the codes compared and Touch ID, which only a window asks for.
    for action in [
        "account-join-grant",
        "account-grant-join",
        "account-join-approve",
    ] {
        assert!(Command::parse(action, fields("j1")).is_none(), "{action}");
    }
    assert!(Command::parse("account-join-open", fields("../j1")).is_none());
    assert!(Command::parse("account-join-open", fields("")).is_none());
    assert!(matches!(
        Command::parse("account-pending-recovery", fields("")),
        Some(Command::UnlockWithRecovery(_))
    ));
    assert!(Command::parse("account-pending-password", fields("")).is_none());
    assert!(matches!(
        Command::parse("account-google-cancel", fields("confirm")),
        Some(Command::CancelProvider)
    ));
    assert!(Command::parse("account-google-cancel", fields("yes")).is_none());
    // Keeping the account may come from a page; deleting it only after a prompt and Touch ID.
    assert!(matches!(
        Command::parse("account-deletion-cancel", fields("confirm")),
        Some(Command::CancelDeletion)
    ));
    for action in ["account-deletion-confirm", "account-confirm-deletion"] {
        assert!(
            Command::parse(action, fields("confirm")).is_none(),
            "{action}"
        );
    }
}

#[test]
fn a_google_sign_up_takes_an_optional_invite_code() {
    let fields = |value: &'static str, invite: &'static str| {
        move |name: &str| match name {
            "value" => value.to_owned(),
            "invite" => invite.to_owned(),
            _ => String::new(),
        }
    };
    let invite =
        |value, invite| match Command::parse("account-google-create", fields(value, invite)) {
            Some(Command::CreateWithProvider { invite }) => Some(invite),
            _ => None,
        };
    assert_eq!(
        invite("confirm", " beta-123 "),
        Some(Some("beta-123".into()))
    );
    assert_eq!(invite("confirm", ""), Some(None));
    assert_eq!(invite("confirm", "a\nb"), None);
    let long: &'static str = Box::leak("x".repeat(129).into_boxed_str());
    assert_eq!(invite("confirm", long), None);
    assert_eq!(invite("yes", "beta-123"), None);
}

#[test]
fn a_worker_resumes_and_signs_out_a_profile_with_a_fake_server() {
    let credentials = Arc::new(MemoryCredentials::default());
    *lock(&credentials.0) = Some(sample_session());
    let server = Arc::new(FakeServer(Mutex::default()));
    let service = AccountService::start(
        credentials.clone(),
        "Sid".into(),
        Some(server.clone()),
        None,
    )
    .unwrap();
    wait_for(|| service.revision() >= 1);
    assert_eq!(service.view().email.as_deref(), Some("user@example.org"));
    assert!(service.signed_in_account().is_some());
    assert!(service.send(Command::SignOut));
    wait_for(|| {
        let view = service.view();
        !view.loading && view.email.is_none()
    });
    assert!(service.view().email.is_none());
    assert!(lock(&credentials.0).is_none());
    assert_eq!(lock(&server.0).len(), 2);
}

fn wait_for(done: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while !done() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn sample_session() -> SessionState {
    SessionState {
        server: "https://sync.example".into(),
        account_id: "account".into(),
        device_id: "device".into(),
        device_name: "Sid".into(),
        platform: "macos".into(),
        email: "user@example.org".into(),
        kdf: KdfParams::standard(),
        account_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        device_secret: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        access_token: "unit-test-access".into(),
        access_expires_at: u64::MAX,
        refresh_token: "unit-test-refresh".into(),
        refresh_expires_at: u64::MAX,
        keys_bound_to_account: false,
    }
}

pub(super) fn sample_account() -> Account {
    Account::resume(
        AccountConfig::new("https://sync.example", "Sid", "macos"),
        sample_session(),
    )
    .unwrap()
}
