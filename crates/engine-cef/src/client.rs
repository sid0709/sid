mod command;
mod context_menu;
pub(crate) mod drops;
mod events;
mod favicon;
mod find;
mod navigation;
pub(crate) mod permissions;
mod popup;

pub(crate) use context_menu::is_extension_command;
pub(crate) use events::Events;
pub(crate) use navigation::{leaves_app, open_from_tab, render_terminated};

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub(crate) mod keyboard;
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use keyboard::set_custom_shortcuts;

/// Linux pages take their keys through the offscreen host, which has no table of the person's own
/// keys, so they are accepted and ignored there. This keeps the call in `desktop` free of `cfg`.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn set_custom_shortcuts(_custom: Vec<(browser_core::KeyChord, browser_core::BrowserShortcut)>) {
}

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use browser_core::{EngineEvent, Navigation, navigation_address};
use cef::*;

use crate::scheme::{InternalPages, PageRules, SchemeRoutes};

pub(crate) type PageRoute = (Arc<SchemeRoutes>, Arc<InternalPages>);

#[cfg(target_os = "linux")]
type RenderState = crate::offscreen::RenderState;
#[cfg(not(target_os = "linux"))]
type RenderState = ();

pub(crate) fn new(
    events: Events,
    route: Option<PageRoute>,
    downloads: crate::downloads::Downloads,
    accepts_focus: Arc<AtomicBool>,
    rules: PageRules,
    drops: drops::Drops,
    #[cfg(target_os = "linux")] render: RenderState,
) -> Client {
    #[cfg(not(target_os = "linux"))]
    let render = ();
    ClientHandlers::new(
        events,
        render,
        route,
        downloads,
        accepts_focus,
        rules,
        drops,
    )
}

wrap_client! {
    struct ClientHandlers {
        events: Events,
        render: RenderState,
        route: Option<PageRoute>,
        downloads: crate::downloads::Downloads,
        accepts_focus: Arc<AtomicBool>,
        rules: PageRules,
        drops: drops::Drops,
    }
    impl Client {
        // Called for pages of Chrome style only.
        fn command_handler(&self) -> Option<CommandHandler> {
            Some(command::new(self.events.clone()))
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(context_menu::new(self.events.clone()))
        }

        fn drag_handler(&self) -> Option<DragHandler> {
            Some(drops::handler(self.drops.clone()))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(crate::downloads::handler(self.downloads.clone()))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(Display::new(self.events.clone()))
        }

        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(permissions::handler(self.events.clone(), self.accepts_focus.clone()))
        }

        fn find_handler(&self) -> Option<FindHandler> {
            Some(find::new(self.events.clone()))
        }

        fn focus_handler(&self) -> Option<FocusHandler> {
            Some(PageFocus::new(self.accepts_focus.clone(), self.events.clone()))
        }

        #[cfg(any(target_os = "windows", target_os = "macos"))]
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(keyboard::new(self.events.clone()))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(match &self.route {
                Some((routes, _)) => routes.request_handler(self.rules.clone(), self.events.clone()),
                None => navigation::handler(self.events.clone()),
            })
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(Loading::new(
                self.events.clone(),
                self.rules.blocks_ads.clone(),
                self.rules.upgraded.clone(),
                self.rules.styles.clone(),
            ))
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(Lifespan::new(self.events.clone(), self.route.clone()))
        }

        fn render_handler(&self) -> Option<RenderHandler> {
            #[cfg(target_os = "linux")]
            return Some(crate::offscreen::handler(self.render.clone()));
            #[cfg(not(target_os = "linux"))]
            None
        }

        fn on_process_message_received(
            &self, browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            source: ProcessId, message: Option<&mut ProcessMessage>,
        ) -> i32 {
            match (browser, frame, message) {
                (Some(browser), Some(frame), Some(message)) if source == ProcessId::RENDERER => {
                    i32::from(crate::history_text::receive(browser, frame, message)
                        || crate::page_bridge::receive(browser, frame, message))
                }
                _ => 0,
            }
        }
    }
}

wrap_focus_handler! {
    struct PageFocus { accepts_focus: Arc<AtomicBool>, events: Events }

    impl FocusHandler {
        fn on_got_focus(&self, _browser: Option<&mut Browser>) {
            self.events.send(EngineEvent::Focused(self.events.id()));
        }

        fn on_set_focus(&self, _browser: Option<&mut Browser>, _source: FocusSource) -> i32 {
            i32::from(!self.accepts_focus.load(Ordering::Acquire))
        }
    }
}

