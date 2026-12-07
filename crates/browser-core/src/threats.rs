//! Dangerous sites: the addresses that public feeds name as phishing or malware, kept as
//! hashes, and the check of an address against them.
//!
//! The check follows Google's Safe Browsing. An address is cut into the expressions it could be
//! listed under, its host and the hosts above it with its path and the paths above it, so that an
//! entry for a whole site, a folder or one file matches what it covers and nothing else. It all
//! happens on this computer: no address is sent anywhere.

use std::{borrow::Cow, fmt, net::Ipv4Addr};

use url::{Host, Url};

mod expressions;
mod list;
mod model;
mod parts;
mod warning;
#[cfg(test)]
mod tests;

pub use expressions::*;
pub use list::*;
pub use model::*;
pub use parts::*;
pub use warning::*;
