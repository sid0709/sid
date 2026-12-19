use super::Profile;

impl Profile {
    /// Commit only the fields a window changed since it last read the profile.
    pub fn apply_changes(&mut self, previous: &Self, edited: &Self) -> bool {
        let mut changed = false;
        macro_rules! update {
            ($($($field:ident).+),+ $(,)?) => {
                $(
                    if previous.$($field).+ != edited.$($field).+
                        && self.$($field).+ != edited.$($field).+
                    {
                        self.$($field).+ = edited.$($field).+.clone();
                        changed = true;
                    }
                )+
            };
        }
        update!(
            bookmarks,
            history,
            reading_list,
            muted_sites,
            shortcuts,
            workspaces,
            main_name,
            workspace_icons,
            horizontal_tabs,
            show_full_urls,
            hide_tabs,
            collapse_tabs,
            auto_expand_tabs,
            theme,
            accent,
            show_home_button,
            show_download_button,
            agent_panel_left,
            bookmark_bar,
            start_color,
            start_clock,
            start_greeting,
            start_shortcuts,
            search_engine,
            restore_session,
            site_preferences,
            preferences.account.server,
            preferences.account.alias_server,
            preferences.account.sync_everything,
            preferences.account.sync,
            preferences.account.bring_chrome,
            preferences.account.pending_extensions,
            preferences.account.offered_extensions,
            preferences.account.brought_extension_data,
            preferences.home_url,
            preferences.open_startup_pages,
            preferences.startup_pages,
            preferences.new_tab_url,
            preferences.new_tab_search,
            preferences.start_motion,
            preferences.two_shortcut_rows,
            preferences.start_agent,
            preferences.theme_tint,
            preferences.tab_previews.images,
            preferences.hutchpet,
            preferences.tab_previews.memory,
            preferences.downloads.directory,
            preferences.downloads.prompt,
            preferences.downloads.show_on_completion,
            preferences.downloads.auto_open_types,
            preferences.site_searches,
            preferences.site_searches_initialized,
            preferences.inactive_searches,
            preferences.dismissed_search_sites,
            preferences.default_site_search,
            preferences.search_suggestions,
            preferences.private_search_engine,
            preferences.web.zoom,
            preferences.web.site_zoom,
            preferences.web.font_size,
            preferences.web.minimum_font_size,
            preferences.web.standard_font,
            preferences.web.serif_font,
            preferences.web.sans_serif_font,
            preferences.web.fixed_font,
            preferences.web.caret_browsing,
            preferences.web.languages,
            preferences.web.spellcheck,
            preferences.web.do_not_track,
            preferences.web.https_only,
            preferences.web.safe_browsing,
            preferences.web.lock_private,
            preferences.web.focus_highlight,
            preferences.web.force_dark,
            preferences.web.user_agent,
            preferences.web.time_zone,
            preferences.web.fingerprint,
            preferences.web.fingerprint_seed,
            preferences.web.block_third_party_cookies,
            preferences.web.preload_pages,
            preferences.web.extended_preload,
            preferences.web.page_translation,
            preferences.web.translation_target,
            preferences.agent.answer_language,
            preferences.agent.skills,
            preferences.agent.skills_off,
            preferences.agent.notes,
            preferences.agent.share_vault,
            preferences.agent.custom_skills,
            preferences.agent.schedules,
            preferences.agent.routines,
            preferences.warn_on_quit,
            preferences.quit_at_once,
            preferences.ask_anywhere,
            preferences.auto_check_updates,
            preferences.default_browser_dismissed,
            preferences.autofill.logins,
            preferences.autofill.cards,
            preferences.autofill.addresses,
            preferences.autofill.save_logins,
            preferences.autofill.never_save,
            preferences.ai_off,
            preferences.history_text.enabled,
            preferences.history_text.excluded_hosts,
            preferences.clear_on_exit,
            preferences.toolbar,
            preferences.gestures.enabled,
            preferences.gestures.threshold,
            preferences.gestures.map,
            preferences.gestures.peek_links,
            preferences.lasso.selection,
            preferences.lasso.area,
            preferences.lasso.selection_prompt,
            preferences.lasso.area_prompt,
            preferences.lasso.hotkey,
            preferences.lasso.shortcuts,
            preferences.lasso.next_shortcut,
            preferences.performance.pause_after_minutes,
            preferences.performance.discard_after_hours,
            preferences.performance.archive_after_days,
            preferences.performance.show_inactive_ring,
            preferences.performance.keep_active,
            preferences.performance.sleep_after_minutes,
            preferences.performance.network,
            preferences.performance.custom_network,
            preferences.performance.cpu_slowdown,
            annotations,
            web_apps,
        );
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::Profile;

    #[test]
    fn full_text_history_requires_opt_in_and_commits_exclusions() {
        let previous: Profile = serde_json::from_str("{}").unwrap();
        assert!(!previous.preferences.history_text.enabled);
        let mut edited = previous.clone();
        edited.preferences.history_text.enabled = true;
        edited
            .preferences
            .history_text
            .set_exclusions("example.com");
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(
            stored.preferences.history_text,
            edited.preferences.history_text
        );
    }

    #[test]
    fn account_choices_are_opt_in_and_are_committed() {
        let previous: Profile = serde_json::from_str("{}").unwrap();
        assert!(previous.preferences.account.server.is_empty());
        assert!(previous.preferences.account.sync.is_empty());
        assert!(!previous.preferences.account.sync_everything);
        let mut edited = previous.clone();
        edited.preferences.account.server = "https://sync.example".into();
        edited.preferences.account.alias_server = "https://aliases.example".into();
        edited.preferences.account.sync_everything = true;
        edited.preferences.account.sync.insert("bookmarks".into());
        // Chrome to bring after the next sync, and the extensions waiting to be installed: a
        // window that sets them keeps them (they once fell away at the next read of the file).
        edited.preferences.account.bring_chrome = true;
        edited.preferences.account.pending_extensions.insert(
            "cjpalhdlnbpafiamejdnhcphjbkeiagm".into(),
            crate::PendingExtension {
                name: "uBlock Origin".into(),
                version: "1.0".into(),
            },
        );
        edited
            .preferences
            .account
            .offered_extensions
            .insert("cjpalhdlnbpafiamejdnhcphjbkeiagm".into());
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.preferences.account, edited.preferences.account);
    }

