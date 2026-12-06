use std::{io, path::PathBuf, sync::mpsc, thread};

use browser_core::RuntimePreferences;
use gpui::Global;

use super::policy::{self, PolicySource};

pub(crate) struct RuntimeSettings {
    /// The user's own choices, the only thing saved to disk.
    saved: RuntimePreferences,
    /// What runs: the saved choices with the policy applied over them.
    effective: RuntimePreferences,
    policy: PolicySource,
    #[cfg(target_os = "windows")]
    pub(super) capture: super::capture::CaptureWindows,
    launch_acceleration: bool,
    save: Option<mpsc::Sender<RuntimePreferences>>,
    writer: Option<thread::JoinHandle<()>>,
}

impl Global for RuntimeSettings {}

impl RuntimeSettings {
    pub(super) fn load(path: PathBuf) -> io::Result<Self> {
        let saved = RuntimePreferences::load(&path).unwrap_or_else(|error| {
            eprintln!("Sid: could not read engine preferences: {error}");
            RuntimePreferences::default()
        });
        let policy = policy::load();
        let mut effective = saved;
        policy.policy.apply_runtime(&mut effective);
        let (save, updates) = mpsc::channel::<RuntimePreferences>();
        let writer = thread::Builder::new()
            .name("sid-engine-preferences".into())
            .spawn(move || {
                while let Ok(preferences) = updates.recv() {
                    let preferences = updates.try_iter().last().unwrap_or(preferences);
                    if let Err(error) = preferences.save(&path) {
                        eprintln!("Sid: could not save engine preferences: {error}");
                    }
                }
            })?;
        Ok(Self {
            saved,
            effective,
            policy,
            #[cfg(target_os = "windows")]
            capture: Default::default(),
            launch_acceleration: effective.graphics_acceleration,
            save: Some(save),
            writer: Some(writer),
        })
    }

    pub(crate) fn preferences(&self) -> RuntimePreferences {
        self.effective
    }

    pub(crate) fn policy(&self) -> &PolicySource {
        &self.policy
    }

    pub(crate) fn requires_restart(&self) -> bool {
        self.effective.graphics_acceleration != self.launch_acceleration
    }

    pub(crate) fn set_graphics_acceleration(&mut self, enabled: bool) {
        self.update(|preferences| preferences.graphics_acceleration = enabled);
    }

    pub(crate) fn set_background_apps(&mut self, enabled: bool) {
        self.update(|preferences| preferences.background_apps = enabled);
    }

    pub(crate) fn set_secure_dns(&mut self, dns: browser_core::SecureDns) {
        self.update(|preferences| preferences.secure_dns = dns);
    }

    pub(crate) fn set_block_autoplay(&mut self, block: bool) {
        self.update(|preferences| preferences.block_autoplay = block);
    }

    pub(crate) fn set_js_heap_limit(&mut self, megabytes: u32) {
        self.update(|preferences| preferences.js_heap_limit_mb = megabytes);
    }

    pub(crate) fn set_runtime_style(&mut self, style: browser_core::RuntimeStyle) {
        self.update(|preferences| preferences.runtime_style = style);
    }

    pub(crate) fn set_reduce_motion(&mut self, reduce: bool) {
        self.update(|preferences| preferences.reduce_motion = reduce);
        crate::chrome::motion::refresh(reduce);
    }

    pub(crate) fn set_ui_language(&mut self, language: browser_core::UiLanguage) {
        self.update(|preferences| preferences.ui_language = language);
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(super) fn set_capture_excluded(&mut self, exclude: bool) {
        self.update(|preferences| preferences.exclude_from_capture = exclude);
    }

    /// Changes the user's choice. A policy that sets the same setting keeps its value in
    /// effect, but the choice is still saved so it returns if the policy is removed.
    fn update(&mut self, change: impl FnOnce(&mut RuntimePreferences)) {
        change(&mut self.saved);
        self.effective = self.saved;
        self.policy.policy.apply_runtime(&mut self.effective);
        self.persist();
    }

    fn persist(&self) {
        if let Some(writer) = &self.save {
            let _ = writer.send(self.saved);
        }
    }
}

impl Drop for RuntimeSettings {
    fn drop(&mut self) {
        self.save.take();
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}
