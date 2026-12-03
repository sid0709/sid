mod context_menu;

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod keyboard;

use std::sync::mpsc::Sender;

use browser_core::{EngineEvent, Navigation, TabId, navigation_address};
use cef::*;

#[derive(Clone)]
struct Events {
    id: TabId,
    sender: Sender<EngineEvent>,
}

impl Events {
    fn send(&self, event: EngineEvent) {
        let _ = self.sender.send(event);
    }
}

#[cfg(target_os = "linux")]
type RenderState = crate::offscreen::RenderState;
#[cfg(not(target_os = "linux"))]
type RenderState = ();

pub(crate) fn new(
    id: TabId,
    sender: Sender<EngineEvent>,
    requests: Option<RequestHandler>,
    downloads: crate::downloads::Downloads,
    #[cfg(target_os = "linux")] render: RenderState,
) -> Client {
    #[cfg(not(target_os = "linux"))]
    let render = ();
    ClientHandlers::new(Events { id, sender }, render, requests, downloads)
}

wrap_client! {
    struct ClientHandlers {
        events: Events,
        render: RenderState,
        requests: Option<RequestHandler>,
        downloads: crate::downloads::Downloads,
    }
    impl Client {
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(context_menu::new(self.events.clone()))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(crate::downloads::handler(self.downloads.clone()))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(Display::new(self.events.clone()))
        }

        #[cfg(any(target_os = "windows", target_os = "macos"))]
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(keyboard::new(self.events.clone()))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            self.requests.clone()
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(Loading::new(self.events.clone()))
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(Lifespan::new(self.events.clone()))
        }

        fn render_handler(&self) -> Option<RenderHandler> {
            #[cfg(target_os = "linux")]
            return Some(crate::offscreen::handler(self.render.clone()));
            #[cfg(not(target_os = "linux"))]
            None
        }
    }
}

wrap_display_handler! {
    struct Display { events: Events }
    impl DisplayHandler {
        fn on_address_change(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
            if frame.is_some_and(|frame| frame.is_main() == 1) && let Some(url) = url {
                self.events.send(EngineEvent::Address(self.events.id, url.to_string()));
            }
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let Some(title) = title {
                self.events.send(EngineEvent::Title(self.events.id, title.to_string()));
            }
        }
    }
}

wrap_load_handler! {
    struct Loading { events: Events }
    impl LoadHandler {
        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error: Errorcode,
            _message: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            if error != Errorcode::ABORTED
                && frame.is_some_and(|frame| frame.is_main() == 1)
                && failed_url.is_some_and(|url| url.to_string().starts_with("sid://"))
            {
                eprintln!("SID: Chromium could not load a built-in page ({:?})", error.get_raw());
            }
        }

        fn on_loading_state_change(&self, _browser: Option<&mut Browser>, loading: i32, back: i32, forward: i32) {
            self.events.send(EngineEvent::Navigation(self.events.id, Navigation {
                loading: loading != 0, can_go_back: back != 0, can_go_forward: forward != 0,
            }));
        }
    }
}

wrap_life_span_handler! {
    struct Lifespan { events: Events }
    impl LifeSpanHandler {
        fn on_before_popup(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            _popup_id: i32, url: Option<&CefString>, _name: Option<&CefString>,
            _disposition: WindowOpenDisposition, gesture: i32, _features: Option<&PopupFeatures>,
            _info: Option<&mut WindowInfo>, _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>, _extra: Option<&mut Option<DictionaryValue>>,
            _no_js: Option<&mut i32>
        ) -> i32 {
            let target = url.and_then(|url| {
                if gesture != 0 {
                    navigation_address(&url.to_string())
                } else if popups_allowed(browser, frame) {
                    browser_core::web_address(&url.to_string())
                } else {
                    None
                }
            });
            if let Some(url) = target {
                self.events.send(EngineEvent::OpenTab(self.events.id, url));
            }
            1
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            self.events.send(EngineEvent::Closed(self.events.id));
        }
    }
}

fn popups_allowed(browser: Option<&mut Browser>, frame: Option<&mut Frame>) -> bool {
    let Some(browser) = browser else {
        return false;
    };
    let Some(context) = browser.host().and_then(|host| host.request_context()) else {
        return false;
    };
    let (Some(frame), Some(main)) = (frame, browser.main_frame()) else {
        return false;
    };
    let requesting_url = CefString::from(&frame.url());
    let top_level_url = CefString::from(&main.url());
    if browser_core::web_address(&top_level_url.to_string()).is_none() {
        return false;
    }
    context.content_setting(
        Some(&requesting_url),
        Some(&top_level_url),
        ContentSettingTypes::POPUPS,
    ) == ContentSettingValues::ALLOW
}
