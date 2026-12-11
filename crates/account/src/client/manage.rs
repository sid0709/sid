//! The account and its devices.

use super::*;

impl Account {
    // ---- the account -------------------------------------------------------------------------------------

    /// What the server says about the account.
    pub fn info(&self) -> Result<AccountInfo> {
        self.authed(Method::Get, "/v1/account", None::<&()>)
    }

    /// What the server says about itself (no sign-in needed).
    pub fn server_info(&self) -> Result<ServerInfo> {
        self.shared
            .api
            .call(Method::Get, "/v1/info", None, None::<&()>)
    }

    /// Signs this device out: the server forgets the session and the device, and so does this account object.
    /// Local data stays; the host decides what to do with it.
    pub fn logout(&self) -> Result<()> {
        let outcome = self.authed_empty(Method::Delete, "/v1/sessions", None::<&()>);
        match outcome {
            Ok(()) | Err(Error::SignedOut) => {
                self.end_session();
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// Signs every other device out.
    pub fn sign_out_other_devices(&self) -> Result<usize> {
        let answer: Value = self.authed(Method::Post, "/v1/sessions/revoke-others", None::<&()>)?;
        Ok(answer["removed"].as_u64().unwrap_or(0) as usize)
    }

    /// Signs every device out, this one last.
    pub fn sign_out_everywhere(&self) -> Result<()> {
        self.sign_out_other_devices()?;
        self.logout()
    }

    /// The master key of `password` for this account, to answer a re-authentication.
    fn auth_key_of(&self, password: &str) -> Result<String> {
        let (email, kdf) = self.with_state(|state| (state.email.clone(), state.kdf.clone()))?;
        kdf.validate()?;
        Ok(PasswordKeys::derive(password, &email, &kdf)?.auth_key_b64())
    }

    /// Changes the password. The data is not re-encrypted: only the wrap of the account key changes. Every other
    /// device is signed out.
    pub fn change_password(&self, old_password: &str, new_password: &str) -> Result<()> {
        check_new_password(new_password)?;
        let auth_key = self.auth_key_of(old_password)?;
        let email = self.with_state(|state| state.email.clone())?;
        let info = server_info(&self.shared.api)?;
        let keys = PasswordKeys::derive(new_password, &email, &info.kdf)?;
        let request = ChangePasswordRequest {
            auth_key,
            new_auth_key: keys.auth_key_b64(),
            kdf: &info.kdf,
            wrapped_ak: b64_encode(keys.wrap(&self.shared.key, &email)?),
        };
        self.authed_empty(Method::Post, "/v1/account/password", Some(&request))?;
        if let Some(state) = lock(&self.shared.state).as_mut() {
            state.kdf = info.kdf;
        }
        self.notify();
        Ok(())
    }

    /// Makes a new recovery key (the old one stops working) and returns it for the person to write down.
    pub fn rotate_recovery_key(&self, password: &str) -> Result<String> {
        let auth_key = self.auth_key_of(password)?;
        let email = self.with_state(|state| state.email.clone())?;
        let recovery = RecoveryKey::generate();
        let request = RotateRecoveryRequest {
            auth_key,
            recovery: RecoveryBlock {
                auth: recovery.auth_b64(),
                wrapped_ak: b64_encode(recovery.wrap(&self.shared.key, &email)?),
            },
        };
        self.authed_empty(Method::Post, "/v1/account/recovery-key", Some(&request))?;
        Ok(recovery.display())
    }

    /// Deletes the account and everything the server holds for it. Local data stays.
    pub fn delete_account(&self, password: &str) -> Result<()> {
        let request = ReauthRequest {
            auth_key: self.auth_key_of(password)?,
        };
        self.authed_empty(Method::Post, "/v1/account/delete", Some(&request))?;
        self.end_session();
        Ok(())
    }

    /// Everything the server holds, as the JSON document of protocol 4.6 (ciphertext and wrapped keys).
    pub fn export_server_data(&self, password: &str) -> Result<Value> {
        let request = ReauthRequest {
            auth_key: self.auth_key_of(password)?,
        };
        self.authed(Method::Post, "/v1/account/export", Some(&request))
    }

    /// Erases everything synced from the server ("reset sync"). Other devices notice at their next sync and upload
    /// their own copies again; nothing is deleted on this device or on theirs.
    pub fn reset_sync_data(&self) -> Result<()> {
        self.authed_empty(Method::Delete, "/v1/sync", None::<&()>)
    }

    /// Asks the server to send the verification mail again.
    pub fn resend_verification(&self) -> Result<()> {
        self.authed_empty(Method::Post, "/v1/account/verification", None::<&()>)
    }

    // ---- devices -----------------------------------------------------------------------------------------

    /// The account's devices.
    pub fn devices(&self) -> Result<Vec<DeviceEntry>> {
        let list: DeviceList = self.authed(Method::Get, "/v1/devices", None::<&()>)?;
        list.devices
            .into_iter()
            .map(|device| {
                let public_key = b64_decode_fixed::<32>(&device.public_key)?;
                let verified = device
                    .key_proof
                    .as_deref()
                    .and_then(|proof| b64_decode(proof).ok())
                    .is_some_and(|proof| {
                        key_proof_matches(&self.shared.key, &device.id, &public_key, &proof)
                    });
                Ok(DeviceEntry {
                    id: device.id,
                    name: device.name,
                    platform: device.platform,
                    public_key,
                    created_at: device.created_at,
                    last_seen_at: device.last_seen_at,
                    current: device.current,
                    verified,
                })
            })
            .collect()
    }

    pub fn rename_device(&self, device_id: &str, name: &str) -> Result<()> {
        self.authed_empty(
            Method::Patch,
            &format!("/v1/devices/{device_id}"),
            Some(&DevicePatch {
                name: Some(name),
                key_proof: None,
            }),
        )
    }

    /// Removes a device: it is signed out at once and its open tabs disappear from the other devices.
    pub fn remove_device(&self, device_id: &str) -> Result<()> {
        self.authed_empty(
            Method::Delete,
            &format!("/v1/devices/{device_id}"),
            None::<&()>,
        )
    }

    /// Hands the server this device's push token (APNs or FCM), so that send-tab can wake it.
    pub fn set_push_token(&self, provider: &str, token: &str) -> Result<()> {
        let device_id = self.device_id()?;
        self.authed_empty(
            Method::Put,
            &format!("/v1/devices/{device_id}/push"),
            Some(&serde_json::json!({ "provider": provider, "token": token })),
        )
    }

    /// Takes this device's push token back from the server: send-tab no longer wakes it (the person turned notifications
    /// off). Its sent tabs still arrive at the next sync.
    pub fn clear_push_token(&self) -> Result<()> {
        let device_id = self.device_id()?;
        self.authed_empty(
            Method::Delete,
            &format!("/v1/devices/{device_id}/push"),
            None::<&()>,
        )
    }

    /// A token for another service of the same account (aliases, relay), with only the scopes that service needs.
    pub fn scoped_access_token(&self, scopes: &[&str]) -> Result<SessionTokensView> {
        // Asking with the refresh token rotates it, so it goes through the normal path and the new pair is kept.
        let _only_one_refresh = lock(&self.shared.refresh_lock);
        let refresh = self.with_state(|state| state.refresh_token.clone())?;
        let scopes: Vec<String> = scopes.iter().map(|scope| (*scope).to_owned()).collect();
        let request = RefreshRequest {
            refresh_token: &refresh,
            scopes: Some(&scopes),
        };
        let answer: RefreshResponse = self
            .shared
            .api
            .call(Method::Post, "/v1/sessions/refresh", None, Some(&request))
            .inspect_err(|error| {
                if matches!(error, Error::Api { code, .. } if code == "invalid_refresh") {
                    self.end_session();
                }
            })?;
        // The refresh token rotated: keep the new one (the narrow access token is handed out, not stored).
        if let Some(state) = lock(&self.shared.state).as_mut() {
            state.refresh_token = answer.session.refresh_token.clone();
            state.refresh_expires_at = answer.session.refresh_expires_at;
        }
        self.notify();
        Ok(SessionTokensView {
            access_token: answer.session.access_token,
            expires_at: answer.session.access_expires_at,
        })
    }
}
