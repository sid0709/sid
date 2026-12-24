mod idle;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod inspector;
mod menu;
mod sound;
mod tools;
mod transfer;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use browser_core::{EditCommand, NavigationCommand, navigation_address};
use cef::{Browser, BrowserHost, CefString, ImplBrowser, ImplBrowserHost, ImplFrame};

use crate::host::{PageHost, Viewport};

pub(crate) struct Page {
    browser: Browser,
    platform: PageHost,
    accepts_focus: Arc<AtomicBool>,
    events: crate::client::Events,
    dev_tools: Option<crate::automation::DevTools>,
    protocol_id: std::rc::Rc<std::cell::Cell<i32>>,
    /// The page's Developer Tools, docked beside it where Sid hosts them (see `inspector`).
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    docked: inspector::Docked,
    closing: bool,
    /// Whether Sid has the page's window on the screen, in front or parked beside the window.
    #[cfg(target_os = "windows")]
    shown: std::cell::Cell<bool>,
    idle: idle::Idle,
    sound: sound::Sound,
    /// What the blocker did on the page, counted on Chromium's IO thread.
    pub(crate) counts: Arc<crate::scheme::PageCounts>,
}

impl Page {
    pub(crate) fn new(
        browser: Browser,
        platform: PageHost,
        accepts_focus: Arc<AtomicBool>,
        events: crate::client::Events,
        counts: Arc<crate::scheme::PageCounts>,
    ) -> Self {
        Self {
            browser,
            platform,
            accepts_focus,
            events,
            dev_tools: None,
            protocol_id: Default::default(),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            docked: Default::default(),
            closing: false,
            #[cfg(target_os = "windows")]
            shown: std::cell::Cell::new(false),
            idle: idle::Idle::default(),
            sound: sound::Sound::default(),
            counts,
        }
    }

    pub(crate) fn host(&self) -> Option<BrowserHost> {
        (!self.closing).then(|| self.browser.host()).flatten()
    }

    pub(crate) fn browser_id(&self) -> i32 {
        self.browser.identifier()
    }

