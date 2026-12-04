use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_performance(&mut self, action: &str, field: super::Field<'_>) -> bool {
        let value = field("value");
        let perf = &mut self.preferences.performance;
        match action {
            "inactive-ring" => {
                let Some(enabled) = super::toggle(value) else {
                    return false;
                };
                perf.show_inactive_ring = enabled;
            }
            "preload-level" => {
                self.preferences.web.extended_preload = match value {
                    "standard" => false,
                    "extended" => true,
                    _ => return false,
                };
            }
            "memory-saver" => match value {
                "on" if perf.pause_after_minutes == 0 => perf.pause_after_minutes = 30,
                "on" => (),
                "off" => perf.pause_after_minutes = 0,
                _ => return false,
            },
            "pause-tabs" => {
                let Ok(minutes) = value.parse::<u16>() else {
                    return false;
                };
                if !matches!(minutes, 0 | 5 | 15 | 30 | 60) {
                    return false;
                }
                perf.pause_after_minutes = minutes;
            }
            "discard-tabs" => {
                let Ok(hours) = value.parse::<u16>() else {
                    return false;
                };
                if !matches!(hours, 0 | 2 | 4 | 6) {
                    return false;
                }
                perf.discard_after_hours = hours;
            }
            "archive-tabs" => {
                let Ok(days) = value.parse::<u16>() else {
                    return false;
                };
                if !matches!(days, 0 | 1 | 7 | 30) {
                    return false;
                }
                perf.archive_after_days = days;
            }
            "keep-site-active" => {
                let Some(origin) = browser_core::site_origin(value) else {
                    return false;
                };
                if perf.keep_active.len() >= 100 {
                    return false;
                }
                perf.keep_active.insert(origin);
            }
            "edit-active-site" => {
                let previous = field("original");
                let Some(origin) = browser_core::site_origin(value) else {
                    return false;
                };
                if !perf.keep_active.remove(previous) {
                    return false;
                }
                perf.keep_active.insert(origin);
            }
            "remove-active-site" => {
                perf.keep_active.remove(value);
            }
            _ => return false,
        }
        true
    }
}
