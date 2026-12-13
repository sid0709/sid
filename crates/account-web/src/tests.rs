//! The website's requests must be the ones the apps make: the same keys from the same password, wraps the apps can
//! open, and key proofs the apps accept.

use account::crypto::{
    AccountKey, KdfParams, PasswordKeys, RecoveryKey, b64_decode, b64_decode_fixed, b64_encode,
    key_proof_matches,
};
use serde_json::{Value, json};

use super::run;

/// A sign-in waits in one place between its two calls, so the tests that sign in take turns.
static SIGN_IN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The smallest parameters the protocol accepts (19 456 KiB, 2 passes), so the tests run quickly.
fn kdf() -> KdfParams {
    KdfParams {
        alg: "argon2id".into(),
        m: 19_456,
        t: 2,
        p: 1,
    }
}

fn call(request: Value) -> Value {
    serde_json::from_str(&run(&request.to_string())).expect("the answer is JSON")
}

fn ok(request: Value) -> Value {
    let answer = call(request);
    assert!(answer.get("error").is_none(), "{answer}");
    answer["ok"].clone()
}

fn text(value: &Value) -> &str {
    value.as_str().expect("a string")
}

#[test]
fn a_registration_makes_keys_the_apps_can_open() {
    let answer = ok(json!({
        "op": "register", "email": " Kim@Example.com ", "password": "a long password", "kdf": kdf(),
        "device_name": "Website", "invite": "door",
    }));
    let body = &answer["body"];
    assert_eq!(body["email"], "kim@example.com");
    assert_eq!(body["invite"], "door");
    assert_eq!(body["device"]["platform"], "other");
    assert_eq!(body["device"]["name"], "Website");

    let keys = PasswordKeys::derive("a long password", "kim@example.com", &kdf()).unwrap();
    assert_eq!(text(&body["auth_key"]), keys.auth_key_b64());
    let account_key = keys
        .unwrap(
            &b64_decode(text(&body["wrapped_ak"])).unwrap(),
            "kim@example.com",
        )
        .unwrap();

    let recovery = RecoveryKey::parse(text(&answer["recovery_key"])).unwrap();
    assert_eq!(text(&body["recovery"]["auth"]), recovery.auth_b64());
    let recovered = recovery.unwrap(
        &b64_decode(text(&body["recovery"]["wrapped_ak"])).unwrap(),
        "kim@example.com",
    );
    assert_eq!(recovered.unwrap().to_bytes(), account_key.to_bytes());

    let device = &body["device"];
    let public_key = b64_decode_fixed::<32>(text(&device["public_key"])).unwrap();
    let proof = b64_decode(text(&device["key_proof"])).unwrap();
    assert!(key_proof_matches(
        &account_key,
        text(&device["id"]),
        &public_key,
        &proof
    ));
}

#[test]
fn a_short_password_is_refused_before_any_key_is_made() {
    let answer = call(json!({
        "op": "register", "email": "kim@example.com", "password": "short", "kdf": kdf(), "device_name": "Website",
    }));
    assert!(text(&answer["error"]).contains("at least 8"));
}

#[test]
fn a_sign_in_proves_its_device_with_the_account_key() {
    let _turn = SIGN_IN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let email = "lee@example.com";
    let keys = PasswordKeys::derive("the right password", email, &kdf()).unwrap();
    let account_key = AccountKey::generate();
    let wrapped_ak = b64_encode(keys.wrap(&account_key, email).unwrap());

    let begun = ok(json!({
        "op": "login", "email": "LEE@example.com", "password": "the right password", "kdf": kdf(),
        "device_name": "Website",
    }));
    let body = &begun["body"];
    assert_eq!(text(&body["auth_key"]), keys.auth_key_b64());
    assert!(body["device"].get("key_proof").is_none());

    let proved = ok(
        json!({ "op": "login_proof", "email": email, "wrapped_ak": wrapped_ak, "device_id": "dev-1" }),
    );
    let public_key = b64_decode_fixed::<32>(text(&body["device"]["public_key"])).unwrap();
    let proof = b64_decode(text(&proved["key_proof"])).unwrap();
    assert!(key_proof_matches(
        &account_key,
        "dev-1",
        &public_key,
        &proof
    ));

    // The sign-in is used up: a second proof needs a new sign-in.
    let again = call(
        json!({ "op": "login_proof", "email": email, "wrapped_ak": wrapped_ak, "device_id": "dev-1" }),
    );
    assert!(again.get("error").is_some());
}

#[test]
fn an_answer_for_another_password_does_not_open() {
    let _turn = SIGN_IN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let email = "park@example.com";
    let other = PasswordKeys::derive("someone else's password", email, &kdf()).unwrap();
    let wrapped_ak = b64_encode(other.wrap(&AccountKey::generate(), email).unwrap());
    ok(json!({
        "op": "login", "email": email, "password": "my own password", "kdf": kdf(), "device_name": "Website",
    }));
    let answer = call(
        json!({ "op": "login_proof", "email": email, "wrapped_ak": wrapped_ak, "device_id": "dev-2" }),
    );
    assert!(text(&answer["error"]).contains("does not open"));
}

#[test]
fn the_auth_key_for_deleting_is_the_one_the_server_knows() {
    let answer = ok(
        json!({ "op": "auth_key", "email": "Choi@Example.com", "password": "a long password", "kdf": kdf() }),
    );
    let keys = PasswordKeys::derive("a long password", "choi@example.com", &kdf()).unwrap();
    assert_eq!(text(&answer["auth_key"]), keys.auth_key_b64());
}

#[test]
fn an_unknown_request_is_an_error_not_a_panic() {
    assert!(
        call(json!({ "op": "send_everything" }))
            .get("error")
            .is_some()
    );
    assert!(
        serde_json::from_str::<Value>(&run("not json"))
            .unwrap()
            .get("error")
            .is_some()
    );
}
