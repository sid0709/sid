use browser_core::{EngineEvent, NavigationCommand};
use gpui::{Context, SharedString, Window};
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;

impl BrowserWindow {
    /// The download button's ring and the list of downloads follow the files coming in, a few
    /// times a second, and a page of this window that starts a download opens the list, as
    /// Chrome's bubble opens.
    fn follow_downloads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let progress = self.engine.download_progress();
        let (drawn, at) = self.downloads_drawn;
        if progress != drawn
            || (progress.active > 0 && at.elapsed() >= std::time::Duration::from_millis(250))
        {
            self.downloads_drawn = (progress, std::time::Instant::now());
            if !self.full_agent {
                cx.notify();
            }
        }
        if self.engine.take_started_downloads()
            && window.is_window_active()
            && self.popup.is_none()
            && !self.full_agent
        {
            self.toggle_popup(crate::chrome::popup::Popup::Downloads, window, cx);
        }
    }

    /// One tick of the window: None once it is closing, else whether something happened that
    /// keeps the next ticks quick (the engine reported something, an agent works).
    pub(super) fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<bool> {
        if self.closing {
            return None;
        }
        self.apply_internal_pages(window, cx);
        if self.internal_pages.snapshot_put_off() {
            self.publish_internal_pages(cx);
        }
        self.front_carried(window, cx);
        self.watch_account(cx);
        self.watch_account_google_tab();
        self.watch_account_picture(cx);
        self.ask_sync_if_due(window, cx);
        self.poll_join_prompts(window, cx);
        self.poll_received_tab(window, cx);
        self.sync_agent_settings(window, cx);
        self.answer_vault_pages(window, cx);
        self.watch_diary(cx);
        self.watch_connections(cx);
        self.refresh_shared_profile(cx);
        self.prune_history_index(false, cx);
        self.close_ai_when_off(window, cx);
        self.watch_shield_counts(cx);
        self.watch_settings_pages(window, cx);
        self.sync_annotations(window, cx);
        self.sync_web_app(window, cx);
        let extensions_changed = self.refresh_extensions(false);
        self.watch_extension_settings();
        self.answer_extension_requests(window, cx);
        self.publish_window_layout(window);
        if extensions_changed {
            self.chrome_data_after_install();
        }
        if extensions_changed | self.refresh_extension_actions() {
            cx.notify();
        }
        // An extension was just installed: the menu of the puzzle piece opens in the window being
        // used and names it, as Chrome's bubble does. The list of downloads that showed its file
        // coming in gives way to it.
        if self.extension_bar.take_announce()
            && window.is_window_active()
            && matches!(
                self.popup,
                None | Some(crate::chrome::popup::Popup::Downloads)
            )
            && !self.full_agent
        {
            self.toggle_popup(crate::chrome::popup::Popup::Extensions, window, cx);
        }
        self.sync_extension_popup(cx);
        #[cfg(target_os = "windows")]
        if let Err(error) = self.engine.update_extensions_capture(
            cx.global::<crate::app::RuntimeSettings>()
                .preferences()
                .exclude_from_capture,
        ) {
            eprintln!("Sid: Could not update extensions window capture exclusion: {error}");
        }
        // The downloads under way, as a progress bar on this window's taskbar button.
        #[cfg(target_os = "windows")]
        crate::app::taskbar::update(window, self.engine.download_progress());
        let recent_downloads = self.engine.download_toolbar_visible();
        if recent_downloads != self.recent_downloads {
            self.recent_downloads = recent_downloads;
            if !self.full_agent {
                cx.notify();
            }
        }
        self.follow_downloads(window, cx);
        if self.sidebar.any_task() || self.runs.has_background() {
            let _ = self.engine.take_completed_downloads();
        } else if window.is_window_active() && !self.full_agent {
            let (show, files) = self.engine.take_completed_downloads();
            for path in files {
                if path.is_file()
                    && self
                        .profile
                        .preferences
                        .downloads
                        .opens_automatically(&path)
                    && let Ok(address) = url::Url::from_file_path(path)
                {
                    cx.open_url(address.as_str());
                }
            }
            if show && self.profile.preferences.downloads.show_on_completion {
                self.open_builtin("sid://settings/downloads/history", window, cx);
            }
        }
        self.ask_about_downloads(window, cx);
        self.reserve_popup_ids();
        let events = self.engine.take_events();
        let busy = !events.is_empty()
            || self.sidebar.any_task()
            || self.runs.has_background()
            || self.connections.busy();
        for event in events {
            // A web app's window sends the links that leave the app to the browser.
            let Some(event) = self.web_app_event(event, cx) else {
                continue;
            };
            // What a link's preview tells is the preview's.
            let Some(event) = self.link_preview_event(event, window, cx) else {
                continue;
            };
            match event {
                EngineEvent::FindResult { tab, count, active } => {
                    self.find_result(tab, count, active, window, cx);
                }
                EngineEvent::Permission(tab, prompt) => {
                    self.ask_site_permission(tab, prompt, window, cx)
                }
                EngineEvent::Shortcut(id, shortcut) => {
                    if self.tabs.active().is_some_and(|tab| tab.id == id) {
                        window.dispatch_action(crate::keymap::action_for(shortcut), cx);
                    }
                }
                EngineEvent::Focused(id) => {
                    if !self.full_agent
                        && self
                            .tabs
                            .active_split()
                            .is_some_and(|(left, right)| left == id || right == id)
                        && self.tabs.active().is_some_and(|tab| tab.id != id)
                    {
                        self.tabs.activate(id);
                        self.selection_changed(window, cx);
                        window.focus(&self.page_focus);
                    }
                }
                EngineEvent::PageMenu(id, menu) => self.page_menu_event(id, menu, window, cx),
                EngineEvent::OpenTab(source, address) => {
                    if !self.tabs.iter().any(|tab| tab.id == source) {
                        continue;
                    }
                    if self.parallel_popup(source, None, &address)
                        || self.scheduled_popup(source, None, &address)
                    {
                        // A background run's page opened it: handled there.
                    } else if self.sidebar.follows_popup(source) {
                        // A run's page, in front or out of sight, goes there itself.
                        self.engine
                            .command(source, NavigationCommand::Load(address));
                    } else {
                        self.tabs.open(address);
                        self.selection_changed(window, cx);
                    }
                }
                EngineEvent::OpenLink(source, address, target) => {
                    if !self.tabs.iter().any(|tab| tab.id == source) {
                        continue;
                    }
                    if !self.parallel_popup(source, None, &address)
                        && !self.scheduled_popup(source, None, &address)
                    {
                        self.open_link(source, address, target, window, cx);
                    }
                }
                EngineEvent::PopupOpened {
                    opener,
                    tab,
                    address,
                    background,
                } => self.adopt_popup(opener, tab, address, background, window, cx),
                EngineEvent::Favicon { tab, address, png } => {
                    // Taken while the tab is still on the site the icon came from.
                    if self.tabs.iter().any(|item| {
                        item.id == tab && super::favicons::same_site(&item.address, &address)
                    }) && self.favicons.update(tab, address, &png, window)
                    {
                        cx.notify();
                    }
                }
                EngineEvent::LoadFailed(id, reason) => {
                    self.sidebar.report_load_failure(id, &reason);
                    self.runs.load_failed(id, &reason);
                }
                EngineEvent::Blocked { tab, address } => {
                    self.engine.command(
                        tab,
                        NavigationCommand::Load(crate::app::policy::blocked_page(&address)),
                    );
                }
                EngineEvent::Dangerous {
                    tab,
                    address,
                    threat,
                    source,
                } => {
                    // The page was stopped before it opened; the tab shows the warning instead.
                    self.engine.command(
                        tab,
                        NavigationCommand::Load(browser_core::warning_address_from(
                            &address, threat, source,
                        )),
                    );
                }
                EngineEvent::HttpsUnavailable { tab, address } => {
                    self.offer_http(tab, address, cx);
                }
                EngineEvent::Closed(id) => {
                    self.forget_gestures(id);
                    self.forget_tab_overview(id);
                    self.history_text_tasks.remove(&id);
                    self.favicons.remove(id, window);
                    self.forget_translation(id);
                    self.forget_sign_in_offer(id);
                    self.forget_https_fallback(id, None);
                    self.forget_fill_offer(id, None);
                    self.media_tabs.remove(&id);
                    self.forget_link_preview(id, window);
                    self.discard_tab_preview(id, window);
                    if self.change_tabs(|tabs| tabs.close(id)) {
                        self.ensure_tab(window, cx);
                    }
                }
                event => {
                    let visited = match &event {
                        EngineEvent::Navigation(id, nav) if !nav.loading => Some(*id),
                        _ => None,
                    };
                    if let EngineEvent::Navigation(id, nav) = &event
                        && nav.loading
                    {
                        self.history_text_tasks.remove(id);
                    }
                    let address_changed = match &event {
                        EngineEvent::Address(id, address) => {
                            self.history_text_tasks.remove(id);
                            self.sidebar.note_visit(*id, address);
                            // A new page reports its own media; one that changed its address
                            // inside the page says again what it has.
                            if self.media_tabs.remove(id).is_some() {
                                crate::app::media::stop(cx.entity_id(), *id);
                            }
                            self.forget_https_fallback(*id, Some(address));
                            self.forget_fill_offer(*id, Some(address));
                            Some(*id)
                        }
                        _ => None,
                    };
                    if self.tabs.apply(event) {
                        if let Some(id) = address_changed {
                            self.apply_tab_mute(id);
                            self.forget_translation(id);
                            self.discard_tab_preview(id, window);
                        }
                        if let Some(id) = visited {
                            self.engine.update_internal_appearance(id, self.is_light());
                            self.discover_search(id, window, cx);
                            self.capture_tab_preview(id, window, cx);
                        }
                        let recorded = !self.kind.is_private()
                            && visited
                                .and_then(|id| self.tabs.iter().find(|tab| tab.id == id))
                                .is_some_and(|tab| {
                                    self.profile.record_visit(tab.label(), &tab.address)
                                });
                        if recorded {
                            self.save_profile();
                        }
                        if let Some(id) = visited {
                            self.capture_history_text(id, window, cx);
                        }
                        self.refresh_selected(window, cx);
                    }
                }
            }
        }
        if self.closing {
            return None;
        }
        self.poll_page_bridge(window, cx);
        self.poll_gestures(window, cx);
        self.close_panel_for_page_press(window, cx);
        self.check_private_lock(cx);
        self.poll_tab_overview(window, cx);
        // The browser window in front says which keys ask Sid from any app, whether Sid's own
        // window or its page has the keyboard.
        if !self.kind.is_private() {
            let keys = if self.uses_ai() {
                self.profile.preferences.ask_anywhere
            } else {
                browser_core::AskAnywhere::Off
            };
            crate::app::ask_anywhere::want(keys, Window::window_handle(window), cx);
        }
        // A link's preview over the page is shown in place of the pages behind it.
        let previewing = self.show_link_preview(window, cx);
        let hide_primary = previewing
            || self.out_of_sight
            || self.full_agent
            || self.tab_overview.is_open()
            || self.private_lock.locked()
            || self.shows_native_page()
            || self.shows_renderer_exit_page();
        // The corner each page of a split view gives up for its chip goes to the engine before the
        // pages are placed, so that the page's cut and where it is drawn stay in step.
        #[cfg(target_os = "macos")]
        self.engine.set_notches(&self.viewport.notches());
        let shown = [
            if previewing {
                self.link_preview_page().map(|(page, _)| page)
            } else {
                self.tabs
                    .active()
                    .filter(|_| !hide_primary)
                    .map(|tab| tab.id)
            },
            self.visible_split_partner()
                .filter(|_| !self.private_lock.locked() && !previewing && !self.out_of_sight),
        ];
        self.park_scheduled(window, &shown);
        self.park_parallel_runs(window, &shown);
        self.park_agent_runs(window, &shown);
        if previewing {
            // The preview's page is the page in front (`show_link_preview`).
        } else if hide_primary {
            if self.engine.has_active_page() {
                self.engine.focus(false);
                self.engine.hide_active();
            }
        } else if let (Some(viewport), Some(tab), Ok(parent)) = (
            self.tabs
                .active()
                .and_then(|tab| self.viewport.bounds_for(tab.id)),
            self.tabs.active(),
            HasWindowHandle::window_handle(window),
        ) {
            let error = match self.engine.show(tab.id, &tab.address, parent, viewport) {
                Ok(changed) => {
                    if changed {
                        self.apply_tab_mute(tab.id);
                        self.engine.focus(self.page_focus.is_focused(window));
                    }
                    None
                }
                Err(error) => Some(SharedString::from(error.to_string())),
            };
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            {
                self.engine.set_overlay(self.viewport.overlay());
                self.engine.set_card(self.viewport.card());
            }
            if self.error != error {
                self.error = error;
                cx.notify();
            }
        }
        self.sync_split(window);
        self.sync_devtools(window, cx);
        // An extension's side panel goes over the column the last layout drew for it.
        let panel = self.viewport.extension_panel_bounds().filter(|_| {
            !self.private_lock.locked() && !self.full_agent && !self.tab_overview.is_open()
        });
        self.engine.place_extension_panel(panel);
        // The pages of runs that are not in front keep painting out of sight; a page that is
        // shown again left the background when it was shown.
        let agent_pages = self.sidebar.run_pages();
        let runs = &self.runs;
        self.engine
            .retain_background(|tab| runs.owns(tab) || agent_pages.contains(&tab) || self.sidebar.research_owns(tab));
        let performance = &self.profile.preferences.performance;
        self.engine
            .pause_idle_tabs(performance.pause_after_minutes, |id, address| {
                runs.owns(id)
                    || self.sidebar.owns_tab(id)
                    || self.sidebar.research_owns(id)
                    || self
                        .tabs
                        .iter()
                        .find(|tab| tab.id == id)
                        .is_some_and(|tab| tab.pinned)
                    || browser_core::site_origin(address)
                        .is_some_and(|origin| performance.keep_active.contains(&origin))
            });
        self.retire_tabs(window, cx);
        self.checkpoint_session();
        self.poll_scheduled(window, cx);
        self.poll_parallel_runs(cx);
        // The panel's chats, the Full Agent's missions among them, are heard in one place; the
        // Full Agent is then handed its missions as they are now.
        self.poll_agent(window, cx);
        let visible = self.full_agent && !self.out_of_sight && !self.private_lock.locked();
        self.poll_full_preview(visible, window, cx);
        self.sync_full_missions(cx);
        // The Full Agent's Today rail, while it is shown.
        self.poll_today(cx);
        if self.sidebar.tick() {
            cx.notify();
        }
        self.sync_lasso_watch(window, cx);
        #[cfg(target_os = "linux")]
        {
            let (primary, secondary) = self.tabs.active_split().map_or_else(
                || (self.tabs.active().map(|tab| tab.id), None),
                |(left, right)| (Some(left), Some(right)),
            );
            if self
                .viewport
                .update_frames(primary, secondary, &self.engine, window)
            {
                cx.notify();
            }
        }
        Some(busy)
    }

    /// Hands what this window's pages reported through the page bridge to macOS, and runs media
    /// key commands when the Now Playing tab is in this window.
    fn poll_page_bridge(&mut self, gpui_window: &mut Window, cx: &mut Context<Self>) {
        use crate::app::{media, notifications};
        use engine_cef::PageEvent;

        let window = cx.entity_id();
        for (tab, event) in self.engine.take_page_events() {
            match event {
                PageEvent::Notification {
                    site,
                    title,
                    body,
                    tag,
                } => {
                    // A tag replaces the earlier notification with it from the same tab.
                    let group = (!tag.is_empty())
                        .then(|| format!("{}.{}.{tag}", window.as_u64(), tab.value()));
                    notifications::show(&site, &title, &body, group.as_deref());
                }
                PageEvent::Media {
                    playing,
                    active,
                    title,
                } => {
                    // Only a page with media gets the media button: one that is playing, or
                    // that has paused part way and can be resumed. A page that has played
                    // nothing, or whose media has ended, is none of the media.
                    if playing || active {
                        media::report(window, tab, playing, &title);
                        self.media_tabs.insert(tab, (playing, title));
                    } else {
                        media::stop(window, tab);
                        self.media_tabs.remove(&tab);
                    }
                    cx.notify();
                }
                PageEvent::Login {
                    origin,
                    user,
                    password,
                } => self.offer_login(tab, origin, user, password, gpui_window, cx),
                PageEvent::NewPassword { origin } => self.offer_strong_password(tab, origin, cx),
                PageEvent::FillField { origin, field } => {
                    self.suggest_fill(tab, origin, field, gpui_window, cx)
                }
                PageEvent::Gesture { phase, far, points } => {
                    self.gesture_event(tab, &phase, far, &points, gpui_window, cx)
                }
                PageEvent::Peek { address } => self.peek_link(tab, address, gpui_window, cx),
                PageEvent::Zoom { zoomed } => self.page_zoomed(tab, zoomed),
            }
        }
        // The media button goes when the last page with media does; its menu goes with it.
        if self.media_tabs.is_empty() && self.popup == Some(crate::chrome::popup::Popup::Media) {
            self.dismiss_popup();
            cx.notify();
        }
        if let Some((tab, command)) =
            media::take_command(window, |tab| self.tabs.iter().any(|item| item.id == tab))
        {
            self.engine.run_page_script(tab, command.script());
        }
    }
}
