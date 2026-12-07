//! Developer Tools docked beside a page.
//!
//! CEF 156 cannot dock them: `ShowDevTools` always goes through Chromium's `DevToolsWindow`, which
//! makes a window of its own, and a parent view is not honoured for it on a Mac. So the front-end
//! Chromium bundles (`devtools://devtools/bundled/devtools_app.html`) is shown as an ordinary CEF
//! browser in a view of Sid's own, and its messages are carried between it and the page through
//! the page's in-process DevTools session (`SendDevToolsMessage`, `DevToolsMessageObserver`), so
//! that no debugging port is ever opened. `frontend.js` runs first in the front-end's renderer and
//! hands its host calls to `sidInspectorSend`; `protocol` is the browser side of that.

pub(crate) mod log;
mod protocol;
mod renderer;

pub(crate) use renderer::render_handler;

use std::{
    cell::Cell,
    io,
    rc::Rc,
    time::{Duration, Instant},
};

use browser_core::EngineEvent;
use cef::*;

use crate::{
    client::Events,
    devtools::{DevToolsPanel, is_frontend},
};

const MESSAGE: &str = "Sid.Inspector";
const EXTRA: &str = "sid.inspector";

/// How long the front-end may take to show itself before it is given up for Chromium's own
/// window (a cold start of the bundled front-end takes a few seconds).
const STALL: Duration = Duration::from_secs(20);

pub(crate) struct Inspector {
    protocol: Rc<protocol::Connection>,
    /// The page's window events: the keys of the window are taken in the front-end too.
    events: Events,
    registration: Option<Registration>,
    /// The front-end, once it has a view to be in.
    browser: Option<Browser>,
    started: Option<Instant>,
    panel: DevToolsPanel,
    closing: bool,
}

impl Inspector {
    /// Connects to the page's session. The front-end has no browser yet (`start` makes it), so
    /// that the element under the pointer can be looked up before the page gives room to it.
    pub(crate) fn new(
        target: &BrowserHost,
        ids: Rc<Cell<i32>>,
        events: Events,
        panel: DevToolsPanel,
    ) -> io::Result<Self> {
        let protocol = Rc::new(protocol::Connection::new(
            target.clone(),
            ids,
            events.clone(),
        ));
        let mut observer = protocol::observer(&protocol);
        let registration = target
            .add_dev_tools_message_observer(Some(&mut observer))
            .ok_or_else(|| io::Error::other("Chromium could not connect to Developer Tools"))?;
        log::line(&format!("opened on the {} panel", panel.id()));
        Ok(Self {
            protocol,
            events,
            registration: Some(registration),
            browser: None,
            started: None,
            panel,
            closing: false,
        })
    }

    /// Makes the front-end's browser in `window`. The settings are not optional for Chromium:
    /// a call without them is refused and gives no browser, which is why Inspect once did
    /// nothing.
    pub(crate) fn start(&mut self, target: &BrowserHost, window: &WindowInfo) -> io::Result<()> {
        if self.browser.is_some() || self.closing {
            return Ok(());
        }
        let mut client = Frontend::new(self.protocol.clone(), self.events.clone(), Rc::default());
        let mut extra = dictionary_value_create()
            .ok_or_else(|| io::Error::other("Chromium could not configure Developer Tools"))?;
        extra.set_bool(Some(&CefString::from(EXTRA)), 1);
        let settings = BrowserSettings::default();
        let address = self.panel.address();
        let browser = browser_host_create_browser_sync(
            Some(window),
            Some(&mut client),
            Some(&CefString::from(address.as_str())),
            Some(&settings),
            Some(&mut extra),
            target.request_context().as_mut(),
        )
        .ok_or_else(|| {
            log::line("Chromium could not make the front-end's browser");
            io::Error::other("Chromium could not create the Developer Tools pane")
        })?;
        log::line(&format!("the front-end's browser is made ({address})"));
        self.browser = Some(browser);
        self.started = Some(Instant::now());
        Ok(())
    }

