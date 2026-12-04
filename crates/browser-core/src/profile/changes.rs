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
            horizontal_tabs,
            show_full_urls,
            hide_tabs,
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
            preferences.home_url,
            preferences.open_startup_pages,
            preferences.startup_pages,
            preferences.new_tab_url,
            preferences.new_tab_search,
            preferences.start_motion,
            preferences.two_shortcut_rows,
            preferences.theme_tint,
            preferences.tab_previews.images,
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
            preferences.agent_model,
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
            preferences.web.block_third_party_cookies,
            preferences.web.preload_pages,
            preferences.web.extended_preload,
            preferences.web.shields.enabled,
            preferences.web.shields.allowed_sites,
            preferences.web.page_translation,
            preferences.web.translation_target,
            preferences.agent.planner,
            preferences.agent.summarizer,
            preferences.agent.quick_model,
            preferences.agent.deep_model,
            preferences.agent.image_model,
            preferences.agent.check_model,
            preferences.agent.search_model,
            preferences.agent.answer_depth,
            preferences.agent.view_mode,
            preferences.agent.decide_actions,
            preferences.agent.answer_language,
            preferences.agent.skills,
            preferences.agent.notes,
            preferences.agent.share_vault,
            preferences.agent.custom_skills,
            preferences.warn_on_quit,
            preferences.default_browser_dismissed,
            preferences.autofill.logins,
            preferences.autofill.cards,
            preferences.autofill.addresses,
            preferences.lasso.selection,
            preferences.lasso.area,
            preferences.lasso.selection_prompt,
            preferences.lasso.area_prompt,
            preferences.lasso.hotkey,
            preferences.lasso.shortcuts,
            preferences.lasso.next_shortcut,
            preferences.performance.pause_after_minutes,
            preferences.performance.show_inactive_ring,
            preferences.performance.keep_active,
            diary,
        );
        changed
    }
}
