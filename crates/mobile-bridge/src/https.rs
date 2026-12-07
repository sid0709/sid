//! Asking for HTTPS first, as desktop does (`engine-cef/src/scheme/https.rs`): an address typed
//! or linked as `http://` is asked for over HTTPS; if that fails, the person is told the site has
//! no secure connection and may go on over HTTP for that site until the app ends. The platform
//! does the navigation and calls these in the places its web view lets it decide.

use std::{
    collections::{HashMap, HashSet},
    hash::{BuildHasher as _, Hasher as _},
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use url::{Host, Url};

/// The scheme of the link on the warning page that goes on over HTTP.
const PROCEED: &str = "sid-proceed";

#[derive(Default)]
struct Memory {
    /// Hosts the person let load over HTTP.
    allowed: HashSet<String>,
    /// The HTTPS address asked for in place of an HTTP one, by tab.
    upgraded: HashMap<u64, String>,
    /// The code the link of the warning page shown in a tab carries, and the address it leads to.
    offered: HashMap<u64, (String, String)>,
    counter: u64,
}

#[derive(uniffi::Object)]
pub struct MobileHttps {
    memory: Mutex<Memory>,
}

impl MobileHttps {
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

#[uniffi::export]
impl MobileHttps {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            memory: Mutex::new(Memory::default()),
        }
    }

    /// The HTTPS address to ask for in place of `address`, when asking for HTTPS first is on
    /// (`enabled`) and the page is on the web, not on this device or a local network, and was
    /// not let through over HTTP. The tab remembers what was asked for.
    pub fn upgrade(&self, tab: u64, address: String, enabled: bool) -> Option<String> {
        if !enabled {
            return None;
        }
        let secure = upgraded(&address)?;
        let mut memory = self.memory();
        let host = secure.host_str()?.to_ascii_lowercase();
        if memory.allowed.contains(&host) {
            return None;
        }
        let secure = String::from(secure);
        memory.upgraded.insert(tab, secure.clone());
        Some(secure)
    }

    /// The HTTP address to offer once, when the load of `failed` did not work and `failed` is
    /// what `upgrade` asked for in the tab. A page asked for over HTTPS has none.
    pub fn fallback(&self, tab: u64, failed: String) -> Option<String> {
        let failed = Url::parse(&failed).ok()?;
        let mut memory = self.memory();
        if memory.upgraded.get(&tab).map(String::as_str) != Some(failed.as_str()) {
            return None;
        }
        memory.upgraded.remove(&tab);
        let mut http = failed;
        http.set_scheme("http").ok()?;
        Some(http.into())
    }

    /// The link for the warning page of a tab that goes on to `http_address`. Only this tab's
    /// warning page can use it: a page on the web cannot guess it.
    pub fn offer_http(&self, tab: u64, http_address: String) -> Option<String> {
        let target = Url::parse(&http_address)
            .ok()
            .filter(|url| url.scheme() == "http")?;
        let mut memory = self.memory();
        memory.counter += 1;
        let code = unguessable(memory.counter);
        let mut link = Url::parse(&format!("{PROCEED}://{code}/")).ok()?;
        link.query_pairs_mut().append_pair("u", target.as_str());
        memory.offered.insert(tab, (code, target.into()));
        Some(link.into())
    }

    /// Whether a link is the one `offer_http` made for the tab; if so, the site may load over
    /// HTTP from now until the app ends, and the address to load is returned.
    pub fn accept_http(&self, tab: u64, link: String) -> Option<String> {
        let link = Url::parse(&link)
            .ok()
            .filter(|url| url.scheme() == PROCEED)?;
        let mut memory = self.memory();
        let (code, target) = memory.offered.get(&tab)?.clone();
        let asked = link
            .query_pairs()
            .find(|(name, _)| name == "u")
            .map(|(_, value)| value.into_owned())?;
        if link.host_str() != Some(code.as_str()) || asked != target {
            return None;
        }
        memory.offered.remove(&tab);
        let host = Url::parse(&target).ok()?.host_str()?.to_ascii_lowercase();
        memory.allowed.insert(host);
        Some(target)
    }

    /// Whether a link is one of the warning page's (to be told apart from a web address).
    pub fn is_proceed_link(&self, link: String) -> bool {
        link.starts_with(&format!("{PROCEED}:"))
    }

    /// Lets a site load over HTTP until the app ends, as when a person asked for it.
    pub fn allow_http(&self, address: String) {
        if let Some(host) = Url::parse(&address)
            .ok()
            .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        {
            self.memory().allowed.insert(host);
        }
    }

    /// Forgets what a tab asked for, when it closes.
    pub fn forget_tab(&self, tab: u64) {
        let mut memory = self.memory();
        memory.upgraded.remove(&tab);
        memory.offered.remove(&tab);
    }
}

impl Default for MobileHttps {
    fn default() -> Self {
        Self::new()
    }
}

/// A code that a page on the web cannot guess: the system's random hash seed, mixed with a
/// count and the time.
fn unguessable(counter: u64) -> String {
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(counter);
    hasher.write_u128(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos()),
    );
    format!("{:016x}", hasher.finish())
}

