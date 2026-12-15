//! What a signed-in device keeps between runs.

use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::crypto::KdfParams;

/// The state of a signed-in device. The host stores it where it keeps secrets (the Keychain, the Credential
/// Manager, the Secret Service, the Android Keystore) and hands it back to [`Account::resume`](crate::Account::resume).
/// The library calls the host's listener with a new copy every time it changes (a refresh rotates the refresh token,
/// and a token the host did not save is a token that stops working), and with `None` when the server signed the
/// device out.
///
/// `account_key`, `device_secret` and `refresh_token` are secrets. `Debug` prints none of them.
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct SessionState {
    /// The server's address, as signed in.
    pub server: String,
    pub email: String,
    pub account_id: String,
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    #[zeroize(skip)]
    pub kdf: KdfParams,
    /// The account key, base64url.
    pub account_key: String,
    /// This device's X25519 secret, base64url.
    pub device_secret: String,
    pub access_token: String,
    pub access_expires_at: u64,
    pub refresh_token: String,
    pub refresh_expires_at: u64,
    /// Whether the account's key wraps name the account id rather than the email: an account made with an identity
    /// provider (`sid-server/docs/federated-sign-in.md`). States kept before it existed read as `false`.
    #[serde(default)]
    #[zeroize(skip)]
    pub keys_bound_to_account: bool,
}

impl fmt::Debug for SessionState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionState")
            .field("server", &self.server)
            .field("account_id", &self.account_id)
            .field("device_id", &self.device_id)
            .field("device_name", &self.device_name)
            .field("secrets", &"[redacted]")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_does_not_print_secrets() {
        let state = SessionState {
            server: "https://sid.example".into(),
            email: "kim@example.com".into(),
            account_id: "acct".into(),
            device_id: "dev".into(),
            device_name: "Mac".into(),
            platform: "macos".into(),
            kdf: KdfParams::standard(),
            account_key: "AKSECRET".into(),
            device_secret: "DEVSECRET".into(),
            access_token: "ACCESSTOKEN".into(),
            access_expires_at: 1,
            refresh_token: "REFRESHSECRET".into(),
            refresh_expires_at: 2,
            keys_bound_to_account: false,
        };
        let text = format!("{state:?}");
        for secret in [
            "AKSECRET",
            "DEVSECRET",
            "ACCESSTOKEN",
            "REFRESHSECRET",
            "kim@example.com",
        ] {
            assert!(!text.contains(secret), "{secret} leaked");
        }
        let json = serde_json::to_string(&state).unwrap();
        let again: SessionState = serde_json::from_str(&json).unwrap();
        assert_eq!(again.account_key, "AKSECRET");
        // A state kept before provider accounts existed still reads.
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old.as_object_mut().unwrap().remove("keys_bound_to_account");
        let read: SessionState = serde_json::from_value(old).unwrap();
        assert!(!read.keys_bound_to_account);
    }
}
