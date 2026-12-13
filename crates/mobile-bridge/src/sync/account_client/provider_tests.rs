//! The Google sign-in of the mobile apps against a scripted account server and Google, and what every provider call
//! does when no sign-in is in progress.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest as _, Sha256};

use super::{approvals::MobileApprovalProgress, joining::MobileProviderOutcome, *};

const SERVER: &str = "https://sid.test";
const CLIENT: &str = "1234-abcd.apps.googleusercontent.com";
const REDIRECT: &str = "com.googleusercontent.apps.1234-abcd:/oauth2redirect";

/// Answers like the account server and Google, and keeps what it was asked.
#[derive(Default)]
struct Scripted {
    asked: Mutex<Vec<(String, String, Vec<u8>)>>,
}

impl MobileAccountTransport for Scripted {
    fn request(&self, request: MobileAccountRequest) -> Result<MobileAccountResponse, SyncError> {
        let answer = match (request.method.as_str(), request.url.as_str()) {
            ("POST", "https://sid.test/v1/auth/nonce") => {
                r#"{"nonce":"nonce-1","expires_at":4000000000}"#
            }
            ("POST", "https://oauth2.googleapis.com/token") => {
                r#"{"access_token":"a","id_token":"h.b.s","expires_in":3599}"#
            }
            ("POST", "https://sid.test/v1/auth/provider") => {
                r#"{"status":"none","signup":"ticket-1","email":"kim@gmail.com","expires_at":4000000000}"#
            }
            _ => return Err(SyncError::Unavailable),
        };
        lock(&self.asked).push((request.method, request.url, request.body));
        Ok(MobileAccountResponse {
            status: 200,
            headers: HashMap::from([("content-type".into(), "application/json".into())]),
            body: answer.as_bytes().to_vec(),
        })
    }
}

struct NoSecrets;

impl MobileAccountSecrets for NoSecrets {
    fn load(&self) -> Result<Vec<u8>, SyncError> {
        Ok(Vec::new())
    }

    fn save(&self, _: Vec<u8>) -> Result<(), SyncError> {
        Ok(())
    }
}

fn phone(transport: Arc<dyn MobileAccountTransport>) -> MobileAccount {
    MobileAccount::new(
        transport,
        Arc::new(NoSecrets),
        "Sid (iPhone)".into(),
        "ios".into(),
    )
}

fn form(body: &[u8]) -> HashMap<String, String> {
    url::form_urlencoded::parse(body).into_owned().collect()
}

#[test]
fn a_google_sign_in_trades_the_code_with_the_verifier_and_offers_the_account() {
    let transport = Arc::new(Scripted::default());
    let account = phone(transport.clone());
    let start = account.google_begin(SERVER.into(), CLIENT.into()).unwrap();
    assert_eq!(
        start.callback_scheme,
        "com.googleusercontent.apps.1234-abcd"
    );
    let page: HashMap<String, String> = Url::parse(&start.url)
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect();
    assert_eq!(page["nonce"], "nonce-1", "the account server's nonce");
    assert_eq!(page["redirect_uri"], REDIRECT);

    let back = format!("{REDIRECT}?state={}&code=code-1", page["state"]);
    let outcome = account.google_finish(back).unwrap();
    assert!(matches!(
        outcome,
        MobileProviderOutcome::SignUp { email: Some(ref email) } if email == "kim@gmail.com"
    ));

    let asked = lock(&transport.asked);
    let (_, _, body) = asked
        .iter()
        .find(|(_, url, _)| url == "https://oauth2.googleapis.com/token")
        .unwrap();
    let fields = form(body);
    assert_eq!(fields["code"], "code-1");
    assert_eq!(fields["client_id"], CLIENT);
    assert_eq!(fields["redirect_uri"], REDIRECT);
    assert!(
        !fields.contains_key("client_secret"),
        "an iOS client has none"
    );
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(fields["code_verifier"].as_bytes()));
    assert_eq!(
        challenge, page["code_challenge"],
        "the verifier of this sign-in"
    );

    let (_, _, body) = asked
        .iter()
        .find(|(_, url, _)| url == "https://sid.test/v1/auth/provider")
        .unwrap();
    let sign_in: serde_json::Value = serde_json::from_slice(body).unwrap();
    assert_eq!(sign_in["provider"], "google");
    assert_eq!(sign_in["id_token"], "h.b.s");
    assert_eq!(sign_in["nonce"], "nonce-1");
    assert_eq!(sign_in["device"]["platform"], "ios");
    drop(asked);

    // The answer is spent: the same address cannot finish a second time, and cancelling the offer is harmless.
    let again = format!("{REDIRECT}?state={}&code=code-1", page["state"]);
    assert!(account.google_finish(again).is_err());
    account.provider_cancel().unwrap();
    assert!(account.google_create(String::new()).is_err());
}

