//! Sid's memory vault: the notes and files a person keeps for the agent, ported from Sid 2.75.1.
//!
//! - `entry`, `book`, `names`, `memo`, `tree`: what an entry is, the rules for changing them, and
//!   the list as the page shows it;
//! - `store`: `vault.json`, the files beside it, the keychain, importing, Analyze, and the move of
//!   an earlier vault;
//! - `import`, `analyze`, `legacy`, `disk`: the parts of the store's work;
//! - `agent`: what a run is given of the vault, and the values it must never see;
//! - `asks`: what the chat keeps in the vault as the person answers a run.
//!
//! Nothing here knows the platform: the keychain, the reading of a file for the model and the
//! model itself are handed in.

pub mod agent;
pub mod analyze;
pub mod asks;
pub mod book;
pub mod disk;
pub mod entry;
mod hash;
pub mod import;
pub mod legacy;
pub mod memo;
pub mod names;
pub mod store;
pub mod text;
pub mod tree;

pub use agent::{RunVault, Secrets};
pub use analyze::{AnalysisModel, Reader, Reading};
pub use book::Book;
pub use entry::{Entry, Kind};
pub use hash::{sha256_file, sha256_hex};
pub use store::{Activity, Analysis, PendingDescribe, PendingImport, SecretStore, Store};
