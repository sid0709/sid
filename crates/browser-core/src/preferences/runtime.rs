use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use crate::session::{load_json, save_json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimePreferences {
    pub graphics_acceleration: bool,
    pub background_apps: bool,
    pub exclude_from_capture: bool,
    pub secure_dns: SecureDns,
}

impl Default for RuntimePreferences {
    fn default() -> Self {
        Self {
            graphics_acceleration: true,
            background_apps: cfg!(target_os = "macos"),
            exclude_from_capture: false,
            secure_dns: SecureDns::System,
        }
    }
}

impl RuntimePreferences {
    pub fn load(path: &Path) -> io::Result<Self> {
        Ok(load_json(path)?.unwrap_or_default())
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        save_json(self, path)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecureDns {
    #[default]
    System,
    Off,
    Automatic,
    Cloudflare,
    Google,
    Quad9,
}

impl SecureDns {
    pub const OPTIONS: [(Self, &'static str, &'static str); 6] = [
        (Self::System, "system", "Chromium default"),
        (Self::Off, "off", "Off"),
        (Self::Automatic, "automatic", "Automatic"),
        (Self::Cloudflare, "cloudflare", "Cloudflare"),
        (Self::Google, "google", "Google"),
        (Self::Quad9, "quad9", "Quad9"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .iter()
            .find(|(mode, _, _)| *mode == self)
            .map_or("system", |entry| entry.1)
    }
}
