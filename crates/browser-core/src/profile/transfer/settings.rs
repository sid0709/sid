//! The settings an archive carries, and how they come back: merged into the settings of the
//! profile they land in, or in their place.
//!
//! The settings are the profile's own file with the library and what the profile records as it
//! is used left out. A field the profile gains is therefore carried without being listed here,
//! and an archive made before a field existed leaves it at its serde default.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::ProfileTransfer;
use crate::{Profile, SiteSearch, valid_time_zone, valid_user_agent, web_address};

mod archive;
mod counts;
mod fields;
#[cfg(test)]
mod tests;

pub use counts::*;
pub use fields::*;
