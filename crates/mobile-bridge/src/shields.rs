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

impl MobileShields {
    fn saved(&self) -> MutexGuard<'_, Saved> {
        self.saved.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn keep(&self, saved: &Saved) {
        if let Err(error) = files::save_json(&self.folder.join("shields.json"), saved) {
            eprintln!("Sid: could not save the blocker's choices: {error}");
        }
    }

    fn list_path(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.txt"))
    }

    fn rules_dir(&self) -> PathBuf {
        self.folder.join("rules")
    }

    /// The text of the lists that are on disk, with the id of each.
    fn texts(&self) -> Vec<(&'static str, String)> {
        LISTS
            .iter()
            .filter_map(|list| Some((list.id, fs::read_to_string(self.list_path(list.id)).ok()?)))
            .collect()
    }

    fn engine(&self) -> Option<Arc<Engine>> {
        self.engine
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    fn install(&self, engine: Engine) {
        *self
            .engine
            .write()
            .unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(engine));
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[uniffi::export]
impl MobileShields {
    /// The blocker's choices and lists live in `folder`.
    #[uniffi::constructor]
    pub fn new(folder: String) -> Self {
        let folder = PathBuf::from(folder);
        let saved = files::load_json(&folder.join("shields.json"));
        Self {
            folder,
            saved: Mutex::new(saved),
            engine: RwLock::new(None),
        }
    }

    /// Blocking is on for the app (a site can still be let through).
    pub fn enabled(&self) -> bool {
        self.saved().rules.enabled
    }

    pub fn set_enabled(&self, enabled: bool) {
        let mut saved = self.saved();
        if saved.rules.enabled != enabled {
            saved.rules.enabled = enabled;
            self.keep(&saved);
        }
    }

    /// Whether blocking works for the page at this address: on, and not turned off for its
    /// site or a site above it. A page that is not on the web is never blocked.
    pub fn blocking_for(&self, address: String) -> bool {
        let saved = self.saved();
        saved.rules.enabled && !saved.rules.allows(&address)
    }

    /// Turns blocking on or off for the page's site.
    pub fn set_site_blocking(&self, address: String, blocks: bool) {
        let Some(host) = browser_core::shield_host(&address) else {
            return;
        };
        let mut saved = self.saved();
        let before = saved.rules.clone();
        saved.rules.set_blocking(&host, blocks);
        if saved.rules != before {
            self.keep(&saved);
        }
    }

    /// The sites blocking is turned off for.
    pub fn allowed_sites(&self) -> Vec<String> {
        self.saved().rules.allowed_sites.iter().cloned().collect()
    }

    /// The lists to download now: all of them when a day has passed since the last check or
    /// one is missing on disk, else none.
    pub fn lists_to_fetch(&self) -> Vec<MobileListRequest> {
        let saved = self.saved();
        let stale = saved
            .updated
            .is_none_or(|at| now().saturating_sub(at) > UPDATE_EVERY);
        let missing = LISTS.iter().any(|list| !self.list_path(list.id).exists());
        if !stale && !missing {
            return Vec::new();
        }
        LISTS
            .iter()
            .map(|list| MobileListRequest {
                id: list.id.to_owned(),
                url: list.url.to_owned(),
                // A list that is not on disk is fetched whole.
                etag: self
                    .list_path(list.id)
                    .exists()
                    .then(|| saved.etags.get(list.id).cloned())
                    .flatten(),
            })
            .collect()
    }

    /// Keeps a downloaded list. False when it is not one of the lists, or too short or too long
    /// to be one.
    pub fn store_list(&self, id: String, text: String, etag: Option<String>) -> bool {
        if !LISTS.iter().any(|list| list.id == id)
            || text.len() < SHORTEST_LIST
            || text.len() > LONGEST_LIST
        {
            return false;
        }
        if let Err(error) = files::write_atomic(&self.list_path(&id), text.as_bytes()) {
            eprintln!("Sid: could not keep a filter list: {error}");
            return false;
        }
        let mut saved = self.saved();
        match etag {
            Some(etag) => {
                saved.etags.insert(id, etag);
            }
            None => {
                saved.etags.remove(&id);
            }
        }
        self.keep(&saved);
        true
    }

    /// Notes that the lists were checked just now, whether or not one was new.
    pub fn lists_checked(&self) {
        let mut saved = self.saved();
        saved.updated = Some(now());
        self.keep(&saved);
    }

    /// When the lists were last checked, in seconds since 1970.
    pub fn last_checked(&self) -> Option<u64> {
        self.saved().updated
    }

    /// Whether any list is on disk.
    pub fn has_lists(&self) -> bool {
        LISTS.iter().any(|list| self.list_path(list.id).exists())
    }

    /// Builds the engine from the lists on disk, puts it to work and keeps it for the next start.
    /// Takes a while: never on the main thread. False when no list is there yet.
    pub fn rebuild_engine(&self) -> bool {
        let texts = self.texts();
        if texts.is_empty() {
            return false;
        }
        let mut set = FilterSet::new(false);
        for (_, text) in texts {
            set.add_filter_list(text, ParseOptions::default());
        }
        let engine = Engine::new_with_filter_set(set);
        if let Err(error) =
            files::write_atomic(&self.folder.join("engine.dat"), &engine.serialize())
        {
            eprintln!("Sid: could not keep the blocker: {error}");
        }
        self.install(engine);
        true
    }

    /// Puts the engine kept on disk to work, or builds one from the lists. False when there is
    /// neither.
    pub fn load_engine(&self) -> bool {
        if let Ok(bytes) = fs::read(self.folder.join("engine.dat")) {
            let mut engine = Engine::default();
            if engine.deserialize(&bytes).is_ok() {
                self.install(engine);
                return true;
            }
        }
        self.rebuild_engine()
    }

    /// Whether to stop a request for `address` of the kind `kind` (`request_kind` gives it) made
    /// by the page at `page`. Only web requests are stopped, and none for a page that blocking is
    /// off for or while no engine is at work.
    pub fn should_block(&self, address: String, page: String, kind: String) -> bool {
        if !["http://", "https://", "ws://", "wss://"]
            .iter()
            .any(|scheme| address.starts_with(scheme))
            || !self.blocking_for(page.clone())
        {
            return false;
        }
        self.engine().is_some_and(|engine| {
            Request::new(&address, &page, &kind, "get")
                .is_ok_and(|request| engine.check_network_request(&request).should_block())
        })
    }

    /// The script that hides what ads leave on a page's site: one stylesheet put into the page
    /// as it starts. None when blocking is off for the page or the lists have nothing for it.
    /// Their generic rules (tens of thousands of selectors) are left out.
    pub fn hiding_script(&self, page: String) -> Option<String> {
        if !page.starts_with("http") || !self.blocking_for(page.clone()) {
            return None;
        }
        style_script(self.engine()?.url_cosmetic_resources(&page).hide_selectors)
    }

    /// Makes the Safari content blocker rules from the lists on disk, in two files (rules for
    /// requests, and rules that hide elements, so that each stays within Safari's limit of
    /// rules a list), and returns them. Rules that are up to date are not made again. Takes a
    /// while: never on the main thread. Empty when no list is there yet.
    pub fn build_rule_lists(&self) -> Vec<MobileRuleList> {
        let texts = self.texts();
        if texts.is_empty() {
            return Vec::new();
        }
        let revision = revision_of(&texts);
        if let Some(kept) = self.kept_rule_lists(&revision) {
            return kept;
        }
        let texts: Vec<String> = texts.into_iter().map(|(_, text)| text).collect();
        let dir = self.rules_dir();
        let mut built = Vec::new();
        for (id, types) in [
            ("network", RuleTypes::NetworkOnly),
            ("cosmetic", RuleTypes::CosmeticOnly),
        ] {
            let Some(rules) = convert(&texts, types) else {
                return Vec::new();
            };
            let rules = fit(rules, MOST_RULES);
            let path = dir.join(format!("{id}.json"));
            let written = serde_json::to_vec(&rules)
                .map_err(std::io::Error::other)
                .and_then(|json| files::write_atomic(&path, &json));
            if let Err(error) = written {
                eprintln!("Sid: could not keep the blocker's rules: {error}");
                return Vec::new();
            }
            built.push(MobileRuleList {
                id: id.to_owned(),
                revision: revision.clone(),
                path: path.to_string_lossy().into_owned(),
                rules: u32::try_from(rules.len()).unwrap_or(u32::MAX),
            });
        }
        if let Err(error) = files::save_json(&dir.join("manifest.json"), &built) {
            eprintln!("Sid: could not keep the blocker's rules: {error}");
        }
        built
    }
}

impl MobileShields {
    /// The rule lists made earlier from the same lists, if they are all still there.
    fn kept_rule_lists(&self, revision: &str) -> Option<Vec<MobileRuleList>> {
        let kept: Vec<MobileRuleList> = files::load_json(&self.rules_dir().join("manifest.json"));
        (kept.len() == 2
            && kept
                .iter()
                .all(|list| list.revision == revision && Path::new(&list.path).exists()))
        .then_some(kept)
    }
}

/// Rules for the lists' text of one kind.
fn convert(texts: &[String], types: RuleTypes) -> Option<Vec<CbRule>> {
    let mut set = FilterSet::new(true);
    for text in texts {
        set.add_filter_list(
            text.clone(),
            ParseOptions {
                rule_types: types,
                ..ParseOptions::default()
            },
        );
    }
    set.into_content_blocking().ok().map(|(rules, _)| rules)
}

/// At most `most` rules. The rules that cancel earlier ones (exceptions) come last and are all
/// kept; the others are cut from the end, so that no exception is left without its rule's place.
fn fit(rules: Vec<CbRule>, most: usize) -> Vec<CbRule> {
    if rules.len() <= most {
        return rules;
    }
    let exceptions = rules
        .iter()
        .filter(|rule| rule.action.typ == CbType::IgnorePreviousRules)
        .count();
    let room = most.saturating_sub(exceptions);
    let mut blocks = 0;
    rules
        .into_iter()
        .filter(|rule| {
            if rule.action.typ == CbType::IgnorePreviousRules {
                return true;
            }
            blocks += 1;
            blocks <= room
        })
        .collect()
}

/// Names the lists' content: the same texts and the same way of making rules give the same name.
fn revision_of(texts: &[(&str, String)]) -> String {
    // FNV-1a over what the lists say; it only has to change when they do.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    feed(&RULES_VERSION.to_le_bytes());
    for (id, text) in texts {
        feed(id.as_bytes());
        feed(&text.len().to_le_bytes());
        feed(text.as_bytes());
    }
    format!("{hash:016x}")
}

fn style_script(selectors: impl IntoIterator<Item = String>) -> Option<String> {
    let mut selectors: Vec<String> = selectors.into_iter().collect();
    if selectors.is_empty() {
        return None;
    }
    selectors.sort();
    // A rule per selector: one the browser does not understand then costs only itself.
    let css: String = selectors
        .iter()
        .map(|selector| format!("{selector}{{display:none!important}}\n"))
        .collect();
    Some(format!(
        "(function(){{var s=document.createElement('style');s.textContent={};\
         (document.head||document.documentElement).appendChild(s);}})();",
        script_string(&css)
    ))
}

/// `text` as a JavaScript string literal that cannot end the script it is in.
fn script_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "||ads.example^\n||tracker.example^$third-party\n@@||ads.example/allowed^\nexample.org##.banner\n##.generic\n";

    fn padded(rules: &str) -> String {
        // A list shorter than a real one is taken for an error page.
        format!(
            "! Title: Test\n{rules}{}",
            "! padding line to make the list long enough\n".repeat(40)
        )
    }

    fn shields_in(folder: &Path) -> MobileShields {
        MobileShields::new(folder.to_string_lossy().into_owned())
    }

    #[test]
    fn the_lists_are_the_desktops() {
        let lists = filter_lists();
        assert_eq!(lists.len(), 4);
        assert!(lists.iter().all(|list| list.url.starts_with("https://")));
        let mut ids: Vec<_> = lists.iter().map(|list| list.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 4);
        assert!(lists.iter().any(|list| list.id == "cookie-notices"));
    }

    #[test]
    fn blocking_is_on_everywhere_but_the_sites_turned_off_and_that_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let shields = shields_in(folder.path());
        assert!(shields.enabled());
        assert!(shields.blocking_for("https://news.example/a".into()));
        assert!(
            !shields.blocking_for("about:blank".into()),
            "no website, nothing to block"
        );
        shields.set_site_blocking("https://www.news.example/a".into(), false);
        assert!(!shields.blocking_for("https://news.example/b".into()));
        assert!(
            !shields.blocking_for("https://sub.news.example/".into()),
            "a site above it"
        );
        assert!(shields.blocking_for("https://other.example/".into()));
        assert_eq!(shields.allowed_sites(), ["news.example"]);

        let reopened = shields_in(folder.path());
        assert!(!reopened.blocking_for("https://news.example/".into()));
        reopened.set_site_blocking("https://news.example/".into(), true);
        reopened.set_enabled(false);
        let again = shields_in(folder.path());
        assert!(!again.enabled());
        assert!(!again.blocking_for("https://other.example/".into()));
        assert!(again.allowed_sites().is_empty());
    }

