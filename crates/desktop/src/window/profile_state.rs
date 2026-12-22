use gpui::Context;

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn save_profile(&mut self) {
        let before = self.disk.as_ref().map(crate::app::ProfileWindow::revision);
        let consent_changed = self.profile_baseline.as_ref().is_some_and(|(_, previous)| {
            let (before, now) = (
                &previous.preferences.account,
                &self.profile.preferences.account,
            );
            before.sync != now.sync || before.sync_everything != now.sync_everything
        });
        let bookmarked = self
            .profile_baseline
            .as_ref()
            .is_some_and(|(_, previous)| previous.bookmarks != self.profile.bookmarks);
        self.commit_profile_changes();
        // A page that sent its icon before it was bookmarked has it for its bookmark.
        if bookmarked
            && !self.kind.is_private()
            && let Some(disk) = &self.disk
        {
            disk.icons().bookmarked(&self.profile.bookmarks);
        }
        let changed = before != self.disk.as_ref().map(crate::app::ProfileWindow::revision);
        if changed && let Some(account) = &self.account {
            if consent_changed {
                account.sync_consent_changed();
            } else {
                account.nudge_sync();
            }
        }
    }

    pub(super) fn commit_profile_changes(&mut self) {
        if self.kind.is_private() {
            return;
        }
        if let (Some(disk), Some((_, previous))) = (&self.disk, &self.profile_baseline) {
            disk.commit(previous, &self.profile);
            self.read_profile();
        }
    }

    pub(crate) fn refresh_shared_profile(&mut self, cx: &mut Context<Self>) {
        if let (Some(disk), Some((revision, _))) = (&self.disk, &self.profile_baseline)
            && *revision != disk.revision()
        {
            if self.kind.is_private() {
                let (revision, source) = disk.snapshot();
                self.profile.bookmarks.clone_from(&source.bookmarks);
                self.profile.history.clone_from(&source.history);
                self.profile.reading_list.clone_from(&source.reading_list);
                self.profile.shortcuts.clone_from(&source.shortcuts);
                self.profile_baseline = Some((revision, source));
                cx.notify();
                return;
            }
            let old_theme = self.profile.theme;
            self.read_profile();
            if self.profile.theme != old_theme {
                self.engine.set_internal_appearance(self.is_light());
            }
            cx.notify();
        }
    }

    fn read_profile(&mut self) {
        let Some(disk) = &self.disk else { return };
        let (revision, profile) = disk.snapshot();
        if self.profile.site_preferences != profile.site_preferences {
            self.engine.set_site_preferences(&profile.site_preferences);
        }
        self.engine.set_web_preferences(&profile.preferences.web);
        self.engine
            .set_limits(&profile.preferences.performance.limits());
        self.engine
            .set_download_preferences(&profile.preferences.downloads);
        let mute_changed = self.profile.muted_sites != profile.muted_sites;
        // The workspaces as this window knew them, by name, the first's included.
        let workspaces: Vec<String> = self.workspace_names().map(str::to_owned).collect();
        self.profile_baseline = Some((revision, profile.clone()));
        self.profile = profile;
        // Another window may have taken a workspace away, or this one is the first to read it.
        self.follow_workspaces(&workspaces);
        if mute_changed {
            for tab in self.tabs.iter() {
                self.apply_tab_mute(tab.id);
            }
        }
    }
}