    /// Why the tools are better given up than left blank, when they are: the front-end was made
    /// long ago and has not shown itself (the page it loads from Chromium did not come up), or it
    /// has shown itself and asked, and the page never answered (it is not joined to the page).
    pub(crate) fn stalled(&self) -> Option<&'static str> {
        if self.closing {
            return None;
        }
        if !self.protocol.is_ready() && self.started.is_some_and(|at| at.elapsed() > STALL) {
            return Some("the front-end never said it was ready");
        }
        self.protocol
            .silent()
            .then_some("the page never answered the front-end")
    }

    /// Selects the element at a point of the page.
    pub(crate) fn inspect(&self, x: i32, y: i32) {
        self.protocol.inspect(x, y);
    }

    /// Brings a panel of the front-end up, once it is running.
    pub(crate) fn show_panel(&mut self, panel: DevToolsPanel) {
        if self.panel != panel {
            self.panel = panel;
            self.protocol
                .run(&format!("globalThis.sidShowPanel?.('{}');", panel.id()));
        }
    }

    /// The front-end's own toggle for picking an element from the page.
    pub(crate) fn pick_element(&self) {
        self.protocol.run("globalThis.sidPickElement?.();");
    }

    pub(crate) fn focus(&self) {
        if let Some(host) = self.host() {
            host.set_focus(1);
        }
    }

    pub(crate) fn host(&self) -> Option<BrowserHost> {
        if self.closing || self.is_closed() {
            return None;
        }
        self.browser.as_ref().and_then(Browser::host)
    }

    /// Whether the front-end has no browser (not made yet, or Chromium has closed it).
    pub(crate) fn is_closed(&self) -> bool {
        self.browser
            .as_ref()
            .is_none_or(|browser| browser.is_valid() == 0)
    }

    /// Whether a browser was made that Chromium has not finished closing.
    pub(crate) fn has_browser(&self) -> bool {
        self.browser
            .as_ref()
            .is_some_and(|browser| browser.is_valid() != 0)
    }

    /// Whether the front-end asked to be closed (its own button, its keys) or its process ended.
    pub(crate) fn should_close(&self) -> bool {
        self.protocol.close_requested.get()
    }

    /// Ends the session and closes the front-end. `detach` takes the browser's view out of the
    /// window first, since closing a view that has a parent can close that parent too.
    pub(crate) fn close(&mut self, detach: impl FnOnce(&BrowserHost)) {
        let host = self.host();
        self.closing = true;
        self.protocol.disconnect();
        self.registration.take();
        if let Some(host) = host {
            detach(&host);
            host.close_browser(1);
        }
    }
}

impl Drop for Inspector {
    fn drop(&mut self) {
        self.protocol.disconnect();
    }
}

fn frontend_frame(frame: &Frame) -> bool {
    frame.is_main() != 0 && is_frontend(&CefString::from(&frame.url()).to_string())
}

wrap_client! {
    struct Frontend { protocol: Rc<protocol::Connection>, events: Events, console: Rc<Cell<u32>> }

    impl Client {
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(FrontendNavigation::new(self.protocol.clone()))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(FrontendDisplay::new(self.console.clone()))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(FrontendLoad::new())
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(FrontendKeys::new(self.events.clone()))
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(FrontendLifeSpan::new(self.protocol.clone()))
        }

        fn on_process_message_received(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
            source: ProcessId, message: Option<&mut ProcessMessage>,
        ) -> i32 {
            if source != ProcessId::RENDERER {
                return 0;
            }
            let (Some(frame), Some(message)) = (frame, message) else { return 0; };
            if CefString::from(&message.name()).to_string() != MESSAGE || !frontend_frame(frame) {
                return 0;
            }
            if let Some(args) = message.argument_list() {
                let payload = CefString::from(&args.string(0)).to_string();
                match payload.as_str() {
                    "close" => self.protocol.close_requested.set(true),
                    "ready" => self.protocol.ready(frame.clone()),
                    other => {
                        if let Some(address) = other.strip_prefix("open:") {
                            self.protocol.open_tab(address);
                        } else if let Some(text) = other.strip_prefix("log:") {
                            log::line(&format!("front-end: {text}"));
                        } else {
                            self.protocol.send(frame.clone(), other);
                        }
                    }
                }
            }
            1
        }
    }
}