wrap_display_handler! {
    struct Display { events: Events }
    impl DisplayHandler {
        fn on_favicon_urlchange(&self, browser: Option<&mut Browser>, icons: Option<&mut CefStringList>) {
            favicon::request(&self.events, browser, icons);
        }

        fn on_address_change(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
            if frame.is_some_and(|frame| frame.is_main() == 1) && let Some(url) = url {
                self.events.send(EngineEvent::Address(self.events.id(), url.to_string()));
            }
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let Some(title) = title {
                self.events.send(EngineEvent::Title(self.events.id(), title.to_string()));
            }
        }

        #[cfg(not(target_os = "macos"))]
        fn on_fullscreen_mode_change(&self, _browser: Option<&mut Browser>, fullscreen: i32) {
            self.events.send(EngineEvent::FullScreen(self.events.id(), fullscreen != 0));
        }

        // The engine's own scripts tell the diagnostics log what they did, by console lines that
        // begin with `__sid:` (`store_words.js`); those lines are theirs and the page's console
        // does not get them.
        fn on_console_message(
            &self, _browser: Option<&mut Browser>, _level: LogSeverity, message: Option<&CefString>,
            _source: Option<&CefString>, _line: i32,
        ) -> i32 {
            let Some(note) = message.map(ToString::to_string).and_then(|text| text.strip_prefix(SCRIPT_NOTE).map(str::to_owned)) else {
                return 0;
            };
            // A page can write such a line too: only a few are kept, so that it cannot fill the log.
            static KEPT: AtomicU32 = AtomicU32::new(0);
            if KEPT.fetch_add(1, Ordering::Relaxed) < 30 {
                crate::diagnostics::line("page", &note);
            }
            1
        }
    }
}

/// What an engine script's console line begins with to reach the diagnostics log.
const SCRIPT_NOTE: &str = "__sid:";

wrap_load_handler! {
    struct Loading {
        events: Events,
        blocks_ads: Arc<AtomicBool>,
        upgraded: Arc<std::sync::Mutex<Option<String>>>,
        styles: Arc<crate::page_styles::PageStyles>,
    }
    impl LoadHandler {
        fn on_load_start(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _transition: TransitionType) {
            let Some(frame) = frame.filter(|frame| frame.is_main() == 1) else {
                return;
            };
            let address = CefString::from(&frame.url()).to_string();
            // What ads leave on the page's site, hidden as the page starts; then the person's
            // own rules.
            let cosmetic = self
                .blocks_ads
                .load(Ordering::Relaxed)
                .then(|| crate::shields::cosmetic_script(&address))
                .flatten();
            // The Web Store's install button says Sid's name, in an ordinary page only.
            let store = self
                .events
                .store_words()
                .then(|| crate::extensions::store_words_script(&address))
                .flatten();
            if store.is_some() {
                crate::diagnostics::line("store", "the words script is injected at the start of the load");
            } else if crate::extensions::is_store_address(&address) {
                crate::diagnostics::line(
                    "store",
                    "a Store page, and its words are left alone (a private or guest window, or an agent works on it)",
                );
            }
            // Chromium's extension manager wears Sid's mark, not Chromium's logo.
            let manager = crate::extensions::manager_logo_script(&address);
            for script in cosmetic
                .into_iter()
                .chain(self.styles.script_for(&address))
                .chain(store.map(str::to_owned))
                .chain(manager.map(str::to_owned))
            {
                frame.execute_java_script(
                    Some(&CefString::from(script.as_str())),
                    Some(&CefString::from(address.as_str())),
                    0,
                );
            }
        }

        // The Web Store draws its page after it has loaded; the script that makes its install
        // button say Sid's name is given again, which does nothing when it is installed already
        // and installs it when the first one reached a document that was replaced since.
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            let Some(frame) = frame.filter(|frame| frame.is_main() == 1) else {
                return;
            };
            let address = CefString::from(&frame.url()).to_string();
            // Given again for a document that replaced the one the load started in.
            if let Some(script) = crate::extensions::manager_logo_script(&address) {
                frame.execute_java_script(
                    Some(&CefString::from(script)),
                    Some(&CefString::from(address.as_str())),
                    0,
                );
            }
            if self.events.store_words()
                && let Some(script) = crate::extensions::store_words_script(&address)
            {
                crate::diagnostics::line("store", "the words script is injected again at the end of the load");
                frame.execute_java_script(
                    Some(&CefString::from(script)),
                    Some(&CefString::from(address.as_str())),
                    0,
                );
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error: Errorcode,
            message: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            if error == Errorcode::ABORTED || frame.is_none_or(|frame| frame.is_main() != 1) {
                return;
            }
            if failed_url.is_some_and(|url| url.to_string().starts_with("sid://")) {
                eprintln!("SID: Chromium could not load a built-in page ({:?})", error.get_raw());
            } else {
                let reason = message
                    .map(ToString::to_string)
                    .filter(|message| !message.is_empty())
                    .unwrap_or_else(|| format!("Chromium error {:?}", error.get_raw()));
                self.events.send(EngineEvent::LoadFailed(self.events.id(), reason));
                if let Some(address) = failed_url
                    .and_then(|failed| crate::scheme::https_fallback(&self.upgraded, &failed.to_string()))
                {
                    self.events.send(EngineEvent::HttpsUnavailable {
                        tab: self.events.id(),
                        address,
                    });
                }
            }
        }

        fn on_loading_state_change(&self, _browser: Option<&mut Browser>, loading: i32, back: i32, forward: i32) {
            self.events.send(EngineEvent::Navigation(self.events.id(), Navigation {
                loading: loading != 0, can_go_back: back != 0, can_go_forward: forward != 0,
            }));
        }
    }
}