    #[test]
    fn lists_are_fetched_when_missing_or_a_day_old_and_kept_only_whole() {
        let folder = tempfile::tempdir().unwrap();
        let shields = shields_in(folder.path());
        assert_eq!(shields.lists_to_fetch().len(), 4);
        assert!(
            shields
                .lists_to_fetch()
                .iter()
                .all(|request| request.etag.is_none())
        );
        assert!(!shields.has_lists());

        assert!(
            !shields.store_list("easylist".into(), "short".into(), None),
            "an error page"
        );
        assert!(
            !shields.store_list("../evil".into(), padded(RULES), None),
            "not a list of ours"
        );
        for list in filter_lists() {
            assert!(shields.store_list(list.id, padded(RULES), Some("\"tag\"".into())));
        }
        shields.lists_checked();
        assert!(shields.has_lists());
        assert!(shields.lists_to_fetch().is_empty(), "all lists, fresh");

        // A day later the lists are asked for again, with their tags.
        {
            let mut saved = shields.saved();
            saved.updated = Some(now() - UPDATE_EVERY - 10);
        }
        let due = shields.lists_to_fetch();
        assert_eq!(due.len(), 4);
        assert!(
            due.iter()
                .all(|request| request.etag.as_deref() == Some("\"tag\""))
        );
        // A list that is gone from the disk is fetched whole and at once.
        fs::remove_file(folder.path().join("easyprivacy.txt")).unwrap();
        shields.lists_checked();
        let due = shields.lists_to_fetch();
        assert_eq!(due.len(), 4);
        assert!(
            due.iter()
                .find(|request| request.id == "easyprivacy")
                .unwrap()
                .etag
                .is_none()
        );
        assert_eq!(
            shields_in(folder.path()).last_checked(),
            shields.last_checked()
        );
    }

