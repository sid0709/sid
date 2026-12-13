//! Sid accounts, end-to-end encrypted sync and send-tab: the client library for `sid-server`.
//!
//! The wire protocol is `sid-server/docs/protocol.md`; this crate and the server were written together and the
//! document is their contract. The library is pure Rust: no CEF, GPUI or UniFFI, no async runtime, and it compiles
//! for iOS and Android. The desktop and mobile layers wrap it.
//!
//! What lives where:
//!
//! - [`crypto`]: password to keys (Argon2id, HKDF), the account key, recovery keys, sealed boxes, key proofs.
//! - [`record`] and [`schema`]: how a record is sealed, and the typed plaintext of each synced collection.
//! - [`transport`]: the blocking HTTP trait ([`Transport`]) and, with the `ureq` feature, an implementation.
//! - [`client`]: [`Account`] (register, login, logout, change password, recover, devices).
//! - [`sendtab`]: `Account::send_tab` and `Account::poll_inbox`.
//! - [`sync`]: [`SyncEngine`] over a [`SyncStore`] the host implements.
//! - [`events`]: the server-sent-events stream and the long-poll fallback that tell a device to pull.
//!
//! Everything blocks. Run key derivation, sync and the event loop on threads of their own, never on the interface's.
//!
//! # A session in outline
//!
//! ```no_run
//! use account::{Account, AccountConfig, Collection, SyncEngine, sync::MemoryStore};
//!
//! # fn main() -> account::Result<()> {
//! let mut config = AccountConfig::new("https://sync.example.com", "Robin's MacBook", "macos");
//! // Keep every new copy of the state where secrets belong (the Keychain); `None` means signed out.
//! config.on_state = Some(std::sync::Arc::new(|state| { let _ = state; }));
//!
//! // First time: make the account (show `recovery_key` once) ...
//! let registration = Account::register(config.clone(), "kim@example.com", "a long password")?;
//! println!("write this down: {}", registration.recovery_key);
//! // ... or sign in on a device that has none. Later runs use `Account::resume` with the stored state.
//! let account = registration.account;
//!
//! // Sync: the host's stores implement `SyncStore` (`MemoryStore` is the reference).
//! let mut engine = SyncEngine::new(account.clone(), MemoryStore::new(account.device_id()?));
//! let report = engine.sync_all();
//! assert!(report.is_ok());
//!
//! // Send a page to another device, and look into this device's inbox.
//! for device in account.devices()? {
//!     if !device.current && device.verified {
//!         account.send_tab(&device.id, "https://example.com/", "Example")?;
//!     }
//! }
//! for tab in account.poll_inbox()?.tabs {
//!     println!("{} sent {}", tab.from_device, tab.url);
//!     account.ack_tab(&tab)?;
//! }
//! # let _ = Collection::Bookmarks;
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]

mod api;
pub mod backoff;
pub mod client;
pub mod crypto;
pub mod error;
pub mod events;
pub mod protocol;
pub mod record;
pub mod schema;
pub mod sendtab;
pub mod session;
pub mod sync;
pub mod transport;

pub use client::{
    Account, AccountConfig, Approval, ApprovalProgress, DeviceEntry, DeviceInfo, IdentityToken,
    JoinProgress, JoinRequest, JoinRequestEntry, PendingDevice, ProviderSignIn, Reauth,
    Registration, Signup,
};
pub use crypto::{AccountKey, DeviceKeys, KdfParams, RecoveryKey};
pub use error::{Error, ErrorKind, Result};
pub use protocol::Collection;
pub use record::PlainRecord;
pub use session::SessionState;
pub use sync::{SyncEngine, SyncReport, SyncStore};
pub use transport::{HttpRequest, HttpResponse, Transport};
