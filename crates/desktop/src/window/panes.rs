use super::*;

impl BrowserWindow {
    pub(crate) fn show_full_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.uses_ai() {
            return;
        }
        // The panel's runs go on out of sight, each in its own tab, and their chats with them.
        self.dismiss_popup();
        if self.agent.is_none() {
            let agent = cx.new(AgentHome::new);
            let browser = cx.weak_entity();
            // The person's profile at the top right, as the toolbar shows it; a private window has
            // none. Its menu is the toolbar's, in the browser.
            let profile = self.profile_id.filter(|_| !self.kind.is_private());
            let menu = browser.clone();
            agent.update(cx, |home, cx| {
                home.pastes_files(crate::sidebar::copied_files, cx);
                // The top bar's empty places move the window as the toolbar's do.
                home.moves_window(super::drag::press);
                home.on_show_browser(move |window, cx| {
                    let _ = browser.update(cx, |view, cx| view.show_browser(window, cx));
                });
                home.show_profile(
                    move |cx| {
                        profile.and_then(|id| crate::chrome::popup::toolbar::profile_badge(id, cx))
                    },
                    move |window, cx| {
                        let _ = menu.update(cx, |view, cx| {
                            view.show_browser(window, cx);
                            view.toggle_popup(Popup::Profile, window, cx);
                        });
                    },
                );
            });
            cx.subscribe_in(
                &agent,
                window,
                |view, _, request: &LiveRequest, window, cx| {
                    view.handle_full_agent(request, window, cx);
                },
            )
            .detach();
            let files = agent.read(cx).composer_files().clone();
            cx.subscribe_in(&files, window, Self::see_waiting_picture)
                .detach();
            self.agent = Some(agent);
        }
        self.full_agent = true;
        self.refresh_agent_resources(cx);
        self.engine.focus(false);
        if let Some(agent) = &self.agent {
            agent.update(cx, |home, cx| home.focus_live_prompt(window, cx));
        }
        window.refresh();
        cx.notify();
    }

    pub(crate) fn show_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.full_agent = false;
        window.focus(&self.page_focus);
        window.refresh();
        cx.notify();
    }

    /// Puts the tabs down the side if they are across the top, and across the top if they are
    /// down the side.
    pub(crate) fn toggle_tab_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.profile.horizontal_tabs = !self.profile.horizontal_tabs;
        self.profile.hide_tabs = false;
        self.save_profile();
        self.close_popup(window, cx);
    }

    /// Takes the sidebar away, or brings it back as it was (wide or collapsed). From tabs across
    /// the top it brings the sidebar in.
    pub(crate) fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        // From tabs across the top there is no sidebar to slide in from: it is simply there.
        let from = (!self.profile.horizontal_tabs).then(|| RailMode::of(&self.profile, false));
        if self.profile.horizontal_tabs {
            self.profile.horizontal_tabs = false;
            self.profile.hide_tabs = false;
        } else {
            self.profile.hide_tabs = !self.profile.hide_tabs;
        }
        self.after_rail_change(from, cx);
    }

    /// Narrows the sidebar to its icons, or widens it again: the button at the top of the
    /// sidebar. With the sidebar hidden or the tabs across the top it has nothing to narrow.
    pub(crate) fn toggle_rail_collapsed(&mut self, cx: &mut Context<Self>) {
        if self.profile.horizontal_tabs || self.profile.hide_tabs {
            return;
        }
        let from = RailMode::of(&self.profile, false);
        self.profile.collapse_tabs = !self.profile.collapse_tabs;
        self.after_rail_change(Some(from), cx);
    }

    fn after_rail_change(&mut self, from: Option<RailMode>, cx: &mut Context<Self>) {
        let to = RailMode::of(&self.profile, false);
        match from {
            Some(from) => self.rail.change(from, to),
            None => self.rail.settle(),
        }
        // The flyout was the old sidebar's: it does not carry over to the new one.
        self.peek = Default::default();
        self.dismiss_popup();
        self.save_profile();
        cx.notify();
    }
}