    #[test]
    fn the_engine_blocks_requests_and_hides_what_ads_leave() {
        let folder = tempfile::tempdir().unwrap();
        let shields = shields_in(folder.path());
        assert!(
            !shields.rebuild_engine() && !shields.load_engine(),
            "no list yet"
        );
        assert!(shields.store_list("easylist".into(), padded(RULES), None));
        assert!(shields.load_engine());
        let blocks = |address: &str, page: &str, kind: &str| {
            shields.should_block(address.into(), page.into(), kind.into())
        };
        assert!(blocks(
            "https://ads.example/a.js",
            "https://news.example/",
            "script"
        ));
        assert!(
            !blocks(
                "https://ads.example/allowed/a.js",
                "https://news.example/",
                "script"
            ),
            "an exception"
        );
        assert!(!blocks(
            "https://fine.example/a.js",
            "https://news.example/",
            "script"
        ));
        assert!(blocks(
            "https://tracker.example/t.gif",
            "https://news.example/",
            "image"
        ));
        assert!(
            !blocks(
                "https://tracker.example/t.gif",
                "https://tracker.example/",
                "image"
            ),
            "first party"
        );
        assert!(!blocks(
            "data:text/plain,hi",
            "https://news.example/",
            "other"
        ));
        shields.set_site_blocking("https://news.example/".into(), false);
        assert!(
            !blocks(
                "https://ads.example/a.js",
                "https://news.example/",
                "script"
            ),
            "site let through"
        );
        shields.set_site_blocking("https://news.example/".into(), true);
        shields.set_enabled(false);
        assert!(
            !blocks(
                "https://ads.example/a.js",
                "https://news.example/",
                "script"
            ),
            "all off"
        );
        shields.set_enabled(true);

        let script = shields
            .hiding_script("https://example.org/page".into())
            .unwrap();
        assert!(script.contains(".banner{display:none!important}"));
        assert!(!script.contains(".generic"), "generic rules are left out");
        assert!(
            shields
                .hiding_script("https://other.example/".into())
                .is_none()
        );
        assert!(shields.hiding_script("about:blank".into()).is_none());

        // The kept engine starts without the lists.
        fs::remove_file(folder.path().join("easylist.txt")).unwrap();
        let restarted = shields_in(folder.path());
        assert!(restarted.load_engine());
        assert!(restarted.should_block(
            "https://ads.example/a.js".into(),
            "https://news.example/".into(),
            "script".into()
        ));
    }

