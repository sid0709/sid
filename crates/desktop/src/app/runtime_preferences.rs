use std::{io, path::PathBuf, sync::mpsc, thread};

use browser_core::RuntimePreferences;
use gpui::Global;

pub(crate) struct RuntimeSettings {
    preferences: RuntimePreferences,
    launch_acceleration: bool,
    save: Option<mpsc::Sender<RuntimePreferences>>,
    writer: Option<thread::JoinHandle<()>>,
}

impl Global for RuntimeSettings {}

impl RuntimeSettings {
    pub(super) fn load(path: PathBuf) -> io::Result<Self> {
        let preferences = RuntimePreferences::load(&path).unwrap_or_else(|error| {
            eprintln!("Sid: could not read engine preferences: {error}");
            RuntimePreferences::default()
        });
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
            preferences,
            launch_acceleration: preferences.graphics_acceleration,
            save: Some(save),
            writer: Some(writer),
        })
    }

    pub(crate) fn preferences(&self) -> RuntimePreferences {
        self.preferences
    }

    pub(crate) fn requires_restart(&self) -> bool {
        self.preferences.graphics_acceleration != self.launch_acceleration
    }

    pub(crate) fn set_graphics_acceleration(&mut self, enabled: bool) {
        self.preferences.graphics_acceleration = enabled;
        self.persist();
    }

    pub(crate) fn set_secure_dns(&mut self, dns: browser_core::SecureDns) {
        self.preferences.secure_dns = dns;
        self.persist();
    }

    fn persist(&self) {
        if let Some(writer) = &self.save {
            let _ = writer.send(self.preferences);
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