    #[test]
    fn a_windows_privacy_and_ai_choices_are_committed() {
        let previous = Profile::default();
        let mut edited = previous.clone();
        edited.preferences.ai_off = !previous.preferences.ai_off;
        edited.preferences.autofill.save_logins = !previous.preferences.autofill.save_logins;
        edited
            .preferences
            .autofill
            .never_save
            .push("https://example.com".into());
        edited.preferences.web.lock_private = !previous.preferences.web.lock_private;
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.preferences.ai_off, edited.preferences.ai_off);
        assert_eq!(
            stored.preferences.autofill.save_logins,
            edited.preferences.autofill.save_logins
        );
        assert_eq!(
            stored.preferences.autofill.never_save,
            edited.preferences.autofill.never_save
        );
        assert_eq!(
            stored.preferences.web.lock_private,
            edited.preferences.web.lock_private
        );
    }

    #[test]
    fn the_dangerous_site_warning_is_on_until_turned_off_and_is_committed() {
        let previous = Profile::default();
        assert!(previous.preferences.web.safe_browsing);
        let older: Profile = serde_json::from_str("{}").unwrap();
        assert!(older.preferences.web.safe_browsing);
        let mut edited = previous.clone();
        edited.preferences.web.safe_browsing = false;
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert!(!stored.preferences.web.safe_browsing);
    }

    #[test]
    fn the_resource_limits_are_off_until_set_and_each_is_committed() {
        use crate::{CustomNetwork, NetworkPreset};
        let previous = Profile::default();
        assert!(previous.preferences.performance.limits().is_none());
        assert_eq!(previous.preferences.performance.discard_after(), None);
        let older: Profile =
            serde_json::from_str("{\"preferences\":{\"performance\":{}}}").unwrap();
        assert!(older.preferences.performance.limits().is_none());
        let mut edited = previous.clone();
        let performance = &mut edited.preferences.performance;
        performance.network = NetworkPreset::Custom;
        performance.custom_network = CustomNetwork {
            download_kbps: 400,
            upload_kbps: 200,
            latency_ms: 300,
        };
        performance.cpu_slowdown = 4;
        performance.sleep_after_minutes = 15;
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        let kept = &stored.preferences.performance;
        assert_eq!(kept.network, NetworkPreset::Custom);
        assert_eq!(kept.custom_network.download_kbps, 400);
        assert_eq!(kept.cpu_slowdown, 4);
        assert_eq!(kept.sleep_after_minutes, 15);
        assert!(!kept.limits().is_none());
        // Each is committed on its own, and a window that left them alone keeps another's.
        for change in [
            |profile: &mut Profile| profile.preferences.performance.sleep_after_minutes = 5,
            |profile: &mut Profile| profile.preferences.performance.cpu_slowdown = 2,
            |profile: &mut Profile| profile.preferences.performance.network = NetworkPreset::Fast4G,
            |profile: &mut Profile| {
                profile.preferences.performance.custom_network.latency_ms = 20;
            },
        ] {
            let mut other = stored.clone();
            change(&mut other);
            let mut target = stored.clone();
            assert!(target.apply_changes(&stored, &other));
            assert_eq!(
                target.preferences.performance,
                other.preferences.performance
            );
        }
    }

    #[test]
    fn highlights_are_committed_and_a_private_profile_has_none() {
        use crate::HighlightColor;
        let previous = Profile::default();
        assert!(previous.annotations.is_empty());
        let older: Profile = serde_json::from_str("{}").unwrap();
        assert!(older.annotations.is_empty());
        let mut edited = previous.clone();
        let id = edited
            .annotations
            .add(
                "https://example.com/a",
                "A",
                ("some words", "before ", " after"),
                HighlightColor::Green,
                "a note",
                1,
            )
            .unwrap();
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.annotations.count(), 1);
        // A change to the note alone is noticed too, and a window that left them alone keeps them.
        let mut noted = stored.clone();
        assert!(noted.annotations.set_note(id, "a better note"));
        assert!(stored.apply_changes(&edited, &noted));
        assert_eq!(stored.annotations.find(id).unwrap().1.note, "a better note");
        let mut other = stored.clone();
        other.preferences.warn_on_quit = !other.preferences.warn_on_quit;
        assert!(stored.apply_changes(&noted, &other));
        assert_eq!(stored.annotations.count(), 1);
        // The profile is saved with them, and a profile with none saves the way it did.
        let text = serde_json::to_string(&stored).unwrap();
        assert!(text.contains("\"annotations\""));
        assert!(
            !serde_json::to_string(&previous)
                .unwrap()
                .contains("annotations")
        );
        // A private window starts from the profile but keeps no highlights.
        assert!(stored.incognito().annotations.is_empty());
    }

    #[test]
    fn web_apps_are_committed_and_a_private_profile_has_none() {
        let previous = Profile::default();
        assert!(previous.web_apps.is_empty());
        let older: Profile = serde_json::from_str("{}").unwrap();
        assert!(older.web_apps.is_empty());
        let mut edited = previous.clone();
        crate::web_apps::add(&mut edited.web_apps, "Mail", "https://mail.example.com/").unwrap();
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.web_apps.len(), 1);
        // Where the window was left is committed too, and a window that left them alone keeps them.
        let mut moved = stored.clone();
        let id = moved.web_apps[0].id.clone();
        assert!(crate::web_apps::set_bounds(
            &mut moved.web_apps,
            &id,
            crate::AppBounds {
                x: 5,
                y: 6,
                width: 900,
                height: 700
            }
        ));
        assert!(stored.apply_changes(&edited, &moved));
        assert_eq!(
            stored.web_apps[0].bounds.map(|bounds| bounds.width),
            Some(900)
        );
        let mut other = stored.clone();
        other.preferences.warn_on_quit = !other.preferences.warn_on_quit;
        assert!(stored.apply_changes(&moved, &other));
        assert_eq!(stored.web_apps.len(), 1);
        assert!(
            !serde_json::to_string(&previous)
                .unwrap()
                .contains("web_apps")
        );
        assert!(stored.incognito().web_apps.is_empty());
    }

    #[test]
    fn the_background_update_check_is_off_until_turned_on_and_is_committed() {
        let previous = Profile::default();
        assert!(!previous.preferences.auto_check_updates);
        let mut edited = previous.clone();
        edited.preferences.auto_check_updates = true;
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert!(stored.preferences.auto_check_updates);
        // A window that never touched it leaves another window's choice alone.
        let mut other = stored.clone();
        other.preferences.warn_on_quit = !other.preferences.warn_on_quit;
        assert!(stored.apply_changes(&edited, &other));
        assert!(stored.preferences.auto_check_updates);
    }

    #[test]
    fn fingerprint_protection_is_off_until_chosen_and_its_level_and_seed_are_committed() {
        use crate::FingerprintLevel;

        let previous = Profile::default();
        assert_eq!(previous.preferences.web.fingerprint, FingerprintLevel::Off);
        assert!(previous.preferences.web.fingerprint_seed.is_empty());
        // A profile written before the setting existed has it off, with no seed.
        let older: Profile = serde_json::from_str("{}").unwrap();
        assert_eq!(older.preferences.web.fingerprint, FingerprintLevel::Off);
        assert!(older.preferences.web.fingerprint_seed.is_empty());

        let mut edited = previous.clone();
        edited.preferences.web.fingerprint = FingerprintLevel::Strong;
        edited.preferences.web.fingerprint_seed = "0123456789abcdef".into();
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.preferences.web.fingerprint, FingerprintLevel::Strong);
        assert_eq!(stored.preferences.web.fingerprint_seed, "0123456789abcdef");

        // Each is committed on its own, and a window that left them alone keeps another's.
        let mut other = stored.clone();
        other.preferences.web.fingerprint = FingerprintLevel::Off;
        let mut target = stored.clone();
        assert!(target.apply_changes(&stored, &other));
        assert_eq!(target.preferences.web.fingerprint, FingerprintLevel::Off);
        assert_eq!(
            target.preferences.web.fingerprint_seed, "0123456789abcdef",
            "the seed is kept when the level goes Off"
        );
        let mut reseeded = stored.clone();
        reseeded.preferences.web.fingerprint_seed = "fedcba9876543210".into();
        let mut target = stored.clone();
        assert!(target.apply_changes(&stored, &reseeded));
        assert_eq!(target.preferences.web.fingerprint_seed, "fedcba9876543210");
        assert_eq!(target.preferences.web.fingerprint, FingerprintLevel::Strong);
        let mut unrelated = stored.clone();
        unrelated.preferences.warn_on_quit = !unrelated.preferences.warn_on_quit;
        let mut target = stored.clone();
        target.preferences.web.fingerprint = FingerprintLevel::Standard;
        assert!(target.apply_changes(&stored, &unrelated));
        assert_eq!(
            target.preferences.web.fingerprint,
            FingerprintLevel::Standard,
            "a window that never touched it leaves another window's choice alone"
        );
    }
}
