use std::{
    cell::RefCell,
    collections::HashMap,
    io,
    path::Path,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use cef::*;

use super::{
    Engine, Runtime, RuntimeState, Storage, context,
    network::{self, ProfileNetwork, ProxyRoute},
};
#[cfg(target_os = "macos")]
use crate::host;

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
            let mut app = SidApp::new(
                Arc::new(AtomicBool::new(false)),
                browser_core::RuntimePreferences::default(),
                ProfileNetwork::default(),
            );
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

impl Runtime {
    pub fn start(args: StartupArgs, profile: &Path) -> io::Result<Self> {
        Self::start_with_preferences(args, profile, browser_core::RuntimePreferences::default())
    }

    pub fn start_with_preferences(
        args: StartupArgs,
        profile: &Path,
        preferences: browser_core::RuntimePreferences,
    ) -> io::Result<Self> {
        crate::runtime_style::init(preferences.runtime_style);
        std::fs::create_dir_all(profile)?;
        // In the form Chromium's databases open under on Windows.
        let root = browser_core::plain_path(profile.canonicalize()?);
        // The log of what Sid saw and did, beside Chromium's own `debug.log`.
        crate::diagnostics::init(&root);
        // The programs password managers installed for other browsers, found through the profile.
        crate::extensions::mirror_native_hosts(&root);
        let profile = root
            .to_str()
            .ok_or_else(|| io::Error::other("CEF needs a Unicode profile path"))?;
        #[cfg(target_os = "macos")]
        {
            host::macos::install_application_methods()?;
            host::macos::install_quit_handler()?;
        }

        let bridge = crate::cdp_bridge::Bridge::new();
        let ready = Arc::new(AtomicBool::new(false));
        let default_network = ProfileNetwork::default();
        let mut app = SidApp::new(ready.clone(), preferences, default_network.clone());
        let settings = Settings {
            cache_path: CefString::from(profile),
            root_cache_path: CefString::from(profile),
            log_file: CefString::from(root.join("debug.log").to_string_lossy().as_ref()),
            windowless_rendering_enabled: i32::from(cfg!(target_os = "linux")),
            // On the Mac, pumping Chromium must not run AppKit's event loop: it would take
            // the press or the release of a click from the control that is tracking it.
            external_message_pump: i32::from(cfg!(target_os = "macos")),
            command_line_args_disabled: 1,
            persist_session_cookies: 1,
            // Off unless Sid was started with SID_REMOTE_DEBUGGING_PORT; on the loopback only.
            remote_debugging_port: bridge.chromium_port(),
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
        #[cfg(target_os = "macos")]
        host::macos::arm_quit();
        bridge.serve();
        Ok(Self(Rc::new(RuntimeState {
            ready,
            root,
            networks: RefCell::new(HashMap::from([(0, default_network)])),
            ..RuntimeState::default()
        })))
    }

    pub fn log_path(&self) -> std::path::PathBuf {
        self.0.root.join("debug.log")
    }

    pub fn engine(&self, storage: Storage) -> io::Result<Engine> {
        if self.is_quitting() {
            return Err(io::Error::other("Sid is shutting down"));
        }
        let guest = matches!(
            storage,
            Storage::Guest | Storage::Incognito(_) | Storage::Tor
        );
        let group = match storage {
            Storage::Default => self.profile_context(0)?,
            Storage::Profile(id) => self.profile_context(id)?,
            Storage::Incognito(id) => self.incognito_context(id),
            Storage::Guest => self.private_context(0),
            Storage::Tor => {
                self.close_tor_network();
                self.incognito_context(Self::TOR_NETWORK)
            }
        };
        Ok(Engine::with_context(self.clone(), group, guest))
    }

    fn incognito_context(&self, id: u64) -> Rc<context::ContextGroup> {
        let mut contexts = self.0.incognito_contexts.borrow_mut();
        // Closing pages keep the CEF context alive until their callbacks finish.
        contexts.retain(|_, group| {
            group
                .upgrade()
                .is_some_and(|group| group.open_windows.get() > 0)
        });
        if let Some(group) = contexts.get(&id).and_then(std::rc::Weak::upgrade) {
            return group;
        }
        let group = self.private_context(id);
        contexts.insert(id, Rc::downgrade(&group));
        group
    }

    fn profile_context(&self, id: u64) -> io::Result<Rc<context::ContextGroup>> {
        let network = self.network(id);
        let mut contexts = self.0.contexts.borrow_mut();
        if let Some(group) = contexts.get(&id) {
            return Ok(group.clone());
        }
        let group = Rc::new(if id == 0 {
            context::ContextGroup::global(
                network,
                self.0.ready.clone(),
                self.0.root.join("containers"),
            )
        } else {
            let path = self.0.root.join(format!("profile-{id}"));
            let containers = path.join("containers");
            context::ContextGroup::persistent(&path, network, Some(containers))?
        });
        contexts.insert(id, group.clone());
        Ok(group)
    }

    fn private_context(&self, profile: u64) -> Rc<context::ContextGroup> {
        let group = Rc::new(context::ContextGroup::private(self.network(profile)));
        let mut private = self.0.private.borrow_mut();
        private.retain(|(_, group)| group.strong_count() > 0);
        private.push((profile, Rc::downgrade(&group)));
        group
    }

    /// The network of the Tor windows. It belongs to no profile.
    const TOR_NETWORK: u64 = u64::MAX;

    /// Makes sure the Tor windows' network exists and, until Tor says otherwise, has no way out: a
    /// route that points where nothing listens, so that a request fails and never leaves from here.
    fn close_tor_network(&self) {
        self.0
            .networks
            .borrow_mut()
            .entry(Self::TOR_NETWORK)
            .or_insert_with(|| {
                let network = ProfileNetwork::default();
                network.set_route(ProxyRoute::Pending);
                network
            });
    }

    /// Opens the way out of the Tor windows through Tor's SOCKS listener on this loopback port
    /// (`Some`), or closes it (`None`). Connections in use are closed either way. Chromium sends
    /// the names of sites to the SOCKS proxy and looks up none, and loads no other way.
    pub fn set_tor_route(&self, port: Option<u16>) {
        self.close_tor_network();
        self.set_proxy(
            Self::TOR_NETWORK,
            port.map_or(ProxyRoute::Pending, ProxyRoute::Relay),
        );
    }

    fn network(&self, profile: u64) -> ProfileNetwork {
        self.0
            .networks
            .borrow_mut()
            .entry(profile)
            .or_default()
            .clone()
    }

    /// Sends a profile's pages out through its proxy's relay, or from this computer again.
    /// Connections in use are closed, also when the same relay now leads elsewhere, so
    /// that nothing goes on the old way.
    pub fn set_proxy(&self, profile: u64, route: ProxyRoute) {
        let before = self.network(profile).set_route(route);
        let persistent = self.0.contexts.borrow().get(&profile).cloned();
        // Chromium's own context uses the network before any window of the Default
        // profile opens, so it is moved whether or not one has.
        if profile == 0
            && self.0.ready.load(Ordering::Acquire)
            && let Some(context) = request_context_get_global_context()
        {
            let prediction = persistent.as_ref().and_then(|group| group.prediction());
            network::change(&context, before, route, false, prediction);
        }
        let private: Vec<_> = self
            .0
            .private
            .borrow()
            .iter()
            .filter(|(id, _)| *id == profile)
            .filter_map(|(_, group)| group.upgrade())
            .collect();
        for group in persistent.into_iter().chain(private) {
            group.reroute(before, route);
        }
    }

    /// Whether a profile's tabs block ads and trackers.
    pub fn set_blocks_ads(&self, profile: u64, blocks: bool) {
        self.network(profile)
            .blocks_ads
            .store(blocks, Ordering::Relaxed);
    }

    /// What the blocker did in a profile's tabs since this was last asked, private windows
    /// left out.
    pub fn take_shield_tally(&self, profile: u64) -> crate::shields::TallyDelta {
        self.network(profile).tally.take()
    }
}

wrap_browser_process_handler! {
    struct SidProcess { ready: Arc<AtomicBool>, dns: browser_core::SecureDns, default_network: ProfileNetwork }
    impl BrowserProcessHandler {
        // CEF has work for the main thread (`pump_schedule.rs`): it is run then.
        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            super::pump_schedule::request(delay_ms, std::time::Instant::now());
        }

        // A browser Chromium's own UI makes (an extension opening a page): shown as Chromium
        // made it, and closed when Sid quits.
        fn default_client(&self) -> Option<Client> {
            Some(crate::extensions::stray_client())
        }

        // The helper processes (the network service keeps the cookies) get the same switches as
        // the browser, so an owned Sid never waits for a credential store.
        fn on_before_child_process_launch(&self, command_line: Option<&mut CommandLine>) {
            if let Some(command_line) = command_line {
                append_automation_switches(command_line);
            }
        }

        // The two preferences Sid's own engine reads for the fingerprint protection of a profile.
        fn on_register_custom_preferences(
            &self, kind: PreferencesType, registrar: Option<&mut PreferenceRegistrar>,
        ) {
            if let Some(registrar) = registrar {
                super::identity::register(kind, registrar);
            }
        }

        fn on_context_initialized(&self) {
            if self.dns != browser_core::SecureDns::System && let Err(error) = super::dns::apply(self.dns) {
                eprintln!("Sid: {error}");
            }
            let route = self.default_network.route();
            if route != ProxyRoute::Direct && let Some(context) = request_context_get_global_context() {
                network::apply(&context, route, false);
            }
            self.ready.store(true, Ordering::Release);
        }
    }
}

/// The switches of a Sid that a program owns (`sid launch`): none otherwise.
fn append_automation_switches(command_line: &mut CommandLine) {
    if !browser_core::automation() {
        return;
    }
    for (switch, value) in browser_core::automation_switches() {
        let name = CefString::from(*switch);
        match value {
            Some(value) => {
                command_line.append_switch_with_value(Some(&name), Some(&CefString::from(*value)))
            }
            None => command_line.append_switch(Some(&name)),
        }
    }
}

wrap_app! {
    struct SidApp { ready: Arc<AtomicBool>, preferences: browser_core::RuntimePreferences, default_network: ProfileNetwork }
    impl App {
        fn on_before_command_line_processing(
            &self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>,
        ) {
            let browser = process_type.is_none_or(|kind| kind.to_string().is_empty());
            let Some(command_line) = command_line.filter(|_| browser) else {
                return;
            };
            append_automation_switches(command_line);
            // Only the command-line setting distinguishes an ephemeral port from disabled.
            if browser_core::remote_debugging_port() == Some(0) && crate::cdp_bridge::raw() {
                command_line.append_switch_with_value(
                    Some(&CefString::from("remote-debugging-port")),
                    Some(&CefString::from("0")),
                );
            }
            if !self.preferences.graphics_acceleration {
                command_line.append_switch(Some(&CefString::from("disable-gpu")));
            }
            // A run can own a renderer whose view is parked beside the window.
            for switch in [
                "disable-renderer-backgrounding",
                "disable-backgrounding-occluded-windows",
                "disable-background-timer-throttling",
            ] {
                command_line.append_switch(Some(&CefString::from(switch)));
            }
            // Chromium lets media play only after a gesture on the page.
            if self.preferences.block_autoplay {
                command_line.append_switch_with_value(
                    Some(&CefString::from("autoplay-policy")),
                    Some(&CefString::from("user-gesture-required")),
                );
            }
            // A cap on the memory of the scripts of every page. Chromium copies the switch to
            // each renderer, which is why it is for every profile and window, and it keeps any
            // flags that were given already.
            let js_flags = CefString::from("js-flags");
            let existing = CefString::from(&command_line.switch_value(Some(&js_flags))).to_string();
            if let Some(flags) =
                browser_core::js_flags(&existing, self.preferences.js_heap_limit_mb)
            {
                command_line.append_switch_with_value(
                    Some(&js_flags),
                    Some(&CefString::from(flags.as_str())),
                );
            }
        }

        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            if let Some(registrar) = registrar {
                crate::scheme::register_schemes(registrar);
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(SidProcess::new(self.ready.clone(), self.preferences.secure_dns, self.default_network.clone()))
        }

        #[cfg(any(target_os = "macos", target_os = "windows"))]
        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(crate::inspector::render_handler())
        }

        // Where Developer Tools are not embedded, the renderer only needs the page bridge.
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(crate::page_bridge::render_handler())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_sessions_are_scoped_to_live_windows() {
        let runtime = Runtime(Rc::new(RuntimeState::default()));
        let regular = runtime.engine(Storage::Default).unwrap();
        let mut first = runtime.engine(Storage::Incognito(0)).unwrap();
        let mut second = runtime.engine(Storage::Incognito(0)).unwrap();
        let other_profile = runtime.engine(Storage::Incognito(7)).unwrap();
        let guest = runtime.engine(Storage::Guest).unwrap();
        assert!(regular.web_risk().is_some());
        assert!(first.web_risk().is_none());
        assert!(guest.web_risk().is_none());
        let other_guest = runtime.engine(Storage::Guest).unwrap();

        assert!(Rc::ptr_eq(&first.group, &second.group));
        for other in [&regular, &other_profile, &guest, &other_guest] {
            assert!(!Rc::ptr_eq(&first.group, &other.group));
        }
        assert!(!Rc::ptr_eq(&guest.group, &other_guest.group));
        assert!(Rc::ptr_eq(&guest.group, &guest.sibling_window().group));

        let closing_group = first.group.clone();
        first.close_all();
        assert!(Rc::ptr_eq(&runtime.incognito_context(0), &second.group));
        second.close_all();
        assert!(!Rc::ptr_eq(&runtime.incognito_context(0), &closing_group));
    }

    #[test]
    fn web_risk_configuration_is_scoped_to_regular_profiles() {
        let runtime = Runtime(Rc::new(RuntimeState::default()));
        let regular = runtime
            .engine(Storage::Default)
            .unwrap()
            .web_risk()
            .unwrap();
        let same = runtime
            .engine(Storage::Profile(0))
            .unwrap()
            .web_risk()
            .unwrap();
        // Use a distinct profile network without creating CEF strings before initialization.
        let other_group = Rc::new(context::ContextGroup::global(
            runtime.network(7),
            Arc::default(),
            std::path::PathBuf::new(),
        ));
        let other = Engine::with_context(runtime.clone(), other_group, false)
            .web_risk()
            .unwrap();
        assert!(regular.begin_configuration(true));
        assert!(!same.begin_configuration(true));
        assert!(other.begin_configuration(true));
        for storage in [
            Storage::Guest,
            Storage::Incognito(0),
            Storage::Incognito(7),
            Storage::Tor,
        ] {
            assert!(runtime.engine(storage).unwrap().web_risk().is_none());
        }
    }
}
