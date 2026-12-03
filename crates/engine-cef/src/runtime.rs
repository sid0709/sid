use std::{
    cell::Cell,
    collections::HashMap,
    io,
    path::Path,
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use browser_core::{EngineEvent, NavigationCommand, SitePreferences, TabId, navigation_address};
use cef::*;
use raw_window_handle::WindowHandle;

use crate::{
    InternalPage, InternalRequest, Viewport, client, host,
    page::Page,
    scheme::{InternalPages, PageProvider},
};

pub enum Startup {
    Browser(StartupArgs),
    Subprocess(i32),
}

pub struct StartupArgs {
    main: cef::args::Args,
    windows_sandbox: *mut u8,
}

impl Startup {
    #[cfg(not(target_os = "windows"))]
    pub fn detect() -> io::Result<Self> {
        Self::detect_with_sandbox(std::ptr::null_mut())
    }

    /// # Safety
    /// The sandbox broker must come from CEF's bootstrap and outlive the browser process.
    #[cfg(target_os = "windows")]
    pub unsafe fn from_windows_bootstrap(broker: *mut std::ffi::c_void) -> io::Result<Self> {
        if broker.is_null() {
            return Err(io::Error::other("CEF's Windows sandbox broker is missing"));
        }
        Self::detect_with_sandbox(broker.cast())
    }

    fn detect_with_sandbox(windows_sandbox: *mut u8) -> io::Result<Self> {
        let args = cef::args::Args::new();
        let helper = std::env::args().any(|arg| arg.starts_with("--type="));
        #[cfg(target_os = "macos")]
        host::macos::load_framework(helper)?;
        #[cfg(target_os = "macos")]
        let _sandbox = if helper {
            let mut sandbox = cef::sandbox::Sandbox::new();
            sandbox.initialize(args.as_main_args());
            Some(sandbox)
        } else {
            None
        };
        let _ = api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
        if helper {
            let mut app = SidApp::new(Arc::new(AtomicBool::new(false)));
            let result =
                execute_process(Some(args.as_main_args()), Some(&mut app), windows_sandbox);
            return Ok(Self::Subprocess(result.max(0)));
        }
        Ok(Self::Browser(StartupArgs {
            main: args,
            windows_sandbox,
        }))
    }
}

pub struct MessagePump(Weak<RuntimeState>);

impl MessagePump {
    pub fn run(&self) -> bool {
        if self.0.strong_count() == 0 {
            return false;
        }
        do_message_loop_work();
        true
    }
}

pub struct Engine {
    pages: HashMap<TabId, Page>,
    events: Receiver<EngineEvent>,
    sender: Sender<EngineEvent>,
    active: Option<TabId>,
    context_settings: Option<RequestContextSettings>,
    context: Option<RequestContext>,
    page_provider: Option<PageProvider>,
    internal_pages: Option<Arc<InternalPages>>,
    site_preferences: SitePreferences,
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
}

pub enum Storage {
    Default,
    Profile(u64),
    Guest,
}

impl Runtime {
    pub fn start(args: StartupArgs, profile: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(profile)?;
        let root = profile.canonicalize()?;
        let profile = root
            .to_str()
            .ok_or_else(|| io::Error::other("CEF needs a Unicode profile path"))?;
        #[cfg(target_os = "macos")]
        host::macos::install_application_methods()?;

        let ready = Arc::new(AtomicBool::new(false));
        let mut app = SidApp::new(ready.clone());
        let settings = Settings {
            cache_path: CefString::from(profile),
            root_cache_path: CefString::from(profile),
            windowless_rendering_enabled: i32::from(cfg!(target_os = "linux")),
            command_line_args_disabled: 1,
            persist_session_cookies: 1,
            ..Default::default()
        };
        if initialize(
            Some(args.main.as_main_args()),
            Some(&settings),
            Some(&mut app),
            args.windows_sandbox,
        ) != 1
        {
            return Err(io::Error::other(format!(
                "CEF initialization exited with status {}",
                get_exit_code()
            )));
        }
        Ok(Self(Rc::new(RuntimeState {
            ready,
            can_shutdown: Cell::new(true),
            root,
        })))
    }

    pub fn message_pump(&self) -> MessagePump {
        MessagePump(Rc::downgrade(&self.0))
    }

    pub fn engine(&self, storage: Storage) -> io::Result<Engine> {
        let guest = matches!(storage, Storage::Guest);
        let context_settings = match storage {
            Storage::Default => None,
            Storage::Guest => Some(RequestContextSettings::default()),
            Storage::Profile(id) => {
                let path = self.0.root.join(format!("profile-{id}"));
                std::fs::create_dir_all(&path)?;
                Some(RequestContextSettings {
                    cache_path: CefString::from(
                        path.to_str()
                            .ok_or_else(|| io::Error::other("CEF needs a Unicode profile path"))?,
                    ),
                    persist_session_cookies: 1,
                    ..Default::default()
                })
            }
        };
        let (sender, events) = mpsc::channel();
        Ok(Engine {
            pages: HashMap::new(),
            events,
            sender,
            active: None,
            context_settings,
            context: None,
            page_provider: None,
            internal_pages: None,
            site_preferences: SitePreferences::default(),
            guest,
            downloads: Default::default(),
            runtime: self.clone(),
        })
    }
}

impl Drop for RuntimeState {
    fn drop(&mut self) {
        if self.can_shutdown.get() {
            shutdown();
        }
    }
}

impl Engine {
    pub fn set_internal_pages(
        &mut self,
        serve: impl Fn(InternalRequest) -> InternalPage + Send + Sync + 'static,
    ) {
        self.page_provider = Some(Arc::new(serve));
    }

    pub fn set_site_preferences(&mut self, preferences: &SitePreferences) {
        if let Some(context) = &self.context {
            apply_site_preferences(context, &self.site_preferences, preferences, self.guest);
        }
        self.site_preferences = preferences.clone();
    }

    pub fn take_events(&mut self) -> Vec<EngineEvent> {
        let mut output = Vec::new();
        for event in self.events.try_iter() {
            if let EngineEvent::Closed(id) = event {
                self.pages.remove(&id);
                if self.active == Some(id) {
                    self.active = None;
                }
            }
            output.push(event);
        }
        output
    }

    pub fn show(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<bool> {
        if !self.prepare_page(id, address, parent, viewport)? {
            return Ok(false);
        }
        let changed = self.active != Some(id);
        if changed {
            self.hide_active();
            if let Some(page) = self.pages.get(&id) {
                page.set_visible(true);
            }
            self.active = Some(id);
        }
        Ok(changed)
    }

    /// Prepares a page for automation while leaving the native view hidden.
    pub fn prepare_page(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<bool> {
        if !self.runtime.0.ready.load(Ordering::Acquire) {
            return Ok(false);
        }
        if !self.pages.contains_key(&id) {
            if self.context.is_none() {
                let context = match &self.context_settings {
                    Some(settings) => request_context_create_context(Some(settings), None),
                    None => request_context_get_global_context(),
                }
                .ok_or_else(|| io::Error::other("CEF could not create the profile context"))?;
                apply_site_preferences(
                    &context,
                    &SitePreferences::default(),
                    &self.site_preferences,
                    self.guest,
                );
                if let Some(provider) = &self.page_provider {
                    self.internal_pages = Some(InternalPages::register(
                        &context,
                        provider.clone(),
                        self.downloads.clone(),
                    )?);
                }
                self.context = Some(context);
            }
            let target = navigation_address(address)
                .ok_or_else(|| io::Error::other("Unsupported starting address"))?;
            let platform = host::PageHost::new(parent, viewport)?;
            let mut client = client::new(
                id,
                self.sender.clone(),
                self.internal_pages
                    .as_ref()
                    .map(InternalPages::request_handler),
                self.downloads.clone(),
                #[cfg(target_os = "linux")]
                platform.render_state(),
            );
            let settings = BrowserSettings {
                background_color: 0xff_ff_ff_ff,
                #[cfg(target_os = "linux")]
                windowless_frame_rate: 30,
                ..Default::default()
            };
            let browser = browser_host_create_browser_sync(
                Some(&platform.window_info()),
                Some(&mut client),
                Some(&CefString::from(target.as_str())),
                Some(&settings),
                None,
                self.context.as_mut(),
            )
            .ok_or_else(|| io::Error::other("CEF could not create the page"))?;
            let page = Page::new(browser, platform);
            page.set_visible(false);
            self.pages.insert(id, page);
        }
        if let Some(page) = self.pages.get_mut(&id) {
            page.resize(viewport);
        }
        Ok(true)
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
        if let Some(page) = self.active.take().and_then(|id| self.pages.get(&id)) {
            page.set_visible(false);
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

    pub fn close(&mut self, id: TabId) {
        if let Some(page) = self.pages.get_mut(&id) {
            page.close();
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn active_page(&self) -> Option<&Page> {
        self.active.and_then(|id| self.pages.get(&id))
    }
}

fn apply_site_preferences(
    context: &RequestContext,
    previous: &SitePreferences,
    next: &SitePreferences,
    guest: bool,
) {
    use ContentSettingTypes as Kind;
    use ContentSettingValues as Value;

    let setting = |enabled| if enabled { Value::ALLOW } else { Value::BLOCK };
    if !guest {
        for (kind, enabled) in [
            (Kind::JAVASCRIPT, next.javascript),
            (Kind::IMAGES, next.images),
            (Kind::POPUPS, next.popups),
        ] {
            let value = setting(enabled);
            if context.content_setting(None, None, kind) != value {
                context.set_content_setting(None, None, kind, value);
            }
        }
        // Keep the browser's own Settings and catalog controls usable.
        let internal = CefString::from("sid://settings");
        context.set_content_setting(
            Some(&internal),
            Some(&internal),
            Kind::JAVASCRIPT,
            Value::ALLOW,
        );
    }
    for origin in previous
        .rules
        .keys()
        .filter(|origin| !next.rules.contains_key(*origin))
    {
        let origin = CefString::from(origin.as_str());
        for kind in [Kind::JAVASCRIPT, Kind::IMAGES, Kind::POPUPS] {
            context.set_content_setting(Some(&origin), Some(&origin), kind, Value::DEFAULT);
        }
    }
    for (origin, rule) in &next.rules {
        if previous.rules.get(origin) == Some(rule) {
            continue;
        }
        let origin = CefString::from(origin.as_str());
        for (kind, enabled) in [
            (Kind::JAVASCRIPT, rule.javascript),
            (Kind::IMAGES, rule.images),
            (Kind::POPUPS, rule.popups),
        ] {
            context.set_content_setting(
                Some(&origin),
                Some(&origin),
                kind,
                enabled.map_or(Value::DEFAULT, setting),
            );
        }
    }
    let pdf = CefString::from("plugins.always_open_pdf_externally");
    if context.can_set_preference(Some(&pdf)) != 0
        && let Some(mut value) = value_create()
    {
        value.set_bool(i32::from(next.download_pdf));
        context.set_preference(Some(&pdf), Some(&mut value), None);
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
        } else if self.internal_pages.is_some()
            && let Some(context) = &self.context
        {
            InternalPages::unregister(context);
        }
    }
}

wrap_browser_process_handler! {
    struct SidProcess { ready: Arc<AtomicBool> }
    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            self.ready.store(true, Ordering::Release);
        }
    }
}

wrap_app! {
    struct SidApp { ready: Arc<AtomicBool> }
    impl App {
        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            if let Some(registrar) = registrar {
                crate::scheme::register_schemes(registrar);
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(SidProcess::new(self.ready.clone()))
        }
    }
}