    #[test]
    fn the_rules_for_safari_are_made_once_and_again_when_a_list_changes() {
        let folder = tempfile::tempdir().unwrap();
        let shields = shields_in(folder.path());
        assert!(shields.build_rule_lists().is_empty(), "no list yet");
        assert!(shields.store_list("easylist".into(), padded(RULES), None));
        let lists = shields.build_rule_lists();
        assert_eq!(
            lists
                .iter()
                .map(|list| list.id.as_str())
                .collect::<Vec<_>>(),
            ["network", "cosmetic"]
        );

        let network: serde_json::Value =
            serde_json::from_slice(&fs::read(&lists[0].path).unwrap()).unwrap();
        let network = network.as_array().unwrap();
        assert_eq!(u32::try_from(network.len()).unwrap(), lists[0].rules);
        let first = &network[0];
        assert_eq!(first["action"]["type"], "block");
        assert!(
            first["trigger"]["url-filter"]
                .as_str()
                .unwrap()
                .contains("ads")
        );
        assert!(
            network
                .iter()
                .any(|rule| rule["action"]["type"] == "ignore-previous-rules"),
            "the exception is there"
        );
        let cosmetic: serde_json::Value =
            serde_json::from_slice(&fs::read(&lists[1].path).unwrap()).unwrap();
        let hides: Vec<_> = cosmetic
            .as_array()
            .unwrap()
            .iter()
            .filter(|rule| rule["action"]["type"] == "css-display-none")
            .map(|rule| rule["action"]["selector"].as_str().unwrap().to_owned())
            .collect();
        assert!(
            hides.contains(&".banner".to_owned()) && hides.contains(&".generic".to_owned()),
            "{hides:?}"
        );

        // Nothing changed: the same files, not made again.
        let modified = fs::metadata(&lists[0].path).unwrap().modified().unwrap();
        assert_eq!(shields.build_rule_lists(), lists);
        assert_eq!(
            fs::metadata(&lists[0].path).unwrap().modified().unwrap(),
            modified
        );
        // A list changed: a new revision.
        assert!(shields.store_list("easylist".into(), padded("||other.example^\n"), None));
        let changed = shields.build_rule_lists();
        assert_ne!(changed[0].revision, lists[0].revision);
    }

