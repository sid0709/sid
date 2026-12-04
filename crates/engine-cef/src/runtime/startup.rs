use std::{
    cell::{Cell, RefCell},
    io,
    path::Path,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use cef::*;

use super::{Engine, Runtime, RuntimeState, Storage, context};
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
        std::fs::create_dir_all(profile)?;
        let root = profile.canonicalize()?;
        let profile = root
            .to_str()
            .ok_or_else(|| io::Error::other("CEF needs a Unicode profile path"))?;
        #[cfg(target_os = "macos")]
        {
            host::macos::install_application_methods()?;
            host::macos::install_quit_handler()?;
        }

        let ready = Arc::new(AtomicBool::new(false));
        let mut app = SidApp::new(ready.clone(), preferences);
        let settings = Settings {
            cache_path: CefString::from(profile),
            root_cache_path: CefString::from(profile),
            log_file: CefString::from(root.join("debug.log").to_string_lossy().as_ref()),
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
        #[cfg(target_os = "macos")]
        host::macos::arm_quit();
        Ok(Self(Rc::new(RuntimeState {
            ready,
            quitting: Cell::new(false),
            stopped: Cell::new(false),
            live_engines: Cell::new(0),
            retired: RefCell::default(),
            retired_extensions: RefCell::default(),
            root,
            contexts: RefCell::default(),
        })))
    }

    pub fn log_path(&self) -> std::path::PathBuf {
        self.0.root.join("debug.log")
    }

    pub fn engine(&self, storage: Storage) -> io::Result<Engine> {
        if self.is_quitting() {
            return Err(io::Error::other("Sid is shutting down"));
        }
        let guest = matches!(storage, Storage::Guest);
        let group = match storage {
            Storage::Default => self.profile_context(0)?,
            Storage::Profile(id) => self.profile_context(id)?,
            Storage::Guest => Rc::new(context::ContextGroup::new(Some(
                RequestContextSettings::default(),
            ))),
        };
        Ok(Engine::with_context(self.clone(), group, guest))
    }

    fn profile_context(&self, id: u64) -> io::Result<Rc<context::ContextGroup>> {
        let mut contexts = self.0.contexts.borrow_mut();
        if let Some(group) = contexts.get(&id) {
            return Ok(group.clone());
        }
        let group = Rc::new(if id == 0 {
            context::ContextGroup::new(None)
        } else {
            context::ContextGroup::persistent(&self.0.root.join(format!("profile-{id}")))?
        });
        contexts.insert(id, group.clone());
        Ok(group)
    }
}

wrap_browser_process_handler! {
    struct SidProcess { ready: Arc<AtomicBool>, dns: browser_core::SecureDns }
    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            if self.dns != browser_core::SecureDns::System && let Err(error) = super::dns::apply(self.dns) {
                eprintln!("Sid: {error}");
            }
            self.ready.store(true, Ordering::Release);
        }
    }
}

wrap_app! {
    struct SidApp { ready: Arc<AtomicBool>, preferences: browser_core::RuntimePreferences }
    impl App {
        fn on_before_command_line_processing(
            &self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>,
        ) {
            if !self.preferences.graphics_acceleration
                && process_type.is_none_or(|kind| kind.to_string().is_empty())
                && let Some(command_line) = command_line
            {
                command_line.append_switch(Some(&CefString::from("disable-gpu")));
            }
        }

        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            if let Some(registrar) = registrar {
                crate::scheme::register_schemes(registrar);
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(SidProcess::new(self.ready.clone(), self.preferences.secure_dns))
        }

        #[cfg(target_os = "macos")]
        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(crate::inspector::render_handler())
        }
    }
}
