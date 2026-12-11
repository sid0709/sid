//! Ad and tracker blocking from the same lists as desktop (`engine-cef/src/shields/lists.rs`),
//! read with the same engine, Brave's `adblock-rust`. The platform downloads the lists (it has
//! the network stack and the schedule) and hands the text to `store_list`.
//!
//! WebKit lets an app block only with rules it compiles ahead (Safari content blocker JSON), so
//! on iOS `build_rule_lists` turns the lists into two JSON files, rules for requests and rules
//! that hide elements, which the app compiles with `WKContentRuleListStore` and puts on every
//! tab's web view but those of sites with blocking turned off. Android's WebView calls the app for
//! every request, so there `should_block` and `hiding_script` ask the engine directly, as the
//! desktop browser does.

mod blocking;
mod lists;
mod rules;
mod settings;
mod state;
#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

use adblock::{
    Engine, FilterSet,
    content_blocking::{CbRule, CbType},
    lists::{ParseOptions, RuleTypes},
    request::Request,
};
use browser_core::ShieldPreferences;
use serde::{Deserialize, Serialize};

use crate::files;
#[cfg(test)]
use blocking::style_script;
#[cfg(test)]
use rules::{convert, fit};
use state::now;

/// One of the lists to subscribe to. The same four as desktop, downloaded and never shipped.
struct List {
    id: &'static str,
    name: &'static str,
    url: &'static str,
}

const LISTS: [List; 4] = [
    List {
        id: "easylist",
        name: "EasyList",
        url: "https://easylist.to/easylist/easylist.txt",
    },
    List {
        id: "easyprivacy",
        name: "EasyPrivacy",
        url: "https://easylist.to/easylist/easyprivacy.txt",
    },
    List {
        id: "unbreak",
        name: "uBlock Origin Unbreak",
        url: "https://ublockorigin.github.io/uAssets/filters/unbreak.txt",
    },
    List {
        id: "cookie-notices",
        name: "uBlock Origin Cookie notices",
        url: "https://ublockorigin.github.io/uAssets/filters/annoyances-cookies.txt",
    },
];

const UPDATE_EVERY: u64 = 86_400;
/// A list is tens of thousands of lines: a short answer is an error page, not a list.
const SHORTEST_LIST: usize = 1_000;
const LONGEST_LIST: usize = 32 * 1024 * 1024;
/// Safari takes at most 150,000 rules in one list; some are left for the exceptions.
const MOST_RULES: usize = 140_000;
/// Changes when the way rules are made does, so that apps compile them again.
const RULES_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileFilterList {
    pub id: String,
    pub name: String,
    pub url: String,
}

/// A list to download now.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileListRequest {
    pub id: String,
    pub url: String,
    /// The tag the server gave the copy that is kept: send it as `If-None-Match`, and a 304
    /// means there is nothing new.
    pub etag: Option<String>,
}

/// A file of rules for the iOS content blocker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MobileRuleList {
    /// "network" or "cosmetic".
    pub id: String,
    /// Changes when the rules do. Compile the list under a name made of the two, and drop
    /// the lists of earlier revisions.
    pub revision: String,
    /// The JSON file.
    pub path: String,
    pub rules: u32,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    rules: ShieldPreferences,
    /// When the lists were last checked, in seconds since 1970.
    updated: Option<u64>,
    etags: BTreeMap<String, String>,
}

#[derive(uniffi::Object)]
pub struct MobileShields {
    folder: PathBuf,
    saved: Mutex<Saved>,
    engine: RwLock<Option<Arc<Engine>>>,
}

/// The lists that make up the blocker.
#[uniffi::export]
pub fn filter_lists() -> Vec<MobileFilterList> {
    LISTS
        .iter()
        .map(|list| MobileFilterList {
            id: list.id.to_owned(),
            name: list.name.to_owned(),
            url: list.url.to_owned(),
        })
        .collect()
}

/// The kind of request the blocker's rules know, from what Android's WebView says of one: the
/// `Accept` header and the address. A page's frames cannot be told from its other requests
/// there, so an HTML answer is a frame.
#[uniffi::export]
pub fn request_kind(address: String, accept: String, main_frame: bool) -> String {
    if main_frame {
        return "document".into();
    }
    let accept = accept.to_ascii_lowercase();
    let path = url::Url::parse(&address)
        .map(|url| url.path().to_ascii_lowercase())
        .unwrap_or_default();
    let extension = path.rsplit('.').next().unwrap_or_default();
    let kind = if accept.contains("text/html") {
        "sub_frame"
    } else if accept.contains("text/css") || extension == "css" {
        "stylesheet"
    } else if accept.contains("image/")
        || ["png", "jpg", "jpeg", "gif", "webp", "svg", "ico", "avif"].contains(&extension)
    {
        "image"
    } else if ["js", "mjs"].contains(&extension) {
        "script"
    } else if ["woff", "woff2", "ttf", "otf"].contains(&extension) {
        "font"
    } else if accept.contains("audio/")
        || accept.contains("video/")
        || ["mp3", "mp4", "m4a", "webm", "ogg", "m3u8"].contains(&extension)
    {
        "media"
    } else {
        "other"
    };
    kind.into()
}