    #[test]
    fn too_many_rules_are_cut_but_the_exceptions_stay() {
        let mut text = String::from("! Title: Big\n");
        for number in 0..30 {
            text.push_str(&format!("||ads{number}.example^\n"));
        }
        text.push_str("@@||ads1.example/ok^\n");
        let rules = convert(&[text], RuleTypes::NetworkOnly).unwrap();
        let total = rules.len();
        assert!(total > 10);
        let fitted = fit(rules.clone(), 10);
        assert_eq!(fitted.len(), 10);
        assert!(
            fitted
                .iter()
                .any(|rule| rule.action.typ == CbType::IgnorePreviousRules)
        );
        assert_eq!(fit(rules, total).len(), total);
    }

    #[test]
    fn requests_are_given_the_kind_the_rules_know() {
        let kind =
            |address: &str, accept: &str, main| request_kind(address.into(), accept.into(), main);
        assert_eq!(kind("https://a.example/", "text/html", true), "document");
        assert_eq!(
            kind(
                "https://a.example/frame",
                "text/html,application/xhtml+xml",
                false
            ),
            "sub_frame"
        );
        assert_eq!(kind("https://a.example/a.js", "*/*", false), "script");
        assert_eq!(
            kind("https://a.example/a.css?x=1", "text/css,*/*;q=0.1", false),
            "stylesheet"
        );
        assert_eq!(
            kind("https://a.example/a", "image/avif,image/webp,*/*", false),
            "image"
        );
        assert_eq!(kind("https://a.example/f.woff2", "*/*", false), "font");
        assert_eq!(kind("https://a.example/v.mp4", "*/*", false), "media");
        assert_eq!(
            kind("https://a.example/api", "application/json", false),
            "other"
        );
    }

