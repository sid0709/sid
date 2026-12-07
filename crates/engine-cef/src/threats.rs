//! Warnings about dangerous sites. The feeds of phishing and malware addresses are downloaded
//! once a day into one list for the whole app, which Chromium's UI thread asks about each page
//! a tab is about to open. A page on the list is not opened: the tab is told, and the shell
//! shows the warning page, from which the person may go back or visit the site anyway.
//!
//! Only the address of a page a tab opens is looked at, and only here on this computer: no
//! address leaves it. The requests a page makes (images, scripts, frames) are never stopped, a
//! page this computer or its network serves is never looked at, and until a list is at work
//! nothing is stopped.

mod feeds;
mod navigation;
mod web_risk;

use std::{
    collections::{HashSet, VecDeque},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

use browser_core::{
    EngineEvent, Threat, ThreatList, ThreatSource, canonical_host, warning_address_from,
    warning_details, web_address,
};
use ring::digest::{SHA256, digest};

use crate::{client::Events, scheme::InternalPage};

pub use feeds::{FeedError, FeedProblem, Status, load, sources, status, update, update_if_due};

pub(crate) use navigation::NavigationReporter;
pub use web_risk::{Problem as WebRiskProblem, Status as WebRiskStatus, WebRisk};

enum Check {
    Local(Threat),
    Pending(web_risk::Pending),
}

trait ThreatProvider {
    fn check(&self, address: &str) -> Option<Check>;
}

impl ThreatProvider for ThreatList {
    fn check(&self, address: &str) -> Option<Check> {
        self.lookup(address).map(Check::Local)
    }
}

impl ThreatProvider for WebRisk {
    fn check(&self, address: &str) -> Option<Check> {
        self.look_up(address).map(Check::Pending)
    }
}

static LIST: RwLock<Option<Arc<ThreatList>>> = RwLock::new(None);

/// Puts a new list to work. A check that began holds the list it began with.
fn install(list: ThreatList) {
    *LIST.write().unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(list));
}

fn current() -> Option<Arc<ThreatList>> {
    LIST.read()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// Whether a window's pages are looked at: the profile's choice, on until it says otherwise.
pub(crate) struct Warns(AtomicBool);

impl Default for Warns {
    fn default() -> Self {
        Self(AtomicBool::new(true))
    }
}

impl Warns {
    pub(crate) fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }

    fn is_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// The sites the person chose to visit despite the warning, by host. They are kept in memory
/// for the storage they were chosen in (a profile's, a private session's, a container's) and
/// are gone when that is, or when Sid quits.
#[derive(Clone, Default)]
pub(crate) struct Visited(Arc<Mutex<VisitState>>);

#[derive(Default)]
struct VisitState {
    sites: HashSet<String>,
    web_risk_confirmations: VecDeque<([u8; 32], u64)>,
}

impl Visited {
    fn allow(&self, host: &str) {
        self.state().sites.insert(host.to_owned());
    }

    fn allows(&self, host: &str) -> bool {
        self.state().sites.contains(host)
    }

    fn state(&self) -> std::sync::MutexGuard<'_, VisitState> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn remember_web_risk(&self, address: &str, threat: Threat, expires_at: u64, now: u64) {
        let url = warning_address_from(address, threat, ThreatSource::WebRisk { expires_at });
        let Some((_, query)) = url.split_once('?') else {
            return;
        };
        let hash = warning_query_hash(query);
        let mut state = self.state();
        let confirmations = &mut state.web_risk_confirmations;
        confirmations.retain(|(kept, expires)| *kept != hash && *expires > now);
        if confirmations.len() >= 256 {
            confirmations.pop_front();
        }
        confirmations.push_back((hash, expires_at));
    }

    pub(crate) fn can_render_warning(&self, url: &str, now: u64) -> bool {
        let Some((_, query)) = url.split_once('?') else {
            return true;
        };
        let Some(details) = warning_details(query) else {
            return true;
        };
        if !matches!(details.source, ThreatSource::WebRisk { .. }) {
            return true;
        }
        let hash = warning_query_hash(query);
        self.state()
            .web_risk_confirmations
            .iter()
            .any(|(kept, expires)| *kept == hash && *expires > now)
    }
}

fn warning_query_hash(query: &str) -> [u8; 32] {
    digest(&SHA256, query.as_bytes())
        .as_ref()
        .try_into()
        .expect("SHA-256 is 32 bytes")
}