/// How many console lines of the front-end are written to the log.
const CONSOLE_LINES: u32 = 30;

wrap_display_handler! {
    struct FrontendDisplay { shown: Rc<Cell<u32>> }

    impl DisplayHandler {
        // The front-end's own warnings and errors say why it is blank when it is.
        fn on_console_message(
            &self, _browser: Option<&mut Browser>, level: LogSeverity, message: Option<&CefString>,
            source: Option<&CefString>, line: i32,
        ) -> i32 {
            if matches!(level, LogSeverity::WARNING | LogSeverity::ERROR | LogSeverity::FATAL)
                && self.shown.get() < CONSOLE_LINES
            {
                self.shown.set(self.shown.get() + 1);
                let text = message.map(ToString::to_string).unwrap_or_default();
                let source = source.map(ToString::to_string).unwrap_or_default();
                log::line(&format!("console {level:?}: {text} ({source}:{line})"));
            }
            0
        }
    }
}

wrap_load_handler! {
    struct FrontendLoad {}

    impl LoadHandler {
        fn on_load_start(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _transition: TransitionType,
        ) {
            if frame.is_some_and(|frame| frame.is_main() != 0) {
                log::line("the front-end starts to load");
            }
        }

        fn on_load_end(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, status: i32,
        ) {
            if frame.is_some_and(|frame| frame.is_main() != 0) {
                log::line(&format!("the front-end finished loading (status {status})"));
            }
        }

        fn on_load_error(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, error: Errorcode,
            message: Option<&CefString>, failed_url: Option<&CefString>,
        ) {
            if frame.is_some_and(|frame| frame.is_main() != 0) {
                log::line(&format!(
                    "the front-end failed to load: {error:?} {} {}",
                    message.map(ToString::to_string).unwrap_or_default(),
                    failed_url.map(ToString::to_string).unwrap_or_default()
                ));
            }
        }
    }
}

wrap_request_handler! {
    struct FrontendNavigation { protocol: Rc<protocol::Connection> }

    impl RequestHandler {
        fn on_before_browse(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            request: Option<&mut Request>, _gesture: i32, _redirect: i32,
        ) -> i32 {
            // Nothing else is shown in this view: a link in the front-end opens in a tab.
            i32::from(request.is_none_or(|request| !is_frontend(&CefString::from(&request.url()).to_string())))
        }

        fn on_render_process_terminated(
            &self, _browser: Option<&mut Browser>, _status: TerminationStatus,
            _code: i32, _message: Option<&CefString>,
        ) {
            self.protocol.close_requested.set(true);
        }
    }
}

wrap_keyboard_handler! {
    struct FrontendKeys { events: Events }

    impl KeyboardHandler {
        // The commands of the window around the tools (new tab, the address, the tools' own
        // key) work while the tools have the keyboard; the rest of the keys are the tools'.
        fn on_pre_key_event(
            &self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>,
            _os_event: crate::client::keyboard::NativeKeyEvent<'_>, _is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            let Some(event) = event else { return 0 };
            let Some(shortcut) = crate::client::keyboard::shortcut(event, false, cfg!(target_os = "macos"))
                .filter(|shortcut| crate::client::keyboard::forwarded_from_devtools(*shortcut))
            else {
                return 0;
            };
            self.events.send(EngineEvent::Shortcut(self.events.id(), shortcut));
            1
        }
    }
}

wrap_life_span_handler! {
    struct FrontendLifeSpan { protocol: Rc<protocol::Connection> }

    impl LifeSpanHandler {
        // The front-end opens no windows: Chromium would make one outside Sid's own.
        fn on_before_popup(
            &self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>,
            _popup_id: i32, _target_url: Option<&CefString>, _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition, _user_gesture: i32,
            _popup_features: Option<&PopupFeatures>, _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>, _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>, _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            1
        }

        // The front-end closing itself (`window.close()`) must not close the window it is in:
        // the pane is taken down by the page that owns it.
        fn do_close(&self, _browser: Option<&mut Browser>) -> i32 {
            self.protocol.close_requested.set(true);
            1
        }
    }
}
