//! Running Tor for a window of Sid, honestly: finding a `tor` on this computer or installing the
//! official Tor Expert Bundle after checking its signature, starting it as a child process on
//! random loopback ports, following its bootstrap, and stopping it cleanly.
//!
//! This is not Tor Browser. Tor routes a window's traffic; it does not make the browser resist
//! fingerprinting. What each module does:
//!
//! * `bootstrap`: reads Tor's bootstrap progress, from its log and from its control port.
//! * `torrc`: writes the settings Tor is started with.
//! * `control`: the control port's protocol (authenticate with the cookie, ask, hear events).
//! * `discover`: finds an installed `tor`.
//! * `process`: starts Tor and watches it; stops it.
//! * `openpgp`: reads just enough OpenPGP to check a detached RSA signature against a pinned key.
//! * `release`: where the official bundle is, which file is ours, and the check of a download.
//! * `bundle`: unpacks a checked download into a folder of Sid's own.
//! * `codesign`: signs a checked bundle's program again where a Mac would not run it as it comes.

#![forbid(unsafe_code)]

pub mod bootstrap;
pub mod bundle;
pub mod codesign;
pub mod control;
pub mod discover;
pub mod openpgp;
pub mod process;
pub mod release;
pub mod torrc;

pub use bootstrap::Progress;
pub use process::{Phase, Tor};
