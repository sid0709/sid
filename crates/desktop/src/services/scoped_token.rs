use std::{
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use account::{Account, Error};
use zeroize::Zeroizing;

/// Caches a single scope for one session. Rotation stays serialized by Account, independently
/// of how many profile connections ask the alias service or relay for a token at once.
pub(crate) struct ScopedToken {
    account: Arc<Account>,
    scope: &'static str,
    cached: Mutex<Option<Cached>>,
}

struct Cached {
    token: Zeroizing<String>,
    expires_at: u64,
}

impl ScopedToken {
    pub(crate) fn new(account: Arc<Account>, scope: &'static str) -> Self {
        Self {
            account,
            scope,
            cached: Mutex::default(),
        }
    }

    pub(crate) fn get(&self, rejected: Option<&str>) -> Result<Zeroizing<String>, Error> {
        let mut cache = self
            .cached
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if !self.account.is_signed_in() {
            *cache = None;
            return Err(Error::SignedOut);
        }
        if let Some(cached) = cache.as_ref()
            && reusable(
                cached.expires_at,
                now(),
                rejected == Some(cached.token.as_str()),
            )
        {
            return Ok(cached.token.clone());
        }
        let fresh = self.account.scoped_access_token(&[self.scope])?;
        let fresh = Cached {
            token: Zeroizing::new(fresh.access_token),
            expires_at: fresh.expires_at,
        };
        let token = fresh.token.clone();
        *cache = Some(fresh);
        Ok(token)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn reusable(expires_at: u64, now: u64, rejected: bool) -> bool {
    !rejected && expires_at > now.saturating_add(60)
}

#[cfg(test)]
mod tests {
    use super::reusable;

    #[test]
    fn refreshes_a_minute_early_or_after_rejection() {
        assert!(reusable(1_000, 939, false));
        assert!(!reusable(1_000, 940, false));
        assert!(!reusable(1_000, 1, true));
    }
}
