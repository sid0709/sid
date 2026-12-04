use cef::*;

use super::{Shields, text};

pub(super) fn handler(
    settings: &Shields,
    browser: Option<&mut Browser>,
    request: &Request,
    initiator: Option<&CefString>,
) -> Option<ResourceRequestHandler> {
    let settings = settings.read().unwrap_or_else(|error| error.into_inner());
    if !settings.enabled || request.resource_type() == ResourceType::MAIN_FRAME {
        return None;
    }
    let page = browser
        .and_then(|browser| browser.main_frame())
        .map(|frame| text(frame.url()))
        .filter(|address| !address.is_empty())
        .or_else(|| initiator.map(ToString::to_string))?;
    if settings.allows(&page) {
        return None;
    }
    let method = text(request.method()).to_ascii_lowercase();
    let kind = request_kind(request.resource_type());
    crate::shields::blocks(&text(request.url()), &page, kind, &method).then(Block::new)
}

wrap_resource_request_handler! {
    struct Block {}
    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            _request: Option<&mut Request>, _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            ReturnValue::CANCEL
        }
    }
}

fn request_kind(kind: ResourceType) -> &'static str {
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
        ResourceType::PING | ResourceType::CSP_REPORT => "ping",
        _ => "other",
    }
}
