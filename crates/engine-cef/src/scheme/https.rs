use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use cef::*;

pub(super) fn handler(enabled: Arc<AtomicBool>) -> ResourceRequestHandler {
    Upgrade::new(enabled)
}

wrap_resource_request_handler! {
    struct Upgrade { enabled: Arc<AtomicBool> }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            request: Option<&mut Request>, _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            if self.enabled.load(Ordering::Relaxed)
                && let Some(request) = request
                && let Some(url) = upgrade(&super::text(request.url()))
            {
                request.set_url(Some(&CefString::from(url.as_str())));
            }
            ReturnValue::CONTINUE
        }

        fn on_resource_redirect(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            _request: Option<&mut Request>, _response: Option<&mut Response>, new_url: Option<&mut CefString>,
        ) {
            if self.enabled.load(Ordering::Relaxed)
                && let Some(new_url) = new_url
                && let Some(url) = upgrade(&new_url.to_string())
            {
                *new_url = CefString::from(url.as_str());
            }
        }
    }
}

fn upgrade(raw: &str) -> Option<url::Url> {
    let mut target = url::Url::parse(raw).ok()?;
    if target.scheme() != "http" {
        return None;
    }
    let local = match target.host()? {
        url::Host::Domain(host) => host.eq_ignore_ascii_case("localhost"),
        url::Host::Ipv4(host) => host.is_loopback(),
        url::Host::Ipv6(host) => host.is_loopback(),
    };
    if local {
        return None;
    }
    target.set_scheme("https").ok()?;
    Some(target)
}
