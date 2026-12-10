//! Mouse gestures: hold the right button and drag. What the path means is decided here, from the
//! points the page saw: its direction strokes (left, right, up, down), what each stroke or pair of
//! strokes does, and whether a page menu that arrived while the button was down is shown or let go.
//!
//! Gestures are off until the person turns them on. A plain right click, and a drag shorter than
//! the threshold, are not gestures: the page menu opens as it always does.

use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::TabId;

mod actions;
mod hold;
mod preferences;
mod strokes;
#[cfg(test)]
mod tests;

pub use actions::*;
pub use hold::*;
pub use preferences::*;
pub use strokes::*;