wrap_life_span_handler! {
    struct Lifespan { events: Events, route: Option<PageRoute> }
    impl LifeSpanHandler {
        fn on_before_popup(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            popup_id: i32, url: Option<&CefString>, _name: Option<&CefString>,
            disposition: WindowOpenDisposition, gesture: i32, _features: Option<&PopupFeatures>,
            info: Option<&mut WindowInfo>, client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>, _extra: Option<&mut Option<DictionaryValue>>,
            _no_js: Option<&mut i32>
        ) -> i32 {
            let mut browser = browser;
            let requested = url.map(ToString::to_string).unwrap_or_default();
            let allowed = gesture != 0 || popups_allowed(browser.as_deref_mut(), frame);
            // The style of the page that asks decides what its popup can be: a page in Chrome
            // style that is given the window of one in Alloy style takes Sid down (`popup.rs`).
            // A page whose style cannot be read is taken for one in Chrome style.
            let opener_style = browser
                .as_deref()
                .and_then(|browser| browser.host())
                .map_or(popup::Opener::Chrome, |host| popup::Opener::of(host.runtime_style()));
            // A web page, or a blank one a sign-in script fills in, is made as a page of
            // Sid's so that it keeps its opener.
            if allowed
                && popup::keeps_opener(&requested, opener_style, popup::chrome_popups())
                && let (Some(opener), Some(info), Some(client)) = (browser, info, client)
                && let Some((made_info, made_client)) = self.events.popups().open(
                    &self.events,
                    self.route.clone(),
                    (opener.identifier(), popup_id),
                    requested.clone(),
                    crate::popups::Wanted {
                        background: disposition == WindowOpenDisposition::NEW_BACKGROUND_TAB,
                        is_window: matches!(
                            disposition,
                            WindowOpenDisposition::NEW_POPUP | WindowOpenDisposition::NEW_WINDOW
                        ),
                    },
                    opener_style == popup::Opener::Chrome,
                )
            {
                // A page in Chrome style gets no window of ours: CEF makes its popup in the
                // opener's style.
                if let Some(made_info) = made_info {
                    *info = made_info;
                }
                *client = Some(made_client);
                return 0;
            }
            let target = if gesture != 0 {
                navigation_address(&requested)
            } else if allowed {
                browser_core::web_address(&requested)
            } else {
                None
            };
            if let Some(url) = target {
                self.events.send(EngineEvent::OpenTab(self.events.id(), url));
            }
            1
        }

        fn on_before_popup_aborted(&self, browser: Option<&mut Browser>, popup_id: i32) {
            if let Some(opener) = browser {
                self.events.popups().aborted((opener.identifier(), popup_id));
            }
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else {
                return;
            };
            if let Some((routes, pages)) = &self.route {
                routes.attach(browser, pages.clone());
            }
            self.events.popups().made(self.events.id(), browser);
        }

        // A page closed by its own script (a popup's `window.close()`) is let go of its window
        // first: CEF would otherwise ask the whole Sid window to close.
        #[cfg(target_os = "macos")]
        fn do_close(&self, browser: Option<&mut Browser>) -> i32 {
            if let Some(host) = browser.and_then(|browser| browser.host()) {
                crate::host::macos::detach_view(&host);
            }
            0
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let (Some(browser), Some((routes, _))) = (browser, &self.route) {
                routes.detach(browser);
            }
            self.events.send(EngineEvent::Closed(self.events.id()));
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
