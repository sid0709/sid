mod view;

use std::{path::PathBuf, time::Duration};

use browser_core::{EngineEvent, NEW_TAB, NavigationCommand, TabId, Tabs, resolve_address};
use engine_cef::Engine;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, SharedString, Timer, Window,
};
use raw_window_handle::HasWindowHandle;

use crate::{
    address_bar::{AddressBar, CancelEdit, Submit},
    app,
    sidebar::Sidebar,
    viewport::ViewportState,
};

pub(crate) struct BrowserWindow {
    pub(crate) address: Entity<AddressBar>,
    pub(crate) tabs: Tabs,
    pub(crate) engine: Engine,
    pub(crate) viewport: ViewportState,
    pub(crate) sidebar: Sidebar,
    pub(crate) page_focus: FocusHandle,
    pub(crate) error: Option<SharedString>,
    session_file: PathBuf,
    closing: bool,
}

impl BrowserWindow {
    pub(crate) fn new(
        engine: Engine,
        tabs: Tabs,
        session_file: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let address = cx.new(|cx| AddressBar::new(cx, visible_address(&tabs)));
        let browser = Self {
            address,
            tabs,
            engine,
            session_file,
            closing: false,
            error: None,
            viewport: ViewportState::default(),
            sidebar: Sidebar::default(),
            page_focus: cx.focus_handle(),
        };
        app::install_window_lifecycle(window, cx);
        let address_focus = browser.address.read(cx).focus_handle(cx);
        cx.on_focus(&address_focus, window, |browser, _, _| {
            browser.engine.focus(false)
        })
        .detach();
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(Duration::from_millis(10)).await;
                if !matches!(
                    view.update_in(cx, |browser, window, cx| browser.poll(window, cx)),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
        if browser
            .tabs
            .active()
            .is_some_and(|tab| tab.address == NEW_TAB)
        {
            browser.focus_address(window, cx);
        }
        browser
    }

    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.closing {
            return false;
        }
        for event in self.engine.pump() {
            match event {
                EngineEvent::OpenTab(address) => {
                    self.tabs.open(address);
                    self.selection_changed(window, cx);
                }
                EngineEvent::Closed(id) => {
                    if self.tabs.close(id) {
                        self.ensure_tab(window, cx);
                    }
                }
                event => {
                    if self.tabs.apply(event) {
                        self.refresh_selected(window, cx);
                    }
                }
            }
        }
        if self.shows_start_page() {
            self.engine.focus(false);
            self.engine.hide_active();
        } else if let (Some(viewport), Some(tab), Ok(parent)) = (
            self.viewport.bounds(),
            self.tabs.active(),
            HasWindowHandle::window_handle(window),
        ) {
            let error = match self.engine.show(tab.id, &tab.address, parent, viewport) {
                Ok(changed) => {
                    if changed {
                        let address = self.address.read(cx).focus_handle(cx);
                        self.engine.focus(!address.is_focused(window));
                    }
                    None
                }
                Err(error) => Some(SharedString::from(error.to_string())),
            };
            if self.error != error {
                self.error = error;
                cx.notify();
            }
        }
        #[cfg(target_os = "linux")]
        if self
            .viewport
            .update_frames(self.tabs.active().map(|tab| tab.id), &self.engine, window)
        {
            cx.notify();
        }
        true
    }

    pub(crate) fn shows_start_page(&self) -> bool {
        self.sidebar.open && self.tabs.active().is_some_and(|tab| tab.address == NEW_TAB)
    }

    pub(crate) fn prepare_to_close(&mut self) {
        if !self.closing {
            self.closing = true;
            if let Err(error) = self.tabs.snapshot().save(&self.session_file) {
                eprintln!("SID: could not save session: {error}");
            }
            for tab in self.tabs.iter() {
                self.engine.close(tab.id);
            }
        }
    }

    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.open(NEW_TAB.into());
        self.selection_changed(window, cx);
        self.focus_address(window, cx);
    }

    pub(crate) fn activate(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.activate(id) {
            self.selection_changed(window, cx);
            self.focus_page(window);
        }
    }

    pub(crate) fn close(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.close(id) {
            self.engine.close(id);
            self.ensure_tab(window, cx);
        }
    }

    fn ensure_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active().is_none() {
            self.new_tab(window, cx);
        } else {
            self.selection_changed(window, cx);
        }
    }

    fn selection_changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_address(cx);
        self.refresh_selected(window, cx);
    }

    fn refresh_selected(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.address.read(cx).focus_handle(cx).is_focused(window) {
            self.sync_address(cx);
        }
        let title = self.tabs.active().map_or("SID", |tab| tab.label());
        window.set_window_title(&format!("{title} — SID"));
        cx.notify();
    }

    fn sync_address(&self, cx: &mut Context<Self>) {
        let address = visible_address(&self.tabs);
        self.address.update(cx, |view, cx| {
            if view.text() != address {
                view.set_text(address, cx);
            }
        });
    }

    fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.active().map(|tab| tab.id) else {
            return;
        };
        let address = resolve_address(self.address.read(cx).text());
        if !self
            .engine
            .command(id, NavigationCommand::Load(address.clone()))
        {
            self.tabs.apply(EngineEvent::Address(id, address.clone()));
        }
        self.address
            .update(cx, |view, cx| view.set_text(address, cx));
        self.focus_page(window);
        cx.notify();
    }

    fn cancel_edit(&mut self, _: &CancelEdit, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_address(cx);
        self.focus_page(window);
    }

    pub(crate) fn focus_address(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.engine.focus(false);
        window.focus(&self.address.read(cx).focus_handle(cx));
        self.address
            .update(cx, |view, cx| view.select_entire_address(window, cx));
    }

    pub(crate) fn focus_page(&self, window: &mut Window) {
        window.focus(&self.page_focus);
        self.engine.focus(true);
    }

    pub(crate) fn command(&self, command: NavigationCommand) {
        if let Some(tab) = self.tabs.active() {
            self.engine.command(tab.id, command);
        }
    }

    fn cycle(&mut self, previous: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.cycle(previous);
        self.selection_changed(window, cx);
        self.focus_page(window);
    }
}

fn visible_address(tabs: &Tabs) -> String {
    tabs.active()
        .map(|tab| tab.address.as_str())
        .filter(|address| *address != NEW_TAB)
        .unwrap_or_default()
        .into()
}
