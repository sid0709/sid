//! A profile's way out through its proxy.
//!
//! Chromium cannot log in to a SOCKS5 proxy, so it never talks to the provider. Each proxied
//! profile's pages go to a SOCKS5 server of the relay's own on the loopback, and the relay carries
//! every connection on to the provider. One path for every kind of proxy, and the password never
//! reaches Chromium. When the provider fails, the page's connection fails: nothing goes out
//! directly.

mod check;
mod relay;
pub mod sid;
mod upstream;

pub use check::{Exit, check};
pub use relay::{start, stop};
pub use upstream::{Kind, Upstream};