/// Whether a navigation to `address` stops because the lists name it. A page a tab opens is
/// reported, so that the shell shows the warning in its place; a frame is let through, as is
/// every other request.
pub(crate) fn stops_navigation(
    events: &Events,
    warns: &Warns,
    visited: &Visited,
    main: bool,
    address: &str,
) -> bool {
    if !main || !warns.is_on() {
        return false;
    }
    let Some(threat) = current().and_then(|list| verdict(&list, visited, address)) else {
        return false;
    };
    events.send(EngineEvent::Dangerous {
        tab: events.id(),
        address: address.to_owned(),
        threat,
        source: browser_core::ThreatSource::PublicFeeds,
    });
    true
}

/// What to warn of when a page opens at `address`: what the list knows of it, unless the
/// person chose to visit the site.
fn verdict(list: &ThreatList, visited: &Visited, address: &str) -> Option<Threat> {
    let Check::Local(threat) = list.check(address)? else {
        return None;
    };
    let host = canonical_host(address)?;
    (!visited.allows(&host)).then_some(threat)
}

/// The address of the page a warning's "Visit this site anyway" posts to.
const PROCEED: &str = "sid://warning/proceed";

/// The answer to that post: the site is let through from now on, and the page it was headed
/// to opens in place of the warning. None for any other address. A post that does not carry
/// the form token of Sid's own pages, or an address that is not a web address, gets nothing.
pub(crate) fn proceed(visited: &Visited, url: &str, form: Option<&str>) -> Option<InternalPage> {
    let path = url.split(['?', '#']).next()?.trim_end_matches('/');
    if path != PROCEED {
        return None;
    }
    let site = form.and_then(|form| {
        let (_, address) =
            url::form_urlencoded::parse(form.as_bytes()).find(|(name, _)| name == "address")?;
        let address = web_address(&address)?;
        let host = canonical_host(&address)?;
        Some((address, host))
    });
    let Some((address, host)) = site else {
        return Some(page(
            403,
            "<p>Open the warning page again to go on to the site.</p>".into(),
        ));
    };
    visited.allow(&host);
    let address = escape(&address);
    Some(page(
        200,
        format!(
            r#"<meta http-equiv="refresh" content="0;url={address}"><p><a href="{address}">Continue to {}</a></p>"#,
            escape(&host)
        ),
    ))
}