/// The HTTPS address for an HTTP one, unless the address is not on the web or is on this device
/// or a local network, where sites have no certificate: those stay on HTTP.
fn upgraded(address: &str) -> Option<Url> {
    let mut target = Url::parse(address).ok()?;
    if target.scheme() != "http" || !matches!(target.port(), None | Some(80)) {
        return None;
    }
    let local = match target.host()? {
        Host::Domain(name) => local_name(name),
        // A certificate for a bare address is rare: stay on what was asked for.
        Host::Ipv4(_) | Host::Ipv6(_) => true,
    };
    if local {
        return None;
    }
    target.set_scheme("https").ok()?;
    target.set_port(None).ok()?;
    Some(target)
}

fn local_name(name: &str) -> bool {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    !name.contains('.')
        || [
            "localhost",
            "local",
            "lan",
            "home",
            "internal",
            "home.arpa",
            "intranet",
            "corp",
        ]
        .iter()
        .any(|suffix| name == *suffix || name.ends_with(&format!(".{suffix}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_over_http_are_asked_for_over_https() {
        let https = MobileHttps::new();
        let upgrade = |address: &str| https.upgrade(1, address.into(), true);
        assert_eq!(
            upgrade("http://example.com/a?b=1").as_deref(),
            Some("https://example.com/a?b=1")
        );
        assert_eq!(
            upgrade("http://example.com:80/").as_deref(),
            Some("https://example.com/")
        );
        assert_eq!(upgrade("https://example.com/"), None);
        assert_eq!(
            upgrade("http://example.com:8080/"),
            None,
            "another port is not HTTPS's"
        );
        for local in [
            "http://localhost:3000/",
            "http://127.0.0.1/",
            "http://192.168.1.1/",
            "http://[::1]/",
            "http://router/",
            "http://printer.local/",
            "http://nas.home.arpa/",
            "http://app.localhost/",
        ] {
            assert_eq!(upgrade(local), None, "{local}");
        }
        assert_eq!(upgrade("ftp://example.com/"), None);
        assert_eq!(upgrade("not an address"), None);
        assert_eq!(
            https.upgrade(1, "http://example.com/".into(), false),
            None,
            "off"
        );
    }

    #[test]
    fn a_failed_upgrade_offers_the_http_address_once() {
        let https = MobileHttps::new();
        assert_eq!(
            https
                .upgrade(7, "http://old.example/page?x=1".into(), true)
                .as_deref(),
            Some("https://old.example/page?x=1")
        );
        // Another tab, or another address, was not what was asked for.
        assert_eq!(
            https.fallback(8, "https://old.example/page?x=1".into()),
            None
        );
        assert_eq!(https.fallback(7, "https://other.example/".into()), None);
        assert_eq!(
            https
                .fallback(7, "https://old.example/page?x=1".into())
                .as_deref(),
            Some("http://old.example/page?x=1")
        );
        assert_eq!(
            https.fallback(7, "https://old.example/page?x=1".into()),
            None,
            "once"
        );
    }

    #[test]
    fn only_the_warning_page_of_a_tab_can_let_a_site_through() {
        let https = MobileHttps::new();
        let http = "http://old.example/page?x=1&y=2";
        let link = https.offer_http(3, http.into()).unwrap();
        assert!(link.starts_with("sid-proceed://"));
        assert!(https.is_proceed_link(link.clone()));
        assert!(!https.is_proceed_link("https://example.org/".into()));

        // A link a page made up, or another tab's, or one for another address, does nothing.
        assert_eq!(
            https.accept_http(
                3,
                "sid-proceed://0000000000000000/?u=http%3A%2F%2Fold.example%2F".into()
            ),
            None
        );
        assert_eq!(https.accept_http(4, link.clone()), None);
        let other = Url::parse(&link).unwrap();
        let swapped = format!(
            "{}://{}/?u=http%3A%2F%2Fevil.example%2F",
            PROCEED,
            other.host_str().unwrap()
        );
        assert_eq!(https.accept_http(3, swapped), None);
        assert_eq!(
            https
                .upgrade(3, "http://old.example/".into(), true)
                .as_deref(),
            Some("https://old.example/")
        );

        assert_eq!(https.accept_http(3, link.clone()).as_deref(), Some(http));
        assert_eq!(https.accept_http(3, link), None, "once");
        // The site now stays on HTTP, other sites do not.
        assert_eq!(https.upgrade(3, "http://old.example/".into(), true), None);
        assert!(
            https
                .upgrade(3, "http://new.example/".into(), true)
                .is_some()
        );
        assert!(
            https
                .offer_http(3, "https://secure.example/".into())
                .is_none()
        );
    }

    #[test]
    fn a_site_can_be_let_through_without_the_warning_page_and_a_closed_tab_is_forgotten() {
        let https = MobileHttps::new();
        https.allow_http("http://Legacy.Example/".into());
        assert_eq!(
            https.upgrade(1, "http://legacy.example/x".into(), true),
            None
        );
        https.upgrade(2, "http://site.example/".into(), true);
        https.forget_tab(2);
        assert_eq!(https.fallback(2, "https://site.example/".into()), None);
        assert_ne!(unguessable(1), unguessable(1));
    }
}
