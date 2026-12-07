use std::path::PathBuf;

use account::{Error, SessionState};
use zeroize::{Zeroize as _, Zeroizing};

pub(super) trait Credentials: Send + Sync {
    fn load(&self) -> Result<Option<SessionState>, Error>;
    fn keep(&self, session: Option<&SessionState>) -> Result<(), Error>;
}

pub(super) struct System(pub(super) PathBuf);

impl Credentials for System {
    fn load(&self) -> Result<Option<SessionState>, Error> {
        crate::private_data::account_session(&self.0)?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| Error::Store("invalid session in credential store".into()))
            })
            .transpose()
    }

    fn keep(&self, session: Option<&SessionState>) -> Result<(), Error> {
        let bytes = session
            .map(|session| {
                let mut session = session.clone();
                // Access tokens are short lived. Keeping only the refresh token reduces the
                // credential size and the first request refreshes it after starting Sid.
                session.access_token.zeroize();
                session.access_expires_at = 0;
                serde_json::to_vec(&session)
                    .map(Zeroizing::new)
                    .map_err(|_| Error::Store("could not encode the session".into()))
            })
            .transpose()?;
        crate::private_data::set_account_session(&self.0, bytes.as_deref().map(Vec::as_slice))
    }
}
