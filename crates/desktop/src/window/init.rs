use super::*;

impl BrowserWindow {
    pub(crate) fn new(
        mut engine: Engine,
        tabs: Tabs,
        kind: app::WindowProfile,
        disk: Option<app::ProfileWindow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let profile_id = kind.id();
        let session_file = disk
            .as_ref()
            .and_then(|disk| disk.path())
            .map(PathBuf::from);
        let account = session_file
            .as_deref()
            .and_then(std::path::Path::parent)
            .and_then(|folder| {
                let device_name = format!("Sid ({})", std::env::consts::OS);
                app::account::for_profile(folder, &device_name)
            });
        let profile_baseline = disk.as_ref().map(app::ProfileWindow::snapshot);
        let mut profile = profile_baseline
            .as_ref()
            .map(|(_, profile)| profile.clone())
            .unwrap_or_default();
        if kind.is_private() {
            profile.use_private_defaults();
        }
        let address = cx.new(|cx| AddressBar::new(cx, visible_address(&tabs)));
        let mut sidebar = Sidebar::new(cx);
        // The agent's chats are kept with the profile, and not at all in a private window.
        sidebar.keep_in(
            session_file
                .as_deref()
                .and_then(std::path::Path::parent)
                .filter(|_| !kind.is_private())
                .map(|folder| folder.join("agent-chats")),
        );
        // The window moves by its handles, which Sid follows itself; nothing pressed in it is to
        // take it along, a tab being dragged least of all.
        drag::pin(window);
        let system_light = crate::appearance::system_is_light(window);
        let internal_pages = crate::pages::Pages::new(
            &mut engine,
            cx.global::<AgentHub>().clone(),
            &profile,
            kind.is_private(),
            kind.is_private(),
            system_light,
        );
        Self::load_web_risk(
            &engine,
            session_file.as_deref().and_then(std::path::Path::parent),
            cx,
        );
        engine.set_site_preferences(&profile.site_preferences);
        engine.set_web_preferences(&profile.preferences.web);
        engine.set_limits(&profile.preferences.performance.limits());
        engine.set_download_preferences(&profile.preferences.downloads);
        // Made with the window, not while it is drawn (`agent_home::part`).
        let rings = crate::chrome::rings::Rings::default();
        let motion = cx.new(|_| crate::chrome::rings::Motion::new(rings.clone()));
        let browser_part = agent_home::part::Part::new(cx, super::view::draw_browser);
        let mut browser = Self {
            browser_part,
            rings,
            motion,
            home_search: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", crate::locale::t("Search or enter an address"))
            }),
            popup_input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "")),
            bookmark_url: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Address")),
            settings_search: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", crate::locale::t("Search settings"))
            }),
            settings_scroll: gpui::ScrollHandle::new(),
            settings_searched: String::new(),
            run_history: None,
            settings_opened: Vec::new(),
            settings_dirty: std::cell::Cell::new(false),
            downloads_page_active: false,
            downloads_page_drawn: None,
            settings_menu: None,
            settings_fields: Default::default(),
            settings_sheet: None,
            settings_recorder: None,
            find_input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Find in page")),
            find: Default::default(),
            translation: Default::default(),
            suggestions: Default::default(),
            favicons: Default::default(),
            recent_downloads: false,
            downloads_drawn: (Default::default(), std::time::Instant::now()),
            tab_previews: Default::default(),
            tab_overview: Default::default(),
            history_text_tasks: Default::default(),
            address_new_tab: false,
            default_browser_status: None,
            default_browser_check: false,
            profile_baseline,
            disk,
            account,
            account_revision: u64::MAX,
            account_toast: None,
            aliases: None,
            kind,
            profile,
            popup: None,
            workspace_edit: None,
            site_page: SitePage::default(),
            context_submenu: None,
            popup_anchor: None,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            menu_panel: Default::default(),
            proxy_chip: Default::default(),
            #[cfg(target_os = "windows")]
            top_edge: 0.,
            #[cfg(target_os = "windows")]
            caption_clear: 0.,
            #[cfg(target_os = "windows")]
            shade: Default::default(),
            popup_openers: Default::default(),
            tab_search_folded: Default::default(),
            command_scroll: Default::default(),
            page_had_keyboard: false,
            workspace_swipe: Default::default(),
            shield_counts: None,
            page_menu: PageMenu::default(),
            navigation_lists: Default::default(),
            sign_in_offer: None,
            https_fallback: None,
            private_lock: Default::default(),
            fill_offer: None,
            fill_declined: Vec::new(),
            media_tabs: Default::default(),
            extension_bar: Default::default(),
            extension_popup: None,
            link_preview: None,
            picture: None,
            out_of_sight: false,
            rail: RailMotion::default(),
            peek: Default::default(),
            _drag: drag::adopt(window),
            horizontal_tab_scroll: HorizontalTabScroll::default(),
            tab_transitions: TabTransitions::default(),
            tab_drag: Default::default(),
            start_spin: 0,
            start_customize: false,
            start_ask: false,
            flip: Default::default(),
            clock: local_now(),
            profile_id,
            address,
            tabs,
            engine,
            session_file,
            closing: false,
            account_google: None,
            connections: Default::default(),
            mcp_sign_in: None,
            account_picture: Default::default(),
            ask_sync_after_sign_in: false,
            system_light,
            lasso_watch: Default::default(),
            lasso_selection: None,
            lasso_selecting: None,
            internal_pages,
            agent_seen: None,
            vault: None,
            last_archive_check: None,
            last_checkpoint: None,
            runs: runs::RunManager::new(cx),
            recording: None,
            replaying: None,
            gestures: Default::default(),
            error: None,
            viewport: ViewportState::default(),
            sidebar,
            agent: None,
            full_agent: false,
            #[cfg(not(target_os = "macos"))]
            page_full_screen: None,
            annotations: Default::default(),
            web_app: None,
            full: Default::default(),
            page_focus: cx.focus_handle(),
        };
        browser
            .tabs
            .fit_workspaces(browser.workspace_names().count());
        // A restored tab keeps its container, which the engine must know before it loads the page.
        let containers: Vec<_> = browser
            .tabs
            .iter()
            .filter_map(|tab| Some((tab.id, tab.container.clone()?)))
            .collect();
        for (id, name) in containers {
            browser.engine.set_container(id, Some(&name));
        }
        app::install_window_lifecycle(window, cx);
        browser.refresh_default_browser(window, cx);
        cx.observe_window_activation(window, |browser, window, cx| {
            // Windows draws every menu in a panel of its own, which goes when the window is left.
            #[cfg(target_os = "windows")]
            browser.dismiss_left_menu(window, cx);
            if window.is_window_active() {
                // The system's Reduce motion may have changed while Sid was away.
                let reduce = cx
                    .global::<app::RuntimeSettings>()
                    .preferences()
                    .reduce_motion;
                crate::chrome::motion::refresh(reduce);
                browser.refresh_default_browser(window, cx);
                if let Some(account) = &browser.account {
                    account.nudge_sync();
                    browser.sync_profile(false, window, cx);
                }
                // The key file can be changed outside Sid: look again when the person comes back.
                if !browser.kind.is_private() {
                    cx.global::<AgentHub>().touch();
                }
            } else if cfg!(target_os = "macos")
                && browser.popup.is_some_and(|popup| popup.toolbar_menu())
            {
                // A toolbar menu is a panel of its own, over every window
                // (`chrome/popup/toolbar/panel.rs`): it goes when the window is left, for the page
                // or another app, as a menu of the system does. At once, as the window may not draw
                // again soon: it may be going into the Dock.
                browser.dismiss_popup();
                #[cfg(target_os = "macos")]
                browser.menu_panel.sync(None, window, cx);
                cx.notify();
            }
        })
        .detach();
        cx.observe(&browser.find_input, |view, _, cx| view.query_find(cx))
            .detach();
        cx.observe_in(&browser.address, window, |view, _, window, cx| {
            view.request_suggestions(window, cx);
        })
        .detach();
        cx.on_blur(
            &browser.address.read(cx).focus_handle(cx),
            window,
            |view, _, cx| {
                view.address_new_tab = false;
                view.clear_suggestions(cx);
            },
        )
        .detach();
        // What is typed narrows the list of sections of Settings drawn in GPUI and shows what it
        // found, from the top.
        cx.observe(&browser.settings_search, |view, search, cx| {
            if view.native_settings().is_some() {
                let typed = search.read(cx).text().to_owned();
                if typed != view.settings_searched {
                    view.settings_scroll
                        .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
                    view.settings_searched = typed;
                }
                cx.notify();
            }
        })
        .detach();
        cx.observe(&browser.popup_input, |view, _, cx| {
            if matches!(
                view.popup,
                Some(Popup::TabSearch | Popup::AddFolder(_) | Popup::TaskManager)
            ) {
                cx.notify();
            }
        })
        .detach();
        // A name typed over a workspace's is kept when the keys go anywhere else, as they do when
        // the window is left or the page is pressed.
        cx.on_blur(
            &browser.popup_input.read(cx).focus_handle(cx),
            window,
            |view, _, cx| {
                view.settle_workspace_name(true, cx);
            },
        )
        .detach();
        #[cfg(target_os = "macos")]
        crate::icons::sync_dock_icon(window.appearance());
        cx.observe_window_appearance(window, Self::system_appearance_changed)
            .detach();
        for input in [
            &browser.address,
            &browser.home_search,
            &browser.popup_input,
            &browser.bookmark_url,
            &browser.settings_search,
            &browser.find_input,
            &browser.sidebar.input,
            browser.sidebar.model_search(),
        ] {
            let focus = input.read(cx).focus_handle(cx);
            cx.on_focus(&focus, window, |browser, _, cx| {
                browser.engine.focus(false);
                cx.notify();
            })
            .detach();
            cx.on_blur(&focus, window, |_, _, cx| cx.notify()).detach();
        }
        cx.observe(&browser.sidebar.input, |_, _, cx| cx.notify())
            .detach();
        cx.observe(browser.sidebar.files(), |_, _, cx| cx.notify())
            .detach();
        let files = browser.sidebar.files().clone();
        cx.subscribe_in(&files, window, BrowserWindow::see_waiting_picture)
            .detach();
        cx.observe(browser.sidebar.model_search(), |view, _, cx| {
            view.sidebar.model_searched(cx);
            cx.notify();
        })
        .detach();
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(Duration::from_secs(10)).await;
                if view
                    .update_in(cx, |browser, _, cx| {
                        browser.clock = local_now();
                        if browser.shows_start_page() {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |view, cx| {
            // Quick while anything happens, slower once the window is quiet (`poll_pace.rs`), and at
            // once when something waits for the tick (`bell.rs`).
            let mut pace = super::poll_pace::Pace::new(std::time::Instant::now());
            let mut bell = super::bell::Bell::new();
            let mut wait = super::poll_pace::BUSY;
            let mut fine = None;
            loop {
                bell.wait(Timer::after(wait)).await;
                let tick = view.update_in(cx, |browser, window, cx| {
                    let busy = browser.poll(window, cx)?;
                    let look = super::poll_pace::Look {
                        front: window.is_window_active(),
                        pointer: window.mouse_position(),
                        bounds: window.bounds(),
                    };
                    Some((busy, look))
                });
                let (busy, look) = match tick {
                    Ok(Some(tick)) => tick,
                    // A loop of the system's own (a menu, a drag) runs inside the app's work, which
                    // the tick waits out. It was the window's last: no page was placed after it.
                    Err(error) if error.is::<std::cell::BorrowMutError>() => continue,
                    _ => break,
                };
                wait = pace.after_tick(busy, look, std::time::Instant::now());
                // Its waits are short while things happen, and end on time then.
                fine = (wait == super::poll_pace::BUSY).then(|| {
                    fine.take()
                        .unwrap_or_else(platform_windows::fine_timers::FineTimers::hold)
                });
            }
        })
        .detach();
        if browser.account.is_some() {
            cx.spawn_in(window, async move |view, cx| {
                loop {
                    Timer::after(Duration::from_secs(2)).await;
                    if view
                        .update_in(cx, |browser, window, cx| {
                            if window.is_window_active() {
                                browser.sync_profile(false, window, cx);
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        browser.publish_internal_pages(cx);
        if browser.profile_vault(cx).is_some() {
            browser.show_vault(cx);
        }
        if kind.is_private() || !browser.tabs.window_name().is_empty() {
            browser.refresh_selected(window, cx);
        }
        window.focus(&browser.page_focus);
        browser
    }
}
