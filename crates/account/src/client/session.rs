//! The session state and the authenticated calls.

use super::*;

impl Account {
    // ---- state -------------------------------------------------------------------------------------------

    /// The state to store, or `None` once signed out.
    pub fn session_state(&self) -> Option<SessionState> {
        lock(&self.shared.state).clone()
    }

    pub fn is_signed_in(&self) -> bool {
        lock(&self.shared.state).is_some()
    }

    pub fn email(&self) -> Option<String> {
        lock(&self.shared.state)
            .as_ref()
            .map(|state| state.email.clone())
    }

    pub fn account_id(&self) -> Result<String> {
        self.with_state(|state| state.account_id.clone())
    }

    pub fn device_id(&self) -> Result<String> {
        self.with_state(|state| state.device_id.clone())
    }

    /// Makes record ids for the store: keyed for items with a natural key, random otherwise.
    pub fn record_ids(&self) -> RecordIds {
        RecordIds::new(self.shared.key.clone())
    }

    pub(crate) fn key(&self) -> &AccountKey {
        &self.shared.key
    }

    pub(crate) fn device_keys(&self) -> &DeviceKeys {
        &self.shared.device
    }

    pub(crate) fn now(&self) -> u64 {
        (self.shared.clock)()
    }

    pub(crate) fn with_state<T>(&self, read: impl FnOnce(&SessionState) -> T) -> Result<T> {
        lock(&self.shared.state)
            .as_ref()
            .map(read)
            .ok_or(Error::SignedOut)
    }

    pub(super) fn notify(&self) {
        if let Some(listener) = &self.shared.listener {
            let snapshot = lock(&self.shared.state).clone();
            listener(snapshot.as_ref());
        }
    }

    pub(super) fn end_session(&self) {
        *lock(&self.shared.state) = None;
        self.notify();
    }

    // ---- authenticated calls -----------------------------------------------------------------------------

    /// A usable access token, refreshing first when it is about to expire (or `force`).
    pub(crate) fn access_token(&self, force: bool) -> Result<String> {
        let _only_one_refresh = lock(&self.shared.refresh_lock);
        let (token, expires_at, refresh) = self.with_state(|state| {
            (
                state.access_token.clone(),
                state.access_expires_at,
                state.refresh_token.clone(),
            )
        })?;
        if !force && self.now() + 30 < expires_at {
            return Ok(token);
        }
        let mut last = None;
        for attempt in 0..3u64 {
            let request = RefreshRequest {
                refresh_token: &refresh,
                scopes: None,
            };
            match self.shared.api.call::<RefreshResponse>(
                Method::Post,
                "/v1/sessions/refresh",
                None,
                Some(&request),
            ) {
                Ok(answer) => {
                    let session = answer.session;
                    let token = session.access_token.clone();
                    if let Some(state) = lock(&self.shared.state).as_mut() {
                        state.access_token = session.access_token;
                        state.access_expires_at = session.access_expires_at;
                        state.refresh_token = session.refresh_token;
                        state.refresh_expires_at = session.refresh_expires_at;
                    }
                    self.notify();
                    return Ok(token);
                }
                Err(Error::Api { ref code, .. }) if code == "invalid_refresh" => {
                    self.end_session();
                    return Err(Error::SignedOut);
                }
                // The answer may have been lost; the server lets the same token try again for a few seconds.
                Err(error) if error.is_transient() && attempt < 2 => {
                    std::thread::sleep(Duration::from_millis(500 * (attempt + 1)));
                    last = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(last.unwrap_or(Error::Network("refresh failed".into())))
    }

    fn authed_raw(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<HttpResponse> {
        let mut forced = false;
        loop {
            let token = self.access_token(forced)?;
            match self.shared.api.send(method, path, Some(&token), body) {
                Err(Error::Api {
                    status: 401,
                    ref code,
                    ..
                }) if code == "unauthorized" => {
                    if forced {
                        // A fresh token was refused as well: the device is gone.
                        self.end_session();
                        return Err(Error::SignedOut);
                    }
                    forced = true;
                }
                other => return other,
            }
        }
    }

    pub(crate) fn authed<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<T> {
        let response = self.authed_raw(method, path, body)?;
        serde_json::from_slice(&response.body)
            .map_err(|_| Error::Protocol("the answer is not what the protocol says".into()))
    }

    pub(crate) fn authed_empty(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<()> {
        self.authed_raw(method, path, body).map(|_| ())
    }

    pub(crate) fn api(&self) -> &Api {
        &self.shared.api
    }
}
