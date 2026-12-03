use gpui::Context;

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn save_profile(&mut self) {
        if let (Some(disk), Some((_, previous))) = (&self.disk, &self.profile_baseline) {
            disk.commit(previous, &self.profile);
            self.read_profile();
        }
    }

    pub(super) fn refresh_shared_profile(&mut self, cx: &mut Context<Self>) {
        if let (Some(disk), Some((revision, _))) = (&self.disk, &self.profile_baseline)
            && *revision != disk.revision()
        {
            self.read_profile();
            cx.notify();
        }
    }

    fn read_profile(&mut self) {
        let Some(disk) = &self.disk else { return };
        let (revision, mut profile) = disk.snapshot();
        if profile.follow_system_theme {
            profile.light = self.system_light;
        }
        if self.profile.site_preferences != profile.site_preferences {
            self.engine.set_site_preferences(&profile.site_preferences);
        }
        self.engine.set_web_preferences(&profile.preferences.web);
        self.engine
            .set_download_preferences(&profile.preferences.downloads);
        let mute_changed = self.profile.muted_sites != profile.muted_sites;
        self.profile_baseline = Some((revision, profile.clone()));
        self.profile = profile;
        if mute_changed {
            for tab in self.tabs.iter() {
                self.apply_tab_mute(tab.id);
            }
        }
    }
}
