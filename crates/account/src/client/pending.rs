//! [`PendingDevice`]: a device signed in with an identity provider that does not hold the account key yet
//! (`sid-server/docs/federated-sign-in.md` 4.3 to 4.5). Its session may manage the account and get the key, nothing
//! more; once it has the key it becomes an [`Account`].

use zeroize::Zeroizing;

use super::*;
use crate::{
    crypto::{
        CodeInput, JoinNonce, ak_check, ak_check_matches, join_commitment, match_code, open_grant,
    },
    protocol::{
        FirstKeysRequest, JoinAskRequest, JoinAskResponse, JoinWire, KeyCopyResponse,
        RecoveryEnrollRequest, RecoveryEnrollResponse, ResetKeysRequest, RevealRequest,
    },
};

/// What the server said when the device signed in.
pub(super) struct Welcome {
    pub account_id: String,
    pub device_id: String,
    pub email: Option<String>,
    pub keys: bool,
    pub password: bool,
    pub recovery: bool,
    pub ak_check: Option<Vec<u8>>,
    pub key_copy: bool,
    pub session: SessionTokens,
}

/// Every call borrows: a host may wait on a join request on one thread while the person picks another way on another.
/// Once one of them gave an [`Account`], the pending device is done with and dropped.
pub struct PendingDevice {
    config: AccountConfig,
    api: Api,
    device: DeviceKeys,
    welcome: Welcome,
    session: Mutex<SessionTokens>,
}

/// A request for the account key, as the asking device keeps it.
pub struct JoinRequest {
    pub id: String,
    pub expires_at: u64,
    nonce: JoinNonce,
    stage: u8,
    code: Option<String>,
    approver_key: Option<[u8; 32]>,
    sealed: Option<Vec<u8>>,
}

impl JoinRequest {
    /// The six digits to show once an approver has opened the request.
    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }
}

/// How a request stands after a wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinProgress {
    /// Nobody has opened it yet, or the codes are on screen and the person has not answered.
    Waiting,
    /// An approver opened it: show these digits, which the approver shows too.
    Code(String),
    /// The approver granted the key: call [`PendingDevice::finish_join`].
    Granted,
    Denied,
    Expired,
}

impl PendingDevice {
    pub(super) fn new(
        config: AccountConfig,
        api: Api,
        device: DeviceKeys,
        welcome: Welcome,
    ) -> Self {
        let session = Mutex::new(welcome.session.clone());
        Self {
            config,
            api,
            device,
            welcome,
            session,
        }
    }

    pub fn account_id(&self) -> &str {
        &self.welcome.account_id
    }

    pub fn device_id(&self) -> &str {
        &self.welcome.device_id
    }

    pub fn email(&self) -> Option<&str> {
        self.welcome.email.as_deref()
    }

    /// Whether some device made the account's keys; when not (an account made on the website), this one may.
    pub fn account_has_keys(&self) -> bool {
        self.welcome.keys
    }

    pub fn account_has_password(&self) -> bool {
        self.welcome.password
    }

    pub fn account_has_key_copy(&self) -> bool {
        self.welcome.key_copy
    }

    pub fn account_has_recovery_key(&self) -> bool {
        self.welcome.recovery
    }

    fn now(&self) -> u64 {
        (self.config.clock())()
    }

    /// A usable access token, refreshed when it is about to run out (or `force`, to pick up new scopes).
    fn token(&self, force: bool) -> Result<String> {
        let mut session = lock(&self.session);
        if !force && self.now() + 30 < session.access_expires_at {
            return Ok(session.access_token.clone());
        }
        let request = RefreshRequest {
            refresh_token: &session.refresh_token,
            scopes: None,
        };
        let answer: RefreshResponse =
            match self
                .api
                .call(Method::Post, "/v1/sessions/refresh", None, Some(&request))
            {
                Err(Error::Api { ref code, .. }) if code == "invalid_refresh" => {
                    return Err(Error::SignedOut);
                }
                other => other?,
            };
        *session = answer.session;
        Ok(session.access_token.clone())
    }

    fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<T> {
        let token = self.token(false)?;
        self.api.call(method, path, Some(&token), body)
    }

    fn call_empty(&self, method: Method, path: &str, body: Option<&impl Serialize>) -> Result<()> {
        let token = self.token(false)?;
        self.api.send(method, path, Some(&token), body).map(|_| ())
    }

    /// The keys a device makes for the account: wraps that name the account id.
    fn new_keys(&self, key: &AccountKey) -> Result<(RecoveryKey, FirstKeysRequest)> {
        let recovery = RecoveryKey::generate();
        let account_id = self.account_id();
        let request = FirstKeysRequest {
            recovery: RecoveryBlock {
                auth: recovery.auth_b64(),
                wrapped_ak: b64_encode(recovery.wrap_for_account(key, account_id)?),
            },
            ak_check: b64_encode(ak_check(key, account_id)),
            key_proof: b64_encode(device_key_proof(
                key,
                self.device_id(),
                &self.device.public_key(),
            )),
        };
        Ok((recovery, request))
    }

