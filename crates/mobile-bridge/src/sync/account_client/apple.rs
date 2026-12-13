//! Sign in with Apple on iPhone and iPad (`sid-server/docs/federated-sign-in.md` 4.9). The app asks Apple with
//! `ASAuthorizationAppleIDProvider`, giving it the account server's nonce from `apple_begin`; Apple puts the nonce in the
//! ID token as it is. The app hands back the ID token and Apple's authorization code, which the server trades for the
//! token it revokes when the account goes. What the sign-in leads to is the same as with Google (`joining`).

use account::{IdentityToken, Reauth};

use super::{joining::MobileProviderOutcome, *};

/// One Sign in with Apple, from `apple_begin` (or `apple_reauth_begin`) to its finish.
pub(super) struct AppleAttempt {
    server: String,
    nonce: String,
}

#[uniffi::export]
impl MobileAccount {
    /// The nonce for a Sign in with Apple to the account at `server`: give it to Apple's request as it is, then call
    /// `apple_finish`. Asks the account server: call off the UI thread.
    pub fn apple_begin(&self, server: String) -> Result<String, SyncError> {
        self.ensure_enabled()?;
        if lock(&self.session).is_some() {
            return Err(failed("already signed in"));
        }
        self.begin_apple(server)
    }

    /// Signs this device in with what Sign in with Apple gave: the ID token and the authorization code (both as UTF-8
    /// text). Call off the UI thread.
    pub fn apple_finish(
        &self,
        identity_token: String,
        authorization_code: String,
    ) -> Result<MobileProviderOutcome, SyncError> {
        let (server, token) = self.apple_token(identity_token, authorization_code)?;
        self.provider_sign_in(&server, &token)
    }

    /// The nonce for a fresh Sign in with Apple to the signed-in account, to prove the person is its owner (deleting an
    /// account without a password needs it). Then `delete_account_with_apple`. Call off the UI thread.
    pub fn apple_reauth_begin(&self) -> Result<String, SyncError> {
        self.ensure_enabled()?;
        if lock(&self.session).is_none() {
            return Err(SyncError::NotSignedIn);
        }
        let server = lock(&self.projection)
            .account
            .server
            .clone()
            .ok_or(SyncError::NotSignedIn)?;
        self.begin_apple(server)
    }

    /// Deletes the account and everything the server holds for it, after the fresh Sign in with Apple
    /// `apple_reauth_begin` started; the server revokes Apple's tokens for it. This device is signed out; what is on it
    /// stays. Call off the UI thread.
    pub fn delete_account_with_apple(
        &self,
        identity_token: String,
        authorization_code: String,
    ) -> Result<(), SyncError> {
        let (_, token) = self.apple_token(identity_token, authorization_code)?;
        self.operate(|device| {
            device
                .sync
                .account()
                .delete_account_with(Reauth::Identity(&token))
        })
    }

    /// Forgets a Sign in with Apple the person closed before it finished.
    pub fn apple_cancel(&self) {
        lock(&self.apple).take();
    }
}

impl MobileAccount {
    fn begin_apple(&self, server: String) -> Result<String, SyncError> {
        let nonce = Account::provider_nonce(&self.config(&server)?).map_err(error)?;
        *lock(&self.apple) = Some(AppleAttempt {
            server,
            nonce: nonce.clone(),
        });
        Ok(nonce)
    }

    /// The sign-in in progress, finished with what Apple gave. The attempt is spent either way.
    fn apple_token(
        &self,
        identity_token: String,
        authorization_code: String,
    ) -> Result<(String, IdentityToken), SyncError> {
        let attempt = lock(&self.apple)
            .take()
            .ok_or_else(|| failed("no Sign in with Apple in progress"))?;
        let id_token = identity_token.trim().to_owned();
        if id_token.is_empty() || id_token.len() > 8 * 1024 || id_token.split('.').count() != 3 {
            return Err(failed("Apple did not return a sign-in token"));
        }
        let code = authorization_code.trim().to_owned();
        let token = IdentityToken {
            provider: "apple".into(),
            id_token,
            nonce: attempt.nonce,
            // A code that cannot be traded does not fail the sign-in: the server revokes what it has.
            code: (!code.is_empty() && code.len() <= 1024).then_some(code),
        };
        Ok((attempt.server, token))
    }
}