    #[test]
    fn the_hiding_script_cannot_end_the_script_it_is_in() {
        let script = style_script(["a[title=\"</style><script>\"]".to_owned()]).unwrap();
        assert!(!script.contains("</style>") && !script.contains("<script>"));
        assert!(style_script(Vec::new()).is_none());
    }

    /// Measures the real lists that desktop Sid downloaded on this computer, when it did: how
    /// many rules, how big and how long. Run with `--ignored --nocapture` (in release, it takes
    /// seconds; in debug, much longer).
    #[test]
    #[ignore = "reads the lists of an installed desktop Sid"]
    fn the_real_lists_fit_safaris_limits() {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let source = Path::new(&home).join("Library/Application Support/SID/Shields");
        if !source.join("easylist.txt").exists() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let shields = shields_in(folder.path());
        for list in filter_lists() {
            if let Ok(text) = fs::read_to_string(source.join(format!("{}.txt", list.id))) {
                assert!(shields.store_list(list.id, text, None));
            }
        }
        let started = std::time::Instant::now();
        let lists = shields.build_rule_lists();
        for list in &lists {
            let size = fs::metadata(&list.path).unwrap().len();
            println!("{}: {} rules, {} bytes", list.id, list.rules, size);
            assert!(usize::try_from(list.rules).unwrap() <= MOST_RULES);
        }
        println!("rules built in {:?}", started.elapsed());
        let started = std::time::Instant::now();
        assert!(shields.rebuild_engine());
        println!("engine built in {:?}", started.elapsed());
    }
}