    /// The account, once this device holds its key: the session is refreshed for the scopes of a device with the key.
    fn account_with(&self, key: AccountKey, bound_to_account: bool) -> Result<Account> {
        self.token(true)?;
        let info = server_info(&self.api)?;
        let session = lock(&self.session).clone();
        let account = Account::from_parts(
            &self.config,
            self.api.clone(),
            self.welcome.email.as_deref().unwrap_or(""),
            &self.welcome.account_id,
            &self.welcome.device_id,
            &info.kdf,
            key,
            DeviceKeys::from_secret_bytes(*self.device.secret_bytes()),
            &session,
        );
        if bound_to_account {
            account.mark_keys_bound_to_account();
        }
        Ok(account)
    }

    /// Makes the keys of an account made on the website, which has none yet. The recovery key in the answer is shown
    /// once.
    pub fn make_keys(&self) -> Result<Registration> {
        if self.welcome.keys {
            return Err(Error::Invalid("the account has its keys already"));
        }
        let key = AccountKey::generate();
        let (recovery, request) = self.new_keys(&key)?;
        self.call_empty(Method::Post, "/v1/account/keys", Some(&request))?;
        Ok(Registration {
            account: self.account_with(key, true)?,
            recovery_key: recovery.display(),
        })
    }

    /// Asks the account's other devices for the key.
    pub fn request_join(&self) -> Result<JoinRequest> {
        let nonce = JoinNonce::generate();
        let commitment = join_commitment(&self.device.public_key(), nonce.as_bytes());
        let answer: JoinAskResponse = self.call(
            Method::Post,
            "/v1/join",
            Some(&JoinAskRequest {
                commitment: b64_encode(commitment),
            }),
        )?;
        Ok(JoinRequest {
            id: answer.id,
            expires_at: answer.expires_at,
            nonce,
            stage: 0,
            code: None,
            approver_key: None,
            sealed: None,
        })
    }

    /// Waits up to `wait_secs` (at most 30) for the request to move on. When an approver has opened it, this device
    /// reveals its nonce and the code to show comes back.
    pub fn wait_for_join(&self, request: &mut JoinRequest, wait_secs: u64) -> Result<JoinProgress> {
        let path = format!(
            "/v1/join/{}?wait={}&after={}",
            request.id,
            wait_secs.min(30),
            request.stage
        );
        let wire: JoinWire = self.call(Method::Get, &path, None::<&()>)?;
        request.stage = wire.stage;
        match wire.state.as_str() {
            "granted" => {
                request.sealed = wire.sealed.as_deref().map(b64_decode).transpose()?;
                return Ok(JoinProgress::Granted);
            }
            "denied" => return Ok(JoinProgress::Denied),
            "expired" => return Ok(JoinProgress::Expired),
            _ => {}
        }
        if request.code.is_some() {
            return Ok(JoinProgress::Waiting);
        }
        let (Some(key), Some(nonce)) = (&wire.approver_key, &wire.approver_nonce) else {
            return Ok(JoinProgress::Waiting);
        };
        let approver_key = b64_decode_fixed::<32>(key)?;
        let approver_nonce = b64_decode_fixed::<32>(nonce)?;
        self.call_empty(
            Method::Post,
            &format!("/v1/join/{}/reveal", request.id),
            Some(&RevealRequest {
                nonce: b64_encode(request.nonce.as_bytes()),
            }),
        )?;
        let code = match_code(&CodeInput {
            account_id: self.account_id(),
            request_id: &request.id,
            requester_key: &self.device.public_key(),
            approver_key: &approver_key,
            requester_nonce: request.nonce.as_bytes(),
            approver_nonce: &approver_nonce,
        });
        request.code = Some(code.clone());
        request.approver_key = Some(approver_key);
        Ok(JoinProgress::Code(code))
    }

    /// Opens the grant of a request this device showed a code for, and becomes the account.
    pub fn finish_join(&self, request: &JoinRequest) -> Result<Account> {
        // A grant counts only from the approver whose key the shown code covered.
        let (Some(_), Some(approver_key), Some(sealed)) =
            (&request.code, &request.approver_key, &request.sealed)
        else {
            return Err(Error::Invalid(
                "the request was not granted after showing its code",
            ));
        };
        let key = open_grant(
            &self.device,
            self.device_id(),
            &request.id,
            approver_key,
            sealed,
        )?;
        if let Some(check) = &self.welcome.ak_check
            && !ak_check_matches(&key, self.account_id(), check)
        {
            return Err(Error::Protocol(
                "the granted key is not the account's".into(),
            ));
        }
        let bound = self.welcome.ak_check.is_some();
        self.account_with(key, bound)
    }

    /// Takes a request back (by its id, so that a host whose waiting thread holds the request can still withdraw it).
    pub fn withdraw_join(&self, request_id: &str) -> Result<()> {
        self.call_empty(
            Method::Post,
            &format!("/v1/join/{request_id}/deny"),
            None::<&()>,
        )
    }

