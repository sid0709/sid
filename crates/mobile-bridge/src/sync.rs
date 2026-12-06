//! The seam for the accounts and encrypted-sync client library (`crates/account`, built apart):
//! "Tabs from your other devices" and "Send to device". This crate has no networking for either.
//! A provider written in Rust or in Swift or Kotlin is handed to `MobileSync::set_provider`, and
//! the screens call `MobileSync`. The flag `sync_enabled` is off (the Cargo feature `sync`
//! turns it on) and, off, `MobileSync` shows nothing and sends nothing whatever a provider
//! says, so no screen or share action for it appears.

use std::sync::{Arc, Mutex, MutexGuard};

/// Whether sync is built in. It stays off until the sync client is wired in.
const SYNC_ENABLED: bool = cfg!(feature = "sync");

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileDevice {
    pub id: String,
    pub name: String,
    /// "phone", "tablet", "desktop" or "".
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileRemoteTab {
    pub device_id: String,
    pub device_name: String,
    pub title: String,
    pub address: String,
    /// Seconds since the Unix epoch.
    pub last_used: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Error)]
pub enum SyncError {
    NotSignedIn,
    /// Sync is not built in, or its servers could not be reached.
    Unavailable,
    Failed {
        message: String,
    },
}

impl std::fmt::Display for SyncError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotSignedIn => formatter.write_str("not signed in"),
            Self::Unavailable => formatter.write_str("sync is not available"),
            Self::Failed { message } => write!(formatter, "sync failed: {message}"),
        }
    }
}

impl std::error::Error for SyncError {}

/// What the sync client gives the app. The app and this crate never talk to a server.
#[uniffi::export(with_foreign)]
pub trait SyncProvider: Send + Sync {
    fn signed_in(&self) -> bool;
    fn devices(&self) -> Vec<MobileDevice>;
    /// The tabs open on the person's other devices, newest first.
    fn remote_tabs(&self) -> Vec<MobileRemoteTab>;
    fn send_tab(&self, device_id: String, title: String, address: String) -> Result<(), SyncError>;
}

/// Until a client is wired in, nobody is signed in.
struct NoSync;

impl SyncProvider for NoSync {
    fn signed_in(&self) -> bool {
        false
    }

    fn devices(&self) -> Vec<MobileDevice> {
        Vec::new()
    }

    fn remote_tabs(&self) -> Vec<MobileRemoteTab> {
        Vec::new()
    }

    fn send_tab(&self, _: String, _: String, _: String) -> Result<(), SyncError> {
        Err(SyncError::NotSignedIn)
    }
}

/// Whether the screens and share actions for other devices are to be shown at all.
#[uniffi::export]
pub fn sync_enabled() -> bool {
    SYNC_ENABLED
}

#[derive(uniffi::Object)]
pub struct MobileSync {
    provider: Mutex<Arc<dyn SyncProvider>>,
}

impl MobileSync {
    fn provider(&self) -> MutexGuard<'_, Arc<dyn SyncProvider>> {
        self.provider
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

#[uniffi::export]
impl MobileSync {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            provider: Mutex::new(Arc::new(NoSync)),
        }
    }

    /// Hands over the sync client.
    pub fn set_provider(&self, provider: Arc<dyn SyncProvider>) {
        *self.provider() = provider;
    }

    pub fn enabled(&self) -> bool {
        SYNC_ENABLED
    }

    pub fn signed_in(&self) -> bool {
        SYNC_ENABLED && self.provider().signed_in()
    }

    pub fn devices(&self) -> Vec<MobileDevice> {
        if SYNC_ENABLED {
            self.provider().devices()
        } else {
            Vec::new()
        }
    }

    pub fn remote_tabs(&self) -> Vec<MobileRemoteTab> {
        if SYNC_ENABLED {
            self.provider().remote_tabs()
        } else {
            Vec::new()
        }
    }

    /// Sends a page to another of the person's devices. Only web pages are sent.
    pub fn send_tab(
        &self,
        device_id: String,
        title: String,
        address: String,
    ) -> Result<(), SyncError> {
        if !SYNC_ENABLED {
            return Err(SyncError::Unavailable);
        }
        if !crate::omnibox::is_web_page(address.clone()) {
            return Err(SyncError::Failed {
                message: "only web pages can be sent".into(),
            });
        }
        self.provider().send_tab(device_id, title, address)
    }
}

impl Default for MobileSync {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;

    impl SyncProvider for Fake {
        fn signed_in(&self) -> bool {
            true
        }

        fn devices(&self) -> Vec<MobileDevice> {
            vec![MobileDevice {
                id: "d1".into(),
                name: "Desktop".into(),
                kind: "desktop".into(),
            }]
        }

        fn remote_tabs(&self) -> Vec<MobileRemoteTab> {
            vec![MobileRemoteTab {
                device_id: "d1".into(),
                device_name: "Desktop".into(),
                title: "A page".into(),
                address: "https://a.example/".into(),
                last_used: Some(1),
            }]
        }

        fn send_tab(&self, _: String, _: String, _: String) -> Result<(), SyncError> {
            Ok(())
        }
    }

    #[test]
    fn nobody_is_signed_in_until_a_client_is_wired_in() {
        let sync = MobileSync::new();
        assert!(!sync.signed_in());
        assert!(sync.devices().is_empty() && sync.remote_tabs().is_empty());
        assert!(
            sync.send_tab("d".into(), "t".into(), "https://a.example/".into())
                .is_err()
        );
    }

    #[test]
    fn the_flag_decides_whether_a_client_is_heard() {
        let sync = MobileSync::new();
        sync.set_provider(Arc::new(Fake));
        assert_eq!(sync.enabled(), sync_enabled());
        if sync_enabled() {
            assert!(sync.signed_in());
            assert_eq!(sync.devices().len(), 1);
            assert_eq!(sync.remote_tabs().len(), 1);
            assert_eq!(
                sync.send_tab("d1".into(), "t".into(), "https://a.example/".into()),
                Ok(())
            );
            assert!(
                sync.send_tab("d1".into(), "t".into(), "javascript:1".into())
                    .is_err()
            );
        } else {
            assert!(!sync.signed_in());
            assert!(sync.devices().is_empty());
            assert!(sync.remote_tabs().is_empty());
            assert_eq!(
                sync.send_tab("d1".into(), "t".into(), "https://a.example/".into()),
                Err(SyncError::Unavailable)
            );
        }
    }
}
