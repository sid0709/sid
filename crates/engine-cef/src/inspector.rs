mod protocol;
mod renderer;

pub(crate) use renderer::render_handler;

use std::{cell::Cell, io, rc::Rc};

use cef::*;

const URL: &str = "devtools://devtools/bundled/devtools_app.html";
const MESSAGE: &str = "Sid.Inspector";
const EXTRA: &str = "sid.inspector";

pub(crate) struct Inspector {
    browser: Browser,
    protocol: Rc<protocol::Connection>,
    registration: Option<Registration>,
    closing: bool,
}

impl Inspector {
    pub(crate) fn open(
        target: &BrowserHost,
        window: &WindowInfo,
        ids: Rc<Cell<i32>>,
    ) -> io::Result<Self> {
        let protocol = Rc::new(protocol::Connection::new(target.clone(), ids));
        let mut observer = protocol::observer(&protocol);
        let registration = target
            .add_dev_tools_message_observer(Some(&mut observer))
            .ok_or_else(|| io::Error::other("Chromium could not connect to Developer Tools"))?;
        let mut client = Frontend::new(protocol.clone());
        let mut extra = dictionary_value_create()
            .ok_or_else(|| io::Error::other("Chromium could not configure Developer Tools"))?;
        extra.set_bool(Some(&CefString::from(EXTRA)), 1);
        let browser = browser_host_create_browser_sync(
            Some(window),
            Some(&mut client),
            Some(&CefString::from(URL)),
            None,
            Some(&mut extra),
            target.request_context().as_mut(),
        )
        .ok_or_else(|| io::Error::other("Chromium could not create the Developer Tools pane"))?;
        Ok(Self {
            browser,
            protocol,
            registration: Some(registration),
            closing: false,
        })
    }

    pub(crate) fn inspect(&self, x: i32, y: i32) {
        self.protocol.inspect(x, y);
        if let Some(host) = self.host() {
            host.set_focus(1);
        }
    }

    pub(crate) fn host(&self) -> Option<BrowserHost> {
        if self.closing || self.is_closed() {
            return None;
        }
        self.browser.host()
    }

    pub(crate) fn ready_for_layout(&self) -> bool {
        self.protocol.ready_for_layout()
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.browser.is_valid() == 0
    }

    pub(crate) fn should_close(&self) -> bool {
        self.protocol.close_requested.get()
    }

    pub(crate) fn close(&mut self) {
        let host = self.host();
        self.closing = true;
        self.protocol.disconnect();
        self.registration.take();
        if let Some(host) = host {
            crate::host::macos::detach_view(&host);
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
    frame.is_main() != 0 && CefString::from(&frame.url()).to_string() == URL
}

wrap_client! {
    struct Frontend { protocol: Rc<protocol::Connection> }

    impl Client {
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(FrontendNavigation::new(self.protocol.clone()))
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
                    _ => self.protocol.send(frame.clone(), &payload),
                }
            }
            1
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
            i32::from(request.is_none_or(|request| CefString::from(&request.url()).to_string() != URL))
        }

        fn on_render_process_terminated(
            &self, _browser: Option<&mut Browser>, _status: TerminationStatus,
            _code: i32, _message: Option<&CefString>,
        ) {
            self.protocol.close_requested.set(true);
        }
    }
}