fn page(status: i32, body: String) -> InternalPage {
    InternalPage {
        status,
        mime: "text/html".into(),
        body: format!(r#"<!doctype html><meta charset="utf-8"><title>Sid</title>{body}"#)
            .into_bytes(),
        redirect: None,
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use browser_core::{
        EngineEvent, Threat, ThreatList, ThreatSource, warning_address, warning_address_from,
    };

    use super::{LIST, Visited, Warns, escape, install, proceed, stops_navigation, verdict};
    use crate::client::Events;

    fn list() -> ThreatList {
        ThreatList::from_feeds([
            ("http://phish.example/\n", Threat::Phishing),
            ("http://files.example/bin/x.exe\n", Threat::Malware),
        ])
    }

    #[test]
    fn web_risk_warning_requires_a_current_confirmation_in_the_same_context() {
        let page = "https://page.example/sign-in";
        let threat = Threat::Phishing;
        let source = ThreatSource::WebRisk { expires_at: 200 };
        let warning = warning_address_from(page, threat, source);
        let forged = warning_address_from(page, threat, ThreatSource::WebRisk { expires_at: 201 });
        let visited = Visited::default();
        assert!(!visited.can_render_warning(&warning, 100));
        visited.remember_web_risk(page, threat, 200, 100);
        assert!(visited.can_render_warning(&warning, 199));
        assert!(!visited.can_render_warning(&warning, 200));
        assert!(!visited.can_render_warning(&forged, 100));
        assert!(!Visited::default().can_render_warning(&warning, 100));
        assert!(visited.can_render_warning(&warning_address(page, threat), 300));
    }

    #[test]
    fn a_site_the_person_visits_anyway_is_let_through_by_host() {
        let list = list();
        let visited = Visited::default();
        assert_eq!(
            verdict(&list, &visited, "https://phish.example/login"),
            Some(Threat::Phishing)
        );
        assert_eq!(
            verdict(&list, &visited, "http://files.example/bin/x.exe"),
            Some(Threat::Malware)
        );
        assert_eq!(verdict(&list, &visited, "https://fine.example/"), None);
        assert_eq!(
            verdict(&list, &visited, "sid://warning?threat=phishing"),
            None
        );
        visited.allow("phish.example");
        assert_eq!(
            verdict(&list, &visited, "https://Phish.Example./login"),
            None
        );
        assert_eq!(verdict(&list, &visited, "http://phish.example:8080/"), None);
        // Another site is still warned about, and the sites of one storage are its own.
        assert_eq!(
            verdict(&list, &visited, "http://files.example/bin/x.exe"),
            Some(Threat::Malware)
        );
        assert_eq!(
            verdict(&list, &Visited::default(), "https://phish.example/login"),
            Some(Threat::Phishing)
        );
    }

    #[test]
    fn visiting_anyway_needs_the_form_of_the_warning_page() {
        let visited = Visited::default();
        assert!(proceed(&visited, "sid://settings/privacy", None).is_none());
        assert!(proceed(&visited, "sid://warning?threat=malware", None).is_none());
        // A request without the token Sid's pages carry (the engine gives no form for it).
        let refused = proceed(&visited, "sid://warning/proceed", None).unwrap();
        assert_eq!(refused.status, 403);
        assert!(!visited.allows("evil.example"));
        // A form that is not about a web address.
        let form = "sid_form_token=ab&address=javascript%3Aalert(1)";
        assert_eq!(
            proceed(&visited, "sid://warning/proceed", Some(form))
                .unwrap()
                .status,
            403
        );
        let form = "sid_form_token=ab";
        assert_eq!(
            proceed(&visited, "sid://warning/proceed", Some(form))
                .unwrap()
                .status,
            403
        );
        assert!(!visited.allows("javascript"));

        let form = "sid_form_token=ab&address=https%3A%2F%2FEvil.example%2Fa%3Fb%3D1%26c%3D%22";
        let page = proceed(&visited, "sid://warning/proceed", Some(form)).unwrap();
        assert!(visited.allows("evil.example"));
        assert_eq!(page.status, 200);
        let body = String::from_utf8(page.body).unwrap();
        assert!(
            body.contains(r#"content="0;url=https://evil.example/a?b=1&amp;c=%22">"#),
            "{body}"
        );
        assert!(body.contains(
            r#"<a href="https://evil.example/a?b=1&amp;c=%22">Continue to evil.example</a>"#
        ));
        assert!(page.redirect.is_none());
    }

    #[test]
    fn only_the_page_a_tab_opens_is_stopped_and_only_once_a_list_is_at_work() {
        let mut tabs = browser_core::Tabs::default();
        let tab = tabs.open("https://example.org/".into());
        let (sender, events) = std::sync::mpsc::channel();
        let page = Events::new(tab, sender, Default::default(), Default::default());
        let (warns, visited) = (Warns::default(), Visited::default());
        let phish = "https://phish.example/login";

        // This is the one test that puts a list to work: the list is the app's.
        *LIST.write().unwrap() = None;
        assert!(!stops_navigation(&page, &warns, &visited, true, phish));
        install(list());
        // A frame is let through, as is every other request: only a page a tab opens is asked.
        assert!(!stops_navigation(&page, &warns, &visited, false, phish));
        assert!(events.try_recv().is_err());
        assert!(stops_navigation(&page, &warns, &visited, true, phish));
        match events.try_recv() {
            Ok(EngineEvent::Dangerous {
                tab: stopped,
                address,
                threat,
                source: browser_core::ThreatSource::PublicFeeds,
            }) => assert_eq!(
                (stopped, address.as_str(), threat),
                (tab, phish, Threat::Phishing)
            ),
            other => panic!("the tab is told: {other:?}"),
        }
        for address in [
            "sid://warning?threat=phishing&host=phish.example",
            "sid://settings",
            "about:blank",
            "file:///phish.example/",
            "http://localhost:3000/",
            "http://192.168.1.2/",
            "https://fine.example/",
        ] {
            assert!(
                !stops_navigation(&page, &warns, &visited, true, address),
                "{address}"
            );
        }
        assert!(events.try_recv().is_err());
        // Turned off in the profile, and chosen to be visited.
        warns.set(false);
        assert!(!stops_navigation(&page, &warns, &visited, true, phish));
        warns.set(true);
        visited.allow("phish.example");
        assert!(!stops_navigation(&page, &warns, &visited, true, phish));
        assert!(events.try_recv().is_err());
        *LIST.write().unwrap() = None;
    }

    #[test]
    fn text_in_a_page_is_escaped() {
        assert_eq!(
            escape(r#"<a href="x">&'"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }
}