    /// Takes the copy of the account key the server keeps (end-to-end encryption off): the sign-in was all the
    /// person had to do. [`Self::account_has_key_copy`] says whether there is one.
    pub fn unlock_with_key_copy(&self) -> Result<Account> {
        let answer: KeyCopyResponse = self.call(
            Method::Post,
            "/v1/account/key-copy/take",
            None::<&()>,
        )?;
        let text = Zeroizing::new(answer.key);
        let key = AccountKey::from_bytes(b64_decode_fixed(&text)?);
        if !ak_check_matches(&key, self.account_id(), &b64_decode(&answer.ak_check)?) {
            return Err(Error::Protocol("the kept key is not the account's".into()));
        }
        self.set_own_proof(&key)?;
        self.account_with(key, true)
    }

    /// Unlocks the account key with the recovery key. No other device is signed out.
    pub fn unlock_with_recovery_key(&self, recovery_key: &str) -> Result<Account> {
        let recovery = RecoveryKey::parse(recovery_key)?;
        let answer: RecoveryEnrollResponse = self.call(
            Method::Post,
            "/v1/recovery/enroll",
            Some(&RecoveryEnrollRequest {
                recovery_auth: recovery.auth_b64(),
            }),
        )?;
        let wrapped = b64_decode(&answer.wrapped_ak)?;
        let check = answer.ak_check.as_deref().map(b64_decode).transpose()?;
        let key = match &check {
            Some(_) => recovery.unwrap_for_account(&wrapped, self.account_id()),
            None => recovery.unwrap(&wrapped, answer.email.as_deref().unwrap_or("")),
        }
        .map_err(|_| Error::Protocol("the recovery wrap does not open with this key".into()))?;
        if let Some(check) = &check
            && !ak_check_matches(&key, self.account_id(), check)
        {
            return Err(Error::Protocol(
                "the recovered key is not the account's".into(),
            ));
        }
        self.set_own_proof(&key)?;
        self.account_with(key, check.is_some())
    }

    /// Unlocks the account key with the account's password (an account that has one).
    pub fn unlock_with_password(&self, password: &str) -> Result<Account> {
        let email = self
            .welcome
            .email
            .clone()
            .ok_or(Error::Invalid("the account has no address to sign in with"))?;
        let prelogin: PreloginResponse = self.api.call(
            Method::Post,
            "/v1/accounts/prelogin",
            None,
            Some(&PreloginRequest { email: &email }),
        )?;
        prelogin.kdf.validate()?;
        let keys = PasswordKeys::derive(password, &email, &prelogin.kdf)?;
        // The same device id and key: the server recognizes this device and lets the password enroll it.
        let request = LoginRequest {
            email: &email,
            auth_key: keys.auth_key_b64(),
            device: registration(self.device_id(), &self.config.device, &self.device, None),
        };
        let answer: LoginResponse =
            self.api
                .call(Method::Post, "/v1/sessions", None, Some(&request))?;
        if answer.device_id != self.welcome.device_id
            || answer.account_id != self.welcome.account_id
        {
            return Err(Error::Protocol(
                "the password belongs to another account".into(),
            ));
        }
        let key = keys
            .unwrap(&b64_decode(&answer.wrapped_ak)?, &email)
            .map_err(|_| {
                Error::Protocol("the account key does not open with this password".into())
            })?;
        *lock(&self.session) = answer.session;
        self.set_own_proof(&key)?;
        self.account_with(key, false)
    }

    /// Starts over when every device and the recovery key are lost: new keys, and everything synced is erased. Needs a
    /// fresh sign-in at the provider. The recovery key in the answer is shown once.
    pub fn start_over(&self, token: &IdentityToken) -> Result<Registration> {
        let key = AccountKey::generate();
        let (recovery, keys) = self.new_keys(&key)?;
        let request = ResetKeysRequest {
            identity: token.wire(),
            recovery: keys.recovery,
            ak_check: keys.ak_check,
            key_proof: keys.key_proof,
        };
        self.call_empty(Method::Post, "/v1/account/reset-keys", Some(&request))?;
        Ok(Registration {
            account: self.account_with(key, true)?,
            recovery_key: recovery.display(),
        })
    }

    /// Signs this device out without the key.
    pub fn sign_out(&self) -> Result<()> {
        match self.call_empty(Method::Delete, "/v1/sessions", None::<&()>) {
            Ok(()) | Err(Error::SignedOut) => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn set_own_proof(&self, key: &AccountKey) -> Result<()> {
        let proof = device_key_proof(key, self.device_id(), &self.device.public_key());
        self.call_empty(
            Method::Patch,
            &format!("/v1/devices/{}", self.device_id()),
            Some(&DevicePatch {
                name: None,
                key_proof: Some(&b64_encode(proof)),
            }),
        )
    }
}
