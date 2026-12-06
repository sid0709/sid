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

pub use client::{Account, AccountConfig, DeviceEntry, DeviceInfo, Registration};
pub use crypto::{AccountKey, DeviceKeys, KdfParams, RecoveryKey};
pub use error::{Error, ErrorKind, Result};
pub use protocol::Collection;
pub use record::PlainRecord;
pub use session::SessionState;
pub use sync::{SyncEngine, SyncReport, SyncStore};
pub use transport::{HttpRequest, HttpResponse, Transport};
