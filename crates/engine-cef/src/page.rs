use browser_core::{EditCommand, NavigationCommand, navigation_address};
use cef::{Browser, BrowserHost, CefString, ImplBrowser, ImplBrowserHost, ImplFrame};

use crate::host::{PageHost, Viewport};

pub(crate) struct Page {
    browser: Browser,
    platform: PageHost,
    dev_tools: Option<crate::automation::DevTools>,
    closing: bool,
}

impl Page {
    pub(crate) fn new(browser: Browser, platform: PageHost) -> Self {
        Self {
            browser,
            platform,
            dev_tools: None,
            closing: false,
        }
    }

    pub(crate) fn host(&self) -> Option<BrowserHost> {
        (!self.closing).then(|| self.browser.host()).flatten()
    }

    pub(crate) fn agent_request(
        &mut self,
        request: crate::PageRequest,
        reply: std::sync::mpsc::Sender<crate::PageReply>,
    ) {
        if let Some(host) = self.host() {
            if self.dev_tools.is_none() {
                self.dev_tools = crate::automation::DevTools::attach(&host);
            }
            if let Some(dev_tools) = &self.dev_tools {
                dev_tools.send(&host, request, reply);
                return;
            }
        }
        let _ = reply.send(Err("The browser page is unavailable.".into()));
    }

    pub(crate) fn command(&self, command: NavigationCommand) -> bool {
        if self.closing {
            return false;
        }
        match command {
            NavigationCommand::Load(address) => {
                let (Some(address), Some(frame)) =
                    (navigation_address(&address), self.browser.main_frame())
                else {
                    return false;
                };
                frame.load_url(Some(&CefString::from(address.as_str())));
            }
            NavigationCommand::Back => self.browser.go_back(),
            NavigationCommand::Forward => self.browser.go_forward(),
            NavigationCommand::Reload => self.browser.reload(),
            NavigationCommand::Stop => self.browser.stop_load(),
            NavigationCommand::Print => {
                if let Some(host) = self.host() {
                    host.print();
                }
            }
            NavigationCommand::Edit(edit) => {
                let Some(frame) = self.browser.focused_frame() else {
                    return false;
                };
                match edit {
                    EditCommand::Cut => frame.cut(),
                    EditCommand::Copy => frame.copy(),
                    EditCommand::Paste => frame.paste(),
                    EditCommand::SelectAll => frame.select_all(),
                }
            }
        }
        true
    }

    pub(crate) fn close(&mut self) {
        self.set_visible(false);
        let host = self.host();
        self.closing = true;
        if let Some(host) = host {
            host.close_browser(1);
        }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        if let Some(host) = self.host() {
            self.platform.set_visible(&host, visible);
        }
    }

    pub(crate) fn focus(&self, active: bool) {
        if let Some(host) = self.host() {
            host.set_focus(i32::from(active));
            #[cfg(target_os = "macos")]
            if !active {
                self.platform.focus_chrome();
            }
        }
    }

    pub(crate) fn resize(&mut self, viewport: Viewport) {
        if let Some(host) = self.host() {
            self.platform.resize(&host, viewport);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn set_overlay(&mut self, overlay: Option<crate::OverlayRect>) {
        if let Some(host) = self.host() {
            self.platform.set_overlay(&host, overlay);
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn render_state(&self) -> crate::offscreen::RenderState {
        self.platform.render_state()
    }
}
