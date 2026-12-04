use std::sync::atomic::Ordering;

use cef::{
    CefString, ImplPreferenceManager, ImplValue, PreferenceManager, preference_manager_get_global,
    value_create,
};

use super::Engine;

const KEY: &str = "performance_tuning.battery_saver_mode.state";

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum EnergySaver {
    Off = 0,
    LowBattery = 1,
    Unplugged = 2,
    Always = 3,
}

impl Engine {
    pub fn energy_saver(&self) -> Option<EnergySaver> {
        let key = CefString::from(KEY);
        let value = self
            .energy_saver_preferences(&key)?
            .preference(Some(&key))?;
        match value.int() {
            0 => Some(EnergySaver::Off),
            1 => Some(EnergySaver::LowBattery),
            2 => Some(EnergySaver::Unplugged),
            3 => Some(EnergySaver::Always),
            _ => None,
        }
    }

    pub fn set_energy_saver(&self, mode: EnergySaver) -> Result<(), &'static str> {
        let key = CefString::from(KEY);
        let manager = self
            .energy_saver_preferences(&key)
            .ok_or("This Chromium build does not expose Energy Saver.")?;
        let mut value =
            value_create().ok_or("Chromium could not create the Energy Saver preference.")?;
        if value.set_int(mode as i32) == 0
            || manager.set_preference(Some(&key), Some(&mut value), None) == 0
        {
            return Err("Chromium rejected the Energy Saver mode.");
        }
        Ok(())
    }

    fn energy_saver_preferences(&self, key: &CefString) -> Option<PreferenceManager> {
        if !self.runtime.0.ready.load(Ordering::Acquire) {
            return None;
        }
        let manager = preference_manager_get_global()?;
        (manager.can_set_preference(Some(key)) != 0).then_some(manager)
    }
}
