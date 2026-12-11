//! What each page's requests go through on Chromium's IO thread: the HTTPS upgrade of the
//! page itself, and the blocker over everything it asks for.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use cef::*;

use super::{SchemeRoutes, https::HttpsPolicy, text};
use crate::threats::NavigationReporter;

/// What a page asked for since it began, and how much of it the blocker stopped.
#[derive(Default)]
pub(crate) struct PageCounts {
    blocked: AtomicU32,
    requests: AtomicU32,
}

impl PageCounts {
    /// The requests stopped, and those made.
    pub(crate) fn read(&self) -> (u32, u32) {
        (
            self.blocked.load(Ordering::Relaxed),
            self.requests.load(Ordering::Relaxed),
        )
    }

    fn restart(&self) {
        self.blocked.store(0, Ordering::Relaxed);
        self.requests.store(0, Ordering::Relaxed);
    }
}

/// How one page's requests are treated.
#[derive(Clone)]
pub(crate) struct PageRules {
    pub(crate) https: Arc<HttpsPolicy>,
    /// The HTTPS address the page's last load was asked for at in place of its HTTP one.
    pub(crate) upgraded: Arc<Mutex<Option<String>>>,
    /// The style rules the window's pages get as they load.
    pub(crate) styles: Arc<crate::page_styles::PageStyles>,
    /// The user agent the profile's requests carry; empty, Sid's own.
    pub(crate) user_agent: Arc<std::sync::RwLock<String>>,
    /// The page's profile blocks ads and trackers.
    pub(crate) blocks_ads: Arc<AtomicBool>,
    pub(crate) counts: Arc<PageCounts>,
    /// What the profile's blocker has stopped since the app last asked; a private page is given
    /// one that is never read.
    pub(crate) tally: Arc<crate::shields::ShieldTally>,
    /// The Web Store's install button says Sid's name on this page (`Events::store_words`).
    pub(crate) store_words: Arc<AtomicBool>,
}

impl PageRules {
    fn record_upgrade(&self, address: Option<url::Url>) {
        if let Ok(mut upgraded) = self.upgraded.lock() {
            *upgraded = address.map(String::from);
        }
    }
}

type ThreatNavigation = (NavigationReporter, Arc<SchemeRoutes>);

pub(super) fn handler(
    rules: PageRules,
    initiator: Option<String>,
    navigation: Option<ThreatNavigation>,
) -> ResourceRequestHandler {
    Requests::new(rules, initiator, navigation)
}

/// The blocker for the requests no page made, a service worker's for instance.
pub(crate) fn worker_handler() -> ResourceRequestHandler {
    WorkerRequests::new()
}

