//! The account and its devices.

use zeroize::Zeroizing;

use super::*;
use crate::{crypto::ak_check, protocol::KeyCopyRequest};

impl Account {
    // ---- the account -------------------------------------------------------------------------------------

    /// What the server says about the account.
    pub fn info(&self) -> Result<AccountInfo> {
        self.authed(Method::Get, "/v1/account", None::<&()>)
    }

    /// Has the server keep a copy of the account key, so that the account's new devices need only the sign-in
    /// (end-to-end encryption off). Only the person's own choice may lead here.
    pub fn store_key_copy(&self) -> Result<()> {
        let account_id = self.account_id()?;
        let key = Zeroizing::new(b64_encode(self.shared.key.to_bytes().as_slice()));
        self.authed_empty(
            Method::Put,
            "/v1/account/key-copy",
            Some(&KeyCopyRequest {
                key: &key,
                ak_check: b64_encode(ak_check(&self.shared.key, &account_id)),
            }),
        )
    }

    /// Takes the copy away: end-to-end encryption on. New devices then need one that holds the key, or the
    /// recovery key.
    pub fn delete_key_copy(&self) -> Result<()> {
        self.authed_empty(Method::Delete, "/v1/account/key-copy", None::<&()>)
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

    /// What proves the person again: the password's key, or the sign-in at a provider the account is linked to.
    fn proof<'a>(&self, reauth: Reauth<'a>) -> Result<ProofRequest<'a>> {
        Ok(match reauth {
            Reauth::Password(password) => ProofRequest {
                auth_key: Some(self.auth_key_of(password)?),
                identity: None,
            },
            Reauth::Identity(token) => ProofRequest {
                auth_key: None,
                identity: Some(token.wire()),
            },
        })
    }

    /// Makes a new recovery key (the old one stops working) and returns it for the person to write down.
    pub fn rotate_recovery_key(&self, password: &str) -> Result<String> {
        self.rotate_recovery_key_with(Reauth::Password(password))
    }

    pub fn rotate_recovery_key_with(&self, reauth: Reauth<'_>) -> Result<String> {
        let (email, account_id, bound) = self.with_state(|state| {
            (
                state.email.clone(),
                state.account_id.clone(),
                state.keys_bound_to_account,
            )
        })?;
        let recovery = RecoveryKey::generate();
        let wrapped = if bound {
            recovery.wrap_for_account(&self.shared.key, &account_id)?
        } else {
            recovery.wrap(&self.shared.key, &email)?
        };
        let request = RotateRecoveryProofRequest {
            proof: self.proof(reauth)?,
            recovery: RecoveryBlock {
                auth: recovery.auth_b64(),
                wrapped_ak: b64_encode(wrapped),
            },
        };
        self.authed_empty(Method::Post, "/v1/account/recovery-key", Some(&request))?;
        Ok(recovery.display())
    }

    /// Deletes the account and everything the server holds for it. Local data stays.
    pub fn delete_account(&self, password: &str) -> Result<()> {
        self.delete_account_with(Reauth::Password(password))
    }

    pub fn delete_account_with(&self, reauth: Reauth<'_>) -> Result<()> {
        let request = self.proof(reauth)?;
        self.authed_empty(Method::Post, "/v1/account/delete", Some(&request))?;
        self.end_session();
        Ok(())
    }

    /// A deletion of the account that waits (asked for on the website with a Google sign-in alone), if any.
    pub fn deletion(&self) -> Result<Option<DeletionStatus>> {
        let status: DeletionStatus =
            self.authed(Method::Get, "/v1/account/deletion", None::<&()>)?;
        Ok((status.status != "none").then_some(status))
    }

    /// Says yes to a waiting deletion: the account and everything the server holds for it go now. Local data stays.
    pub fn confirm_deletion(&self) -> Result<()> {
        self.authed_empty(Method::Post, "/v1/account/deletion/confirm", None::<&()>)?;
        self.end_session();
        Ok(())
    }

    /// Keeps the account: the waiting deletion is cancelled.
    pub fn cancel_deletion(&self) -> Result<()> {
        self.authed_empty(Method::Post, "/v1/account/deletion/cancel", None::<&()>)
    }

    /// Everything the server holds, as the JSON document of protocol 4.6 (ciphertext and wrapped keys).
    pub fn export_server_data(&self, password: &str) -> Result<Value> {
        self.export_server_data_with(Reauth::Password(password))
    }

    pub fn export_server_data_with(&self, reauth: Reauth<'_>) -> Result<Value> {
        let request = self.proof(reauth)?;
        self.authed(Method::Post, "/v1/account/export", Some(&request))
    }

    /// Links another identity provider to the account, with a fresh sign-in there.
    pub fn link_identity(&self, token: &IdentityToken) -> Result<IdentityEntry> {
        self.authed(Method::Post, "/v1/account/identities", Some(&token.wire()))
    }

    /// Unlinks an identity. The server refuses to take the last way to sign in.
    pub fn unlink_identity(&self, identity_id: &str) -> Result<()> {
        self.authed_empty(
            Method::Delete,
            &format!("/v1/account/identities/{identity_id}"),
            None::<&()>,
        )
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
