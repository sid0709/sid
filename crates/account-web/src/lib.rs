//! Sid account sign-up and sign-in for the website (`sid-server/web`, the `/account/` page).
//!
//! The page cannot use the `account` crate's client, whose HTTP blocks, so this crate keeps only what must happen in
//! the browser: key derivation (Argon2id), the account key and its two wraps, the recovery key and the device key
//! proof, all from `account::crypto` and written with `account::protocol`'s request types, so the website and the apps
//! make the same keys and the same requests. The page sends the requests it is handed. It never sees the
//! password-derived keys or the account key: between the two calls of a sign-in the master key stays in this module.
//!
//! [`run`] takes one JSON request (`{"op": ...}`) and answers `{"ok": ...}` or `{"error": "..."}`; `wasm.rs` exposes
//! it to the page as WebAssembly.

use std::sync::Mutex;

use account::client::MIN_PASSWORD_CHARS;
use account::crypto::{
    AccountKey, DeviceKeys, KdfParams, PasswordKeys, RecoveryKey, b64_decode, b64_encode,
    derive_master, device_key_proof, normalize_email,
};
use account::protocol::{DeviceRegistration, LoginRequest, RecoveryBlock, RegisterRequest};
use serde::Deserialize;
use serde_json::{Value, json};
use zeroize::Zeroizing;

#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
mod wasm;

/// The platform the website signs in as (`sid-server/docs/protocol.md`, 4.2).
const PLATFORM: &str = "other";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    /// The body of `POST /v1/accounts`, and the recovery key to show once.
    Register {
        email: String,
        password: Zeroizing<String>,
        kdf: KdfParams,
        device_name: String,
        #[serde(default)]
        invite: Option<String>,
    },
    /// The body of `POST /v1/sessions`; the sign-in waits here for `login_proof`.
    Login {
        email: String,
        password: Zeroizing<String>,
        kdf: KdfParams,
        device_name: String,
    },
    /// The key proof for `PATCH /v1/devices/{id}`, from the sign-in's answer (`wrapped_ak`, `device_id`).
    LoginProof {
        email: String,
        wrapped_ak: String,
        device_id: String,
    },
    /// The `auth_key` that `POST /v1/account/delete` asks for.
    AuthKey {
        email: String,
        password: Zeroizing<String>,
        kdf: KdfParams,
    },
}

/// A sign-in between its two calls: the master key and the public key of the device it registered.
struct Pending {
    email: String,
    master: Zeroizing<[u8; 32]>,
    public_key: [u8; 32],
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

/// Answers one JSON request with one JSON object.
pub fn run(request: &str) -> String {
    let answer = serde_json::from_str::<Request>(request)
        .map_err(|_| "The request is not one this module knows.".to_owned())
        .and_then(answer);
    match answer {
        Ok(value) => json!({ "ok": value }),
        Err(error) => json!({ "error": error }),
    }
    .to_string()
}

fn answer(request: Request) -> Result<Value, String> {
    match request {
        Request::Register {
            email,
            password,
            kdf,
            device_name,
            invite,
        } => register(&email, &password, &kdf, &device_name, invite.as_deref()),
        Request::Login {
            email,
            password,
            kdf,
            device_name,
        } => login(&email, &password, &kdf, &device_name),
        Request::LoginProof {
            email,
            wrapped_ak,
            device_id,
        } => login_proof(&email, &wrapped_ak, &device_id),
        Request::AuthKey {
            email,
            password,
            kdf,
        } => {
            let keys =
                PasswordKeys::derive(&password, &normalize_email(&email), &kdf).map_err(text)?;
            Ok(json!({ "auth_key": keys.auth_key_b64() }))
        }
    }
}

fn register(
    email: &str,
    password: &str,
    kdf: &KdfParams,
    name: &str,
    invite: Option<&str>,
) -> Result<Value, String> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(format!(
            "Use at least {MIN_PASSWORD_CHARS} characters for the password."
        ));
    }
    let email = normalize_email(email);
    let keys = PasswordKeys::derive(password, &email, kdf).map_err(text)?;
    let account_key = AccountKey::generate();
    let recovery = RecoveryKey::generate();
    let device_keys = DeviceKeys::generate();
    let device_id = random_id()?;
    let proof = device_key_proof(&account_key, &device_id, &device_keys.public_key());
    let body = RegisterRequest {
        email: &email,
        auth_key: keys.auth_key_b64(),
        kdf,
        wrapped_ak: b64_encode(keys.wrap(&account_key, &email).map_err(text)?),
        recovery: RecoveryBlock {
            auth: recovery.auth_b64(),
            wrapped_ak: b64_encode(recovery.wrap(&account_key, &email).map_err(text)?),
        },
        device: device(&device_id, name, &device_keys, Some(proof)),
        invite,
    };
    Ok(json!({ "body": body, "recovery_key": recovery.display() }))
}

fn login(email: &str, password: &str, kdf: &KdfParams, name: &str) -> Result<Value, String> {
    let email = normalize_email(email);
    let master = derive_master(password, &email, kdf).map_err(text)?;
    let keys = PasswordKeys::from_master(&master);
    let device_keys = DeviceKeys::generate();
    let device_id = random_id()?;
    let body = LoginRequest {
        email: &email,
        auth_key: keys.auth_key_b64(),
        device: device(&device_id, name, &device_keys, None),
    };
    let answer = json!({ "body": body });
    let pending = Pending {
        email,
        master,
        public_key: device_keys.public_key(),
    };
    *PENDING.lock().map_err(|_| "The sign-in could not start.")? = Some(pending);
    Ok(answer)
}

fn login_proof(email: &str, wrapped_ak: &str, device_id: &str) -> Result<Value, String> {
    let pending = PENDING
        .lock()
        .map_err(|_| "Start the sign-in again.")?
        .take()
        .ok_or("Start the sign-in again.")?;
    if pending.email != normalize_email(email) {
        return Err("Start the sign-in again.".into());
    }
    let keys = PasswordKeys::from_master(&pending.master);
    let wrapped = b64_decode(wrapped_ak).map_err(text)?;
    let account_key = keys
        .unwrap(&wrapped, &pending.email)
        .map_err(|_| "The account key does not open with this password.")?;
    let proof = device_key_proof(&account_key, device_id, &pending.public_key);
    Ok(json!({ "key_proof": b64_encode(proof) }))
}

fn device(id: &str, name: &str, keys: &DeviceKeys, proof: Option<[u8; 32]>) -> DeviceRegistration {
    DeviceRegistration {
        id: id.to_owned(),
        name: name.to_owned(),
        platform: PLATFORM.to_owned(),
        public_key: b64_encode(keys.public_key()),
        key_proof: proof.map(b64_encode),
    }
}

/// A device id: 16 random bytes, as the apps make them.
fn random_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "This browser gave no random numbers.")?;
    Ok(b64_encode(bytes))
}

fn text(error: account::Error) -> String {
    error.to_string()
}
