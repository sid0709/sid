mod context;
mod data;
mod dns;
mod page_tools;
mod pages;
mod performance;
mod preferences;
mod split;
mod startup;
mod transfer;

pub use page_tools::BrowserTask;
pub use startup::Startup;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use browser_core::{EngineEvent, NavigationCommand, SitePreferences, TabId, WebPreferences};
use cef::{RequestContext, do_message_loop_work};

use crate::{
    InternalPage, InternalRequest, client,
    page::Page,
    scheme::{InternalPages, PageProvider},
};

pub struct Engine {
    pages: HashMap<TabId, Page>,
    events: Receiver<EngineEvent>,
    sender: Sender<EngineEvent>,
    active: Option<TabId>,
    secondary: Option<TabId>,
    background: Option<TabId>,
    group: Rc<context::ContextGroup>,
    context: Option<RequestContext>,
    page_provider: Option<PageProvider>,
    internal_pages: Option<Arc<InternalPages>>,
    site_preferences: SitePreferences,
    web_preferences: WebPreferences,
    https_only: Arc<AtomicBool>,
    last_idle_check: Instant,
    permissions: client::permissions::Permissions,
    guest: bool,
    downloads: crate::downloads::Downloads,
    runtime: Runtime,
}

#[derive(Clone)]
pub struct Runtime(Rc<RuntimeState>);

struct RuntimeState {
    ready: Arc<AtomicBool>,
    can_shutdown: Cell<bool>,
    root: std::path::PathBuf,
    contexts: RefCell<HashMap<u64, Rc<context::ContextGroup>>>,
}

pub enum Storage {
    Default,
    Profile(u64),
    Guest,
}

impl Engine {
    fn with_context(runtime: Runtime, group: Rc<context::ContextGroup>, guest: bool) -> Self {
        let (sender, events) = mpsc::channel();
        Self {
            pages: HashMap::new(),
            events,
            sender,
            active: None,
            secondary: None,
            background: None,
            context: None,
            page_provider: None,
            internal_pages: None,
            site_preferences: SitePreferences::default(),
            web_preferences: WebPreferences::default(),
            https_only: Arc::new(AtomicBool::new(false)),
            last_idle_check: Instant::now(),
            permissions: Default::default(),
            guest,
            downloads: group.downloads.clone(),
            group,
            runtime,
        }
    }

    pub fn set_internal_pages(
        &mut self,
        serve: impl Fn(InternalRequest) -> InternalPage + Send + Sync + 'static,
    ) {
        self.page_provider = Some(Arc::new(serve));
    }

    pub fn take_events(&mut self) -> Vec<EngineEvent> {
        let mut output = Vec::new();
        for event in self.events.try_iter() {
            if let EngineEvent::Closed(id) = event {
                self.permissions.cancel(id);
                self.pages.remove(&id);
                if self.active == Some(id) {
                    self.active = None;
                }
                if self.secondary == Some(id) {
                    self.secondary = None;
                }
                if self.background == Some(id) {
                    self.background = None;
                }
            }
            if let EngineEvent::Address(id, address) = &event
                && let Some(page) = self.pages.get(id)
            {
                self.permissions.cancel(*id);
                self.apply_zoom(page, address);
            }
            output.push(event);
        }
        output
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn set_overlay(&mut self, overlay: Option<crate::OverlayRect>) {
        if let Some(page) = self.active.and_then(|id| self.pages.get_mut(&id)) {
            page.set_overlay(overlay);
        }
    }

    pub fn has_active_page(&self) -> bool {
        self.active.is_some()
    }

    pub fn agent_request(
        &mut self,
        id: TabId,
        request: crate::PageRequest,
        reply: Sender<crate::PageReply>,
    ) {
        if let Some(page) = self.pages.get_mut(&id) {
            page.agent_request(request, reply);
        } else {
            let _ = reply.send(Err("The browser page is unavailable.".into()));
        }
    }

    pub fn hide_active(&mut self) {
        if let Some(id) = self.active.take() {
            self.permissions.cancel(id);
            if let Some(page) = self.pages.get(&id) {
                page.set_foreground(false);
            }
        }
    }

    pub fn command(&self, id: TabId, command: NavigationCommand) -> bool {
        self.pages
            .get(&id)
            .is_some_and(|page| page.command(command))
    }

    pub fn focus(&self, active: bool) {
        if let Some(page) = self.active.and_then(|id| self.pages.get(&id)) {
            page.focus(active);
        }
    }

    pub fn answer_permission(&self, tab: TabId, id: u64, allow: bool) {
        self.permissions
            .answer(id, allow && self.active == Some(tab));
    }

    pub fn close(&mut self, id: TabId) {
        self.permissions.cancel(id);
        if let Some(page) = self.pages.get_mut(&id) {
            page.close();
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn active_page(&self) -> Option<&Page> {
        self.active.and_then(|id| self.pages.get(&id))
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        for page in self.pages.values_mut() {
            page.close();
        }
        let deadline = Instant::now() + Duration::from_secs(4);
        while !self.pages.is_empty() && Instant::now() < deadline {
            do_message_loop_work();
            self.take_events();
            thread::sleep(Duration::from_millis(5));
        }
        if !self.pages.is_empty() {
            self.runtime.0.can_shutdown.set(false);
            eprintln!("SID: Chromium did not close all pages before shutdown");
        }
    }
}