wrap_resource_request_handler! {
    struct Requests { rules: PageRules, initiator: Option<String>, navigation: Option<ThreatNavigation> }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self, browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            request: Option<&mut Request>, callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(request) = request else {
                return ReturnValue::CONTINUE;
            };
            if let Ok(agent) = self.rules.user_agent.read()
                && !agent.is_empty()
            {
                request.set_header_by_name(
                    Some(&CefString::from("User-Agent")),
                    Some(&CefString::from(agent.as_str())),
                    1,
                );
            }
            let kind = request.resource_type();
            if is_page(kind) {
                // A new page: its counts start again.
                self.rules.counts.restart();
                let address = text(request.url());
                let upgrade = self.rules.https.upgrade(&address);
                if let Some(address) = &upgrade {
                    request.set_url(Some(&CefString::from(address.as_str())));
                }
                self.rules.record_upgrade(upgrade);
                if kind == ResourceType::MAIN_FRAME
                    && let (Some((navigation, routes)), Some(provider), Some(callback)) =
                        (&self.navigation, &self.rules.https.web_risk, callback)
                {
                    return navigation.check(provider, &self.rules.https.warns, routes.visited(), callback, address);
                }
                return ReturnValue::CONTINUE;
            }
            self.rules.counts.requests.fetch_add(1, Ordering::Relaxed);
            self.rules.tally.request();
            let Some(browser) = browser else {
                return ReturnValue::CONTINUE;
            };
            if !self.rules.blocks_ads.load(Ordering::Relaxed) {
                return ReturnValue::CONTINUE;
            }
            let page = browser
                .main_frame()
                .map(|frame| text(frame.url()))
                .filter(|address| !address.is_empty())
                .or_else(|| self.initiator.clone())
                .unwrap_or_default();
            if stops(request, kind, &page) {
                self.rules.counts.blocked.fetch_add(1, Ordering::Relaxed);
                self.rules.tally.stopped(&text(request.url()));
                return ReturnValue::CANCEL;
            }
            ReturnValue::CONTINUE
        }

        // A Web Store page's HTML says Sid's name on its install button as it arrives
        // (`extensions/store_labels.rs`).
        fn resource_response_filter(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            request: Option<&mut Request>, response: Option<&mut Response>,
        ) -> Option<ResponseFilter> {
            let (request, response) = (request?, response?);
            if request.resource_type() != ResourceType::MAIN_FRAME
                || !self.rules.store_words.load(Ordering::Relaxed)
                || !text(response.mime_type()).eq_ignore_ascii_case("text/html")
                || !crate::extensions::is_store_address(&text(request.url()))
            {
                return None;
            }
            Some(crate::extensions::store_labels::filter())
        }

        fn on_resource_redirect(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            request: Option<&mut Request>, _response: Option<&mut Response>, new_url: Option<&mut CefString>,
        ) {
            if request.is_some_and(|request| is_page(request.resource_type()))
                && let Some(new_url) = new_url
                && let Some(address) = self.rules.https.upgrade(&new_url.to_string())
            {
                *new_url = CefString::from(address.as_str());
                self.rules.record_upgrade(Some(address));
            }
        }
    }
}

wrap_resource_request_handler! {
    struct WorkerRequests {}

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            request: Option<&mut Request>, _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(request) = request else {
                return ReturnValue::CONTINUE;
            };
            let kind = request.resource_type();
            if is_page(kind) {
                return ReturnValue::CONTINUE;
            }
            // With no page, the site the worker belongs to stands for it.
            let mut page = text(request.referrer_url());
            if page.is_empty() {
                page = text(request.url());
            }
            if stops(request, kind, &page) {
                ReturnValue::CANCEL
            } else {
                ReturnValue::CONTINUE
            }
        }
    }
}

fn stops(request: &Request, kind: ResourceType, page: &str) -> bool {
    let address = text(request.url());
    let method = text(request.method()).to_ascii_lowercase();
    crate::shields::blocks(&address, page, request_kind(kind, &address), &method)
}

fn is_page(kind: ResourceType) -> bool {
    matches!(
        kind,
        ResourceType::MAIN_FRAME | ResourceType::NAVIGATION_PRELOAD_MAIN_FRAME
    )
}

/// The blocker's name for a kind of request, from Chromium's.
fn request_kind(kind: ResourceType, address: &str) -> &'static str {
    if address.starts_with("ws") {
        return "websocket";
    }
    match kind {
        ResourceType::SUB_FRAME | ResourceType::NAVIGATION_PRELOAD_SUB_FRAME => "sub_frame",
        ResourceType::STYLESHEET => "stylesheet",
        ResourceType::SCRIPT
        | ResourceType::WORKER
        | ResourceType::SHARED_WORKER
        | ResourceType::SERVICE_WORKER => "script",
        ResourceType::IMAGE | ResourceType::FAVICON => "image",
        ResourceType::FONT_RESOURCE => "font",
        ResourceType::OBJECT | ResourceType::PLUGIN_RESOURCE => "object",
        ResourceType::MEDIA => "media",
        ResourceType::XHR => "xmlhttprequest",
        ResourceType::PING => "ping",
        ResourceType::CSP_REPORT => "csp_report",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use cef::ResourceType;

    use super::request_kind;

    #[test]
    fn requests_are_named_as_the_blocker_knows_them() {
        assert_eq!(
            request_kind(ResourceType::XHR, "wss://example.org/"),
            "websocket"
        );
        assert_eq!(
            request_kind(ResourceType::SERVICE_WORKER, "https://example.org/"),
            "script"
        );
        assert_eq!(
            request_kind(ResourceType::CSP_REPORT, "https://example.org/"),
            "csp_report"
        );
    }
}
