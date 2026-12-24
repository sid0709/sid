//! Signing in with an identity provider (`sid-server/docs/federated-sign-in.md` 4.1, 4.2). The host gets an ID token
//! from the provider for a nonce of the server (`Account::provider_nonce`); the library does the rest. A device that
//! signs in this way does not hold the account key: it is a [`PendingDevice`] until another device grants the key,
//! the recovery key unlocks it, or (an account made on the website) it makes the keys itself.

use std::fmt;

use super::*;
use crate::{
    crypto::ak_check,
    protocol::{
        IdentityProofWire, NonceResponse, ProviderRegisterRequest, ProviderRegisterResponse,
        ProviderSignInRequest, ProviderSignInResponse, TicketWire,
    },
};

pub use super::pending::PendingDevice;

/// A sign-in at an identity provider: the provider's name (`google`, `apple`), the ID token it issued, and the nonce of
/// the server the token carries. Sign in with Apple adds its authorization code, which the server trades for the token
/// it must revoke when the account goes (`sid-server/docs/federated-sign-in.md` 4.9).
#[derive(Clone)]
pub struct IdentityToken {
    pub provider: String,
    pub id_token: String,
    pub nonce: String,
    pub code: Option<String>,
}

impl IdentityToken {
    pub(crate) fn wire(&self) -> IdentityProofWire<'_> {
        IdentityProofWire {
            provider: &self.provider,
            id_token: &self.id_token,
            nonce: &self.nonce,
            code: self.code.as_deref(),
        }
    }
}

impl fmt::Debug for IdentityToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentityToken")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

/// What a provider sign-in led to.
pub enum ProviderSignIn {
    /// The identity has no account yet. Ask the person, then [`Signup::create`].
    NoAccount(Box<Signup>),
    /// This device is signed in to the account without its key.
    Pending(Box<PendingDevice>),
}

/// A sign-up the server offered for an identity with no account: ten minutes to take it.
pub struct Signup {
    config: AccountConfig,
    api: Api,
    ticket: String,
    email: Option<String>,
}

impl Signup {
    /// The address the provider gave, when it verified one.
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    /// Makes the account with keys made on this device and signs it in. The recovery key in the answer is shown once.
    /// The invite is the configuration's.
    pub fn create(&self) -> Result<Registration> {
        self.create_with_invite(self.config.invite.as_deref())
    }

    /// The same with the invite code of a server that is closed to the public. A refused invite leaves the sign-up
    /// usable for another try: the server checks the invite before it spends the ticket (ten minutes).
    pub fn create_with_invite(&self, invite: Option<&str>) -> Result<Registration> {
        let info = server_info(&self.api)?;
        let account_key = AccountKey::generate();
        let recovery = RecoveryKey::generate();
        let device = DeviceKeys::generate();
        let (account_id, device_id) = (random_id(), random_id());
        let proof = device_key_proof(&account_key, &device_id, &device.public_key());
        let request = ProviderRegisterRequest {
            identity: TicketWire {
                ticket: &self.ticket,
            },
            account_id: &account_id,
            recovery: RecoveryBlock {
                auth: recovery.auth_b64(),
                wrapped_ak: b64_encode(recovery.wrap_for_account(&account_key, &account_id)?),
            },
            ak_check: b64_encode(ak_check(&account_key, &account_id)),
            device: registration(&device_id, &self.config.device, &device, Some(proof)),
            invite: invite.map(str::trim).filter(|code| !code.is_empty()),
        };
        let answer: ProviderRegisterResponse =
            self.api
                .call(Method::Post, "/v1/accounts", None, Some(&request))?;
        if answer.account_id != account_id || !answer.enrolled {
            return Err(Error::Protocol(
                "the server made another account than asked".into(),
            ));
        }
        let account = Account::from_parts(
            &self.config,
            self.api.clone(),
            self.email.as_deref().unwrap_or(""),
            &answer.account_id,
            &answer.device_id,
            &info.kdf,
            account_key,
            device,
            &answer.session,
        );
        account.mark_keys_bound_to_account();
        Ok(Registration {
            account,
            recovery_key: recovery.display(),
        })
    }
}

impl Account {
    /// A nonce of the server for the next provider sign-in: hand it to the provider, which puts it in the ID token.
    pub fn provider_nonce(config: &AccountConfig) -> Result<String> {
        let api = Api::new(&config.server, config.transport()?)?;
        let answer: NonceResponse = api.call(Method::Post, "/v1/auth/nonce", None, None::<&()>)?;
        Ok(answer.nonce)
    }

    /// Signs this device in with a provider's ID token.
    pub fn sign_in_with_provider(
        config: AccountConfig,
        token: &IdentityToken,
    ) -> Result<ProviderSignIn> {
        let api = Api::new(&config.server, config.transport()?)?;
        let device = DeviceKeys::generate();
        let device_id = random_id();
        let request = ProviderSignInRequest {
            identity: token.wire(),
            device: registration(&device_id, &config.device, &device, None),
        };
        let answer: ProviderSignInResponse =
            api.call(Method::Post, "/v1/auth/provider", None, Some(&request))?;
        let unexpected = || Error::Protocol("the provider sign-in's answer is incomplete".into());
        match answer.status.as_str() {
            "none" => Ok(ProviderSignIn::NoAccount(Box::new(Signup {
                config,
                api,
                ticket: answer.signup.ok_or_else(unexpected)?,
                email: answer.email,
            }))),
            "account" => {
                let pending = PendingDevice::new(
                    config,
                    api,
                    device,
                    super::pending::Welcome {
                        account_id: answer.account_id.ok_or_else(unexpected)?,
                        device_id: answer.device_id.ok_or_else(unexpected)?,
                        email: answer.email,
                        keys: answer.keys,
                        password: answer.password,
                        recovery: answer.recovery,
                        key_copy: answer.key_copy,
                        ak_check: answer
                            .ak_check
                            .map(|check| b64_decode(&check))
                            .transpose()?,
                        session: answer.session.ok_or_else(unexpected)?,
                    },
                );
                if pending.device_id() != device_id {
                    return Err(Error::Protocol("the server named another device".into()));
                }
                Ok(ProviderSignIn::Pending(Box::new(pending)))
            }
            _ => Err(unexpected()),
        }
    }

    /// Notes that the account's key wraps name the account id (a provider account), and stores the state again.
    pub(super) fn mark_keys_bound_to_account(&self) {
        if let Some(state) = lock(&self.shared.state).as_mut() {
            state.keys_bound_to_account = true;
        }
        self.notify();
    }
}
