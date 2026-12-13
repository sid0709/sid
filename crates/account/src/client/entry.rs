//! Entry points: register, login, recover and resume.

use super::*;

impl Account {
    // ---- entry points ------------------------------------------------------------------------------------

    /// Makes an account and signs this device in. The recovery key in the answer is shown once.
    pub fn register(config: AccountConfig, email: &str, password: &str) -> Result<Registration> {
        check_new_password(password)?;
        let api = Api::new(&config.server, config.transport()?)?;
        let email = normalize_email(email);
        let info = server_info(&api)?;

        let keys = PasswordKeys::derive(password, &email, &info.kdf)?;
        let account_key = AccountKey::generate();
        let recovery = RecoveryKey::generate();
        let device = DeviceKeys::generate();
        let device_id = random_id();
        let proof = device_key_proof(&account_key, &device_id, &device.public_key());

        let request = RegisterRequest {
            email: &email,
            auth_key: keys.auth_key_b64(),
            kdf: &info.kdf,
            wrapped_ak: b64_encode(keys.wrap(&account_key, &email)?),
            recovery: RecoveryBlock {
                auth: recovery.auth_b64(),
                wrapped_ak: b64_encode(recovery.wrap(&account_key, &email)?),
            },
            device: registration(&device_id, &config.device, &device, Some(proof)),
            invite: config.invite.as_deref(),
        };
        let answer: RegisterResponse =
            api.call(Method::Post, "/v1/accounts", None, Some(&request))?;
        let account = Self::from_parts(
            &config,
            api,
            &email,
            &answer.account_id,
            &answer.device_id,
            &info.kdf,
            account_key,
            device,
            &answer.session,
        );
        Ok(Registration {
            account,
            recovery_key: recovery.display(),
        })
    }

    /// Signs this device in with the email and password.
    pub fn login(config: AccountConfig, email: &str, password: &str) -> Result<Self> {
        let api = Api::new(&config.server, config.transport()?)?;
        let email = normalize_email(email);
        let prelogin: PreloginResponse = api.call(
            Method::Post,
            "/v1/accounts/prelogin",
            None,
            Some(&PreloginRequest { email: &email }),
        )?;
        prelogin.kdf.validate()?;
        let keys = PasswordKeys::derive(password, &email, &prelogin.kdf)?;
        let device = DeviceKeys::generate();
        let device_id = random_id();
        let request = LoginRequest {
            email: &email,
            auth_key: keys.auth_key_b64(),
            device: registration(&device_id, &config.device, &device, None),
        };
        let answer: LoginResponse = api.call(Method::Post, "/v1/sessions", None, Some(&request))?;
        if answer.kdf != prelogin.kdf {
            return Err(Error::Protocol(
                "the account's key derivation changed during sign-in; try again".into(),
            ));
        }
        let wrapped = b64_decode(&answer.wrapped_ak)?;
        let account_key = keys.unwrap(&wrapped, &email).map_err(|_| {
            Error::Protocol("the account key does not open with this password".into())
        })?;
        let account = Self::from_parts(
            &config,
            api,
            &email,
            &answer.account_id,
            &answer.device_id,
            &answer.kdf,
            account_key,
            device,
            &answer.session,
        );
        // The proof needs the account key, which only a sign-in's answer gave this device.
        let proof = device_key_proof(
            &account.shared.key,
            &answer.device_id,
            &account.shared.device.public_key(),
        );
        account.authed_empty(
            Method::Patch,
            &format!("/v1/devices/{}", answer.device_id),
            Some(&DevicePatch {
                name: None,
                key_proof: Some(&b64_encode(proof)),
            }),
        )?;
        Ok(account)
    }

    /// Sets a new password with the recovery key and signs this device in. Every other device is signed out.
    pub fn recover(
        config: AccountConfig,
        email: &str,
        recovery_key: &str,
        new_password: &str,
    ) -> Result<Self> {
        check_new_password(new_password)?;
        // A typing mistake is found here, before anything is sent.
        let recovery = RecoveryKey::parse(recovery_key)?;
        let api = Api::new(&config.server, config.transport()?)?;
        let email = normalize_email(email);
        let begun: RecoveryBeginResponse = api.call(
            Method::Post,
            "/v1/recovery/begin",
            None,
            Some(&RecoveryBeginRequest {
                email: &email,
                recovery_auth: recovery.auth_b64(),
            }),
        )?;
        let account_key = recovery
            .unwrap(&b64_decode(&begun.wrapped_ak)?, &email)
            .map_err(|_| Error::Protocol("the recovery wrap does not open with this key".into()))?;
        let info = server_info(&api)?;
        let keys = PasswordKeys::derive(new_password, &email, &info.kdf)?;
        let device = DeviceKeys::generate();
        let device_id = random_id();
        let proof = device_key_proof(&account_key, &device_id, &device.public_key());
        let request = RecoveryCompleteRequest {
            recovery_session: &begun.recovery_session,
            new_auth_key: keys.auth_key_b64(),
            kdf: &info.kdf,
            wrapped_ak: b64_encode(keys.wrap(&account_key, &email)?),
            device: registration(&device_id, &config.device, &device, Some(proof)),
        };
        let answer: LoginResponse =
            api.call(Method::Post, "/v1/recovery/complete", None, Some(&request))?;
        Ok(Self::from_parts(
            &config,
            api,
            &email,
            &answer.account_id,
            &answer.device_id,
            &info.kdf,
            account_key,
            device,
            &answer.session,
        ))
    }

    /// Picks a stored session up again (after a restart).
    pub fn resume(config: AccountConfig, state: SessionState) -> Result<Self> {
        let api = Api::new(&state.server, config.transport()?)?;
        let key = AccountKey::from_bytes(b64_decode_fixed::<32>(&state.account_key)?);
        let device = DeviceKeys::from_secret_bytes(b64_decode_fixed::<32>(&state.device_secret)?);
        Ok(Self {
            shared: Arc::new(Shared {
                api,
                key,
                device,
                state: Mutex::new(Some(state)),
                refresh_lock: Mutex::new(()),
                listener: config.on_state.clone(),
                clock: config.clock(),
                seen_tabs: Mutex::new(VecDeque::new()),
            }),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn from_parts(
        config: &AccountConfig,
        api: Api,
        email: &str,
        account_id: &str,
        device_id: &str,
        kdf: &KdfParams,
        key: AccountKey,
        device: DeviceKeys,
        session: &SessionTokens,
    ) -> Self {
        let state = SessionState {
            server: api.base().to_owned(),
            email: email.to_owned(),
            account_id: account_id.to_owned(),
            device_id: device_id.to_owned(),
            device_name: config.device.name.clone(),
            platform: config.device.platform.clone(),
            kdf: kdf.clone(),
            account_key: b64_encode(*key.to_bytes()),
            device_secret: b64_encode(*device.secret_bytes()),
            access_token: session.access_token.clone(),
            access_expires_at: session.access_expires_at,
            refresh_token: session.refresh_token.clone(),
            refresh_expires_at: session.refresh_expires_at,
            keys_bound_to_account: false,
        };
        let account = Self {
            shared: Arc::new(Shared {
                api,
                key,
                device,
                state: Mutex::new(Some(state)),
                refresh_lock: Mutex::new(()),
                listener: config.on_state.clone(),
                clock: config.clock(),
                seen_tabs: Mutex::new(VecDeque::new()),
            }),
        };
        account.notify();
        account
    }
}
