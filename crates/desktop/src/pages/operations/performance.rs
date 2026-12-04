use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_performance(&mut self, action: &str, value: &str) -> bool {
        let perf = &mut self.preferences.performance;
        match action {
            "pause-tabs" => {
                let Ok(minutes) = value.parse::<u16>() else {
                    return false;
                };
                if !matches!(minutes, 0 | 5 | 15 | 30 | 60) {
                    return false;
                }
                perf.pause_after_minutes = minutes;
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
            "remove-active-site" => {
                perf.keep_active.remove(value);
            }
            _ => return false,
        }
        true
    }
}
