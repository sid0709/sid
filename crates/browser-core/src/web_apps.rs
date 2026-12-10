//! Sites opened as apps: a window of their own with no tabs and no address bar, started from a
//! launcher on the desktop. The list belongs to the profile (the app's windows use its cookies and
//! its settings); this holds the rules of the list and the text of the launchers, so that they can
//! be tested on any system. The windows and the files are the desktop's.

use serde::{Deserialize, Serialize};
use url::Url;

use crate::{NEW_TAB, web_address};

mod apps;
mod launcher;
#[cfg(test)]
mod tests;

pub use apps::*;
pub use launcher::*;
