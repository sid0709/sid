use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use crate::session::{load_json, save_json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimePreferences {
    pub graphics_acceleration: bool,
}

impl Default for RuntimePreferences {
    fn default() -> Self {
        Self {
            graphics_acceleration: true,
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