#[test]
fn an_answer_for_another_sign_in_is_refused_before_anything_is_sent() {
    let transport = Arc::new(Scripted::default());
    let account = phone(transport.clone());
    account.google_begin(SERVER.into(), CLIENT.into()).unwrap();
    let forged = format!("{REDIRECT}?state=someone-elses&code=code-1");
    assert!(account.google_finish(forged).is_err());
    assert!(
        lock(&transport.asked)
            .iter()
            .all(|(_, url, _)| !url.contains("oauth2.googleapis.com")),
        "no code went to Google"
    );
    assert!(
        account
            .google_begin(SERVER.into(), "not-a-google-client".into())
            .is_err()
    );
}

#[test]
fn sign_in_with_apple_sends_the_token_the_servers_nonce_and_apples_code() {
    let transport = Arc::new(Scripted::default());
    let account = phone(transport.clone());
    let nonce = account.apple_begin(SERVER.into()).unwrap();
    assert_eq!(
        nonce, "nonce-1",
        "the account server's nonce, for Apple's request"
    );
    let outcome = account
        .apple_finish("h.b.s".into(), "apple-code".into())
        .unwrap();
    assert!(matches!(outcome, MobileProviderOutcome::SignUp { .. }));
    let asked = lock(&transport.asked);
    let (_, _, body) = asked
        .iter()
        .find(|(_, url, _)| url == "https://sid.test/v1/auth/provider")
        .unwrap();
    let sign_in: serde_json::Value = serde_json::from_slice(body).unwrap();
    assert_eq!(sign_in["provider"], "apple");
    assert_eq!(sign_in["id_token"], "h.b.s");
    assert_eq!(sign_in["nonce"], "nonce-1");
    assert_eq!(sign_in["code"], "apple-code");
    drop(asked);
    // Spent: the same answer cannot finish twice; a token that is no JWT is refused before anything is sent.
    assert!(account.apple_finish("h.b.s".into(), "c".into()).is_err());
    account.apple_begin(SERVER.into()).unwrap();
    assert!(
        account
            .apple_finish("not a token".into(), "c".into())
            .is_err()
    );
}

#[test]
fn without_a_sign_in_in_progress_every_step_says_so() {
    let account = phone(Arc::new(Scripted::default()));
    let nothing = |result: Result<(), SyncError>| assert!(result.is_err());
    nothing(account.google_finish("x:/y".into()).map(drop));
    nothing(account.google_create(String::new()).map(drop));
    nothing(account.join_request());
    nothing(account.join_wait(1).map(drop));
    nothing(account.unlock_with_recovery_key("key".into()));
    nothing(account.unlock_with_password("password".into()));
    account.provider_cancel().unwrap();
    account.google_cancel();

    let signed_out = |result: Result<(), SyncError>| {
        assert!(matches!(result, Err(SyncError::NotSignedIn)));
    };
    signed_out(account.join_requests().map(drop));
    signed_out(account.approval_open("r".into()));
    signed_out(
        account
            .approval_wait("r".into(), 1)
            .map(|_: MobileApprovalProgress| ()),
    );
    signed_out(account.approval_grant("r".into()));
    signed_out(account.approval_deny("r".into()));
    signed_out(account.deletion().map(drop));
    signed_out(account.confirm_deletion());
    signed_out(account.cancel_deletion());
    signed_out(account.google_reauth_begin(CLIENT.into()).map(drop));
    signed_out(account.sign_in_methods().map(drop));
    nothing(account.delete_account_with_google("x:/y".into()));
    nothing(account.apple_finish("h.b.s".into(), "c".into()).map(drop));
    signed_out(account.apple_reauth_begin().map(drop));
    nothing(account.delete_account_with_apple("h.b.s".into(), "c".into()));
    account.apple_cancel();
}