    pub(crate) fn is_closed(&self) -> bool {
        if self.browser.is_valid() != 0 {
            return false;
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if self.docked.has_browser() {
            return false;
        }
        true
    }

    pub(crate) fn main_frame(&self) -> Option<cef::Frame> {
        self.browser.main_frame()
    }

    pub(crate) fn address(&self) -> String {
        self.main_frame().map_or_else(String::new, |frame| {
            CefString::from(&frame.url()).to_string()
        })
    }

    pub(crate) fn agent_request(
        &mut self,
        request: crate::PageRequest,
        reply: std::sync::mpsc::Sender<crate::PageReply>,
    ) {
        self.resume();
        // A native menu the page opens for this input is closed as it opens (`host/macos/native_menus.rs`).
        #[cfg(target_os = "macos")]
        if matches!(
            request,
            crate::PageRequest::Mouse(_) | crate::PageRequest::Key(_)
        ) {
            crate::host::macos::native_menus::program_input();
        }
        // While an agent works in the page, the requests its own scripts make of its site are kept (`automation::traffic`).
        if let Some(host) = self.host() {
            if self.dev_tools.is_none() {
                self.dev_tools = crate::automation::DevTools::attach(&host);
            }
            if let Some(dev_tools) = &self.dev_tools {
                dev_tools.watch(&host, &self.protocol_id);
            }
        }
        self.devtools(request, reply);
    }

    /// An agent reads the Web Store as the Store wrote it, not with Sid's name in its button.
    pub(crate) fn stop_store_words(&self) {
        if self.events.store_words() {
            self.events.set_store_words(false);
            if let Some(frame) = self.main_frame() {
                frame.execute_java_script(
                    Some(&CefString::from(crate::extensions::RESTORE_WORDS)),
                    Some(&CefString::from("")),
                    0,
                );
            }
        }
    }

    fn devtools(
        &mut self,
        request: crate::PageRequest,
        reply: std::sync::mpsc::Sender<crate::PageReply>,
    ) {
        if let Some(host) = self.host() {
            if self.dev_tools.is_none() {
                self.dev_tools = crate::automation::DevTools::attach(&host);
            }
            if let Some(dev_tools) = &self.dev_tools {
                dev_tools.send(&host, &self.protocol_id, request, reply);
                return;
            }
        }
        let _ = reply.send(Err("The browser page is unavailable.".into()));
    }

    /// Loads a page of Chromium's own (`chrome://extensions`), which Sid's address rules, applied by
    /// `command`, would map to a page of Sid's.
    pub(crate) fn load_address(&self, address: &str) {
        if let Some(frame) = self.browser.main_frame() {
            frame.load_url(Some(&CefString::from(address)));
        }
    }

    pub(crate) fn command(&self, command: NavigationCommand) -> bool {
        if self.closing {
            return false;
        }
        self.resume();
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
            NavigationCommand::ReloadIgnoringCache => self.browser.reload_ignore_cache(),
            NavigationCommand::Stop => self.browser.stop_load(),
            NavigationCommand::Print => {
                if let Some(host) = self.host() {
                    host.print();
                }
            }
            NavigationCommand::Find { text, forward, .. } => {
                if let Some(host) = self.host() {
                    // CEF hands `findNext` on to Chromium as "activate a match". A search that
                    // starts with it false only counts and marks matches: none is ever the active
                    // one, so nothing is selected and `active` stays 0. Chromium works out from the
                    // text whether a search is a new one, so every search asks for its match.
                    host.find(Some(&CefString::from(text.as_str())), forward.into(), 0, 1);
                }
            }
            NavigationCommand::StopFinding => {
                if let Some(host) = self.host() {
                    host.stop_finding(1);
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
        // A page menu Chromium waits on is settled while Chromium is there to hear it. Left
        // waiting, its callback would cancel it when dropped, which may be after Chromium shut
        // down and freed what the callback reaches.
        self.cancel_menu();
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.docked.close();
        if self.browser.is_valid() == 0 {
            return;
        }
        let Some(host) = self.host() else {
            return;
        };
        self.set_foreground(false);
        self.closing = true;
        // Windowed CEF can send the close notification to the browser's top-level owner.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.platform.detach_for_close(&host);
        if self.browser.is_valid() != 0 {
            host.close_browser(1);
        }
    }

    /// Drops the page without reporting its close. The tab stays open in the model, and its
    /// page is made again when the tab is next shown.
    pub(crate) fn discard(&mut self) {
        self.events.silence();
        self.close();
    }

    pub(crate) fn is_loading(&self) -> bool {
        self.browser.is_loading() != 0
    }

    pub(crate) fn set_foreground(&self, visible: bool) {
        self.agent_frames(false);
        self.observe_visibility(visible);
        self.accepts_focus.store(visible, Ordering::Release);
        self.set_visible(visible);
    }

    pub(crate) fn set_background(&self, visible: bool) {
        if !visible {
            self.agent_frames(false);
        }
        self.observe_visibility(visible);
        self.accepts_focus.store(false, Ordering::Release);
        self.set_visible(visible);
        if let Some(host) = self.host() {
            host.set_focus(0);
        }
        #[cfg(target_os = "macos")]
        if visible {
            self.platform.yield_parked_focus();
        }
    }

    fn set_visible(&self, visible: bool) {
        #[cfg(target_os = "windows")]
        self.shown.set(visible);
        if let Some(host) = self.host() {
            self.platform.set_visible(&host, visible);
        }
        // A hidden page's tools go with it; the window places them again when it shows it.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if !visible {
            self.docked.set_visible(false);
        }
    }

    /// Has the page's window stand as Sid put it last, when Chromium showed or hid it since.
    #[cfg(target_os = "windows")]
    pub(crate) fn settle(&self) {
        let shown = self.shown.get();
        if let Some(host) = self.host()
            && self
                .platform
                .is_visible(&host)
                .is_some_and(|visible| visible != shown)
        {
            crate::diagnostics::line(
                "page",
                if shown {
                    "a page on show had no window on the screen: shown again"
                } else {
                    "a page that was hidden stood on the screen: hidden again"
                },
            );
            self.platform.set_visible(&host, shown);
        }
    }

    /// Where the keyboard is, for the diagnostics log.
    pub(crate) fn keyboard_state(&self) -> String {
        #[cfg(target_os = "macos")]
        {
            self.platform.keyboard_state()
        }
        #[cfg(not(target_os = "macos"))]
        {
            String::from("not read on this system")
        }
    }

    /// Whether the page's own window has the keyboard: a page of Chrome style on the Mac is a
    /// window over Sid's, and Sid's is not the key window then; on Windows it is a window inside
    /// Sid's, which holds the keyboard. A page drawn inside Sid's window (Linux) never has a
    /// window of its own to have it.
    pub(crate) fn has_keyboard(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.platform.has_keyboard()
        }
        #[cfg(target_os = "windows")]
        {
            self.host()
                .is_some_and(|host| self.platform.has_keyboard(&host))
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            false
        }
    }

    pub(crate) fn focus(&self, active: bool) {
        if let Some(host) = self.host() {
            host.set_focus(i32::from(active));
            #[cfg(target_os = "macos")]
            if active {
                self.platform.focus_page();
            } else {
                self.platform.focus_chrome();
            }
            // CEF moves the keyboard to a page on Windows, but not back.
            #[cfg(target_os = "windows")]
            if !active {
                self.platform.release_keyboard();
            }
        }
    }

    pub(crate) fn resize(&mut self, viewport: Viewport) {
        #[cfg(target_os = "macos")]
        if self.host().is_some() {
            self.platform.resize(viewport);
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(host) = self.host() {
            self.platform.resize(&host, viewport);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) fn set_overlay(&mut self, overlay: Option<crate::OverlayRect>) {
        if let Some(host) = self.host() {
            self.platform.set_overlay(&host, overlay);
        }
        self.docked.set_overlay(overlay);
    }

    /// A card of Sid's stays over the page at `card`, or no longer does.
    #[cfg(target_os = "macos")]
    pub(crate) fn set_card(&mut self, card: Option<crate::OverlayRect>) {
        self.platform.set_card(card);
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn set_card(&mut self, card: Option<crate::OverlayRect>) {
        if let Some(host) = self.host() {
            self.platform.set_card(&host, card);
        }
    }

    /// The page gives up its bottom right corner from `notch`, or no longer does.
    #[cfg(target_os = "macos")]
    pub(crate) fn set_notch(&mut self, notch: Option<crate::Notch>) {
        self.platform.set_notch(notch);
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn render_state(&self) -> crate::offscreen::RenderState {
        self.platform.render_state()
    }
}
