//! A window that is a web app's: the site in a window of its own, with a slim bar (back, reload,
//! the page's name, a menu) where the tab strip, the toolbar and the sidebars would be. It is a
//! window of the profile like any other (same cookies, same settings), so everything that works
//! in a window works here; what is different is what is drawn, where links that leave the app
//! go, and that the window's place and size are remembered for the next time.
//!
//! A page the app opens as a popup (a sign-in or a payment window) opens as a second tab of this
//! window and shows over the app until it is closed, with a button for that in the bar. A link
//! to another site that the person follows opens in the profile's browser window.

use std::time::{Duration, Instant};

use browser_core::{AppBounds, EngineEvent, NavigationCommand, TabId, WebApp, web_apps};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};

use super::BrowserWindow;
use crate::{
    chrome::{self, popup::Popup},
    icons::icon,
    lively::Palette,
    toolbar::{self, chrome_button},
};

/// The height of the bar, and how long a window must sit still before its place is saved.
const BAR_HEIGHT: f32 = 44.;
const SETTLE: Duration = Duration::from_millis(1500);

/// What makes a window a web app's.
pub(crate) struct WebAppMode {
    pub(crate) id: String,
    pub(crate) name: String,
    /// The origin the app stays on.
    pub(crate) origin: String,
    /// Whether the app is in the profile's list, which keeps where its window was left. An app
    /// opened with `--app` for an address that is not in the list is not kept.
    saved: bool,
    /// The tab of the app's own page.
    pub(crate) tab: TabId,
    bounds: Option<AppBounds>,
    changed: Option<Instant>,
}

impl BrowserWindow {
    /// Makes this window the window of `app`, whose page is in `tab`.
    pub(crate) fn become_web_app(
        &mut self,
        app: &WebApp,
        saved: bool,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.web_app = Some(WebAppMode {
            id: app.id.clone(),
            name: app.name.clone(),
            origin: app.origin().unwrap_or_default(),
            saved,
            tab,
            bounds: Some(window_bounds(window)),
            changed: None,
        });
        window.set_window_title(&app.name);
        cx.notify();
    }

    /// The id of the app this window is for, if it is one.
    pub(crate) fn web_app_id(&self) -> Option<&str> {
        self.web_app.as_ref().map(|app| app.id.as_str())
    }

    /// What this window does with the engine's reports about links: a link the person followed
    /// that stays on the app's origin loads in the app's page, one that leaves it opens in the
    /// profile's browser window. Anything else goes on as it was.
    pub(super) fn web_app_event(
        &mut self,
        event: EngineEvent,
        cx: &mut Context<Self>,
    ) -> Option<EngineEvent> {
        let Some(app) = &self.web_app else {
            return Some(event);
        };
        let address = match event {
            EngineEvent::OpenTab(_, address) | EngineEvent::OpenLink(_, address, _) => address,
            other => return Some(other),
        };
        if web_apps::leaves(&app.origin, &address) {
            self.open_in_browser(address, cx);
        } else if let Some(address) = browser_core::navigation_address(&address) {
            self.engine
                .command(app.tab, NavigationCommand::Load(address));
        }
        None
    }

    /// Opens an address in the profile's browser window, as a tab.
    pub(crate) fn open_in_browser(&mut self, address: String, cx: &mut Context<Self>) {
        let id = self.kind.source_id().unwrap_or_default();
        if let Err(error) = crate::app::open_browser(Some(id), vec![address], cx) {
            eprintln!("Sid: could not open the link in the browser: {error}");
        }
    }

    /// The page that is shown, in the profile's browser window.
    pub(crate) fn open_page_in_browser(&mut self, cx: &mut Context<Self>) {
        if let Some(address) = self.tabs.active().map(|tab| tab.address.clone()) {
            self.open_in_browser(address, cx);
        }
    }

    /// Looks after what a web app's window keeps: it closes when its page is gone, and where it
    /// was left is saved once it has sat still for a moment.
    pub(super) fn sync_web_app(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(app) = self.web_app.as_mut() else {
            return;
        };
        let primary = app.tab;
        let now = window_bounds(window);
        let mut save = None;
        if app.bounds != Some(now) {
            app.bounds = Some(now);
            app.changed = Some(Instant::now());
        } else if app.saved && app.changed.is_some_and(|at| at.elapsed() >= SETTLE) {
            app.changed = None;
            save = Some(app.id.clone());
        }
        if let Some(id) = save
            && web_apps::set_bounds(&mut self.profile.web_apps, &id, now)
        {
            self.save_profile();
        }
        if self.tabs.iter().all(|tab| tab.id != primary) {
            window.dispatch_action(Box::new(crate::keymap::CloseWindow), cx);
        }
    }

    /// Closes the page the app opened as a popup, back to the app's own.
    pub(crate) fn close_app_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(primary) = self.web_app.as_ref().map(|app| app.tab) else {
            return;
        };
        let Some(open) = self
            .tabs
            .active()
            .map(|tab| tab.id)
            .filter(|id| *id != primary)
        else {
            return;
        };
        self.close(open, window, cx);
        if self.tabs.iter().any(|tab| tab.id == primary) {
            self.activate(primary, window, cx);
        }
    }

    /// What the window draws: the bar, the bars the page may ask for, and the page.
    pub(super) fn app_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let size = window.viewport_size();
        let width = size.width.to_f64() as f32;
        let height = size.height.to_f64() as f32;
        let palette = chrome::palette(self.is_light());
        let popup = self.popup;
        if popup.is_none() {
            // Nothing is drawn over the page, so nothing is cut out of it.
            self.viewport.clear_overlay();
        }
        let bar = self.app_bar(palette, window, cx);
        self.shortcut_handlers(self.key_handlers(cx), cx)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(palette.canvas))
            .text_color(rgb(palette.ink))
            .text_size(px(13.))
            .line_height(px(17.))
            .font_family(design_tokens::text::FAMILY)
            .child(bar)
            .children(self.find_bar(palette, cx))
            .children(self.https_fallback_bar(palette, cx))
            .children(self.fill_bar(palette, cx))
            .children(self.sign_in_bar(palette, cx))
            .child(
                div()
                    .relative()
                    .mx(px(chrome::GUTTER))
                    .mb(px(chrome::GUTTER))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.viewport.render(self, width, palette, window, cx)),
            )
            .when_some(popup, |root, popup| {
                root.child(
                    gpui::deferred(super::view::page_overlay(
                        self, popup, width, height, palette, window, cx,
                    ))
                    .with_priority(2),
                )
            })
    }

    fn app_bar(&mut self, palette: Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        let tab = self.tabs.active();
        let navigation = tab.map(|tab| tab.navigation).unwrap_or_default();
        let primary = self.web_app.as_ref().map(|app| app.tab);
        let in_popup = tab.is_some_and(|tab| Some(tab.id) != primary);
        let title = tab
            .map(|tab| tab.label().to_owned())
            .filter(|label| !label.is_empty())
            .or_else(|| self.web_app.as_ref().map(|app| app.name.clone()))
            .unwrap_or_default();
        let inset = chrome::window_inset(window);
        div()
            .w_full()
            .h(px(BAR_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .px(px(8.))
            .child(chrome::drag_region(inset))
            .child(
                chrome_button("arrow-back", 34., palette, navigation.can_go_back).when(
                    navigation.can_go_back,
                    |button| {
                        button.on_click(cx.listener(|view, _, _, _| {
                            view.command(NavigationCommand::Back);
                        }))
                    },
                ),
            )
            .child(
                chrome_button(
                    if navigation.loading {
                        "close"
                    } else {
                        "reload"
                    },
                    34.,
                    palette,
                    true,
                )
                .on_click(cx.listener(|view, _, _, _| view.reload(true))),
            )
            .child(
                chrome::drag_handle()
                    .h(px(BAR_HEIGHT))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .px(px(10.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(title),
                    ),
            )
            .when(in_popup, |bar| {
                bar.child(
                    chrome_button("close", 34., palette, true).on_click(cx.listener(
                        |view, _, window, cx| {
                            view.close_app_popup(window, cx);
                        },
                    )),
                )
            })
            .child(
                toolbar::round_button("app-menu", toolbar::MENU_BUTTON_SIZE, palette, true)
                    .child(icon("menu", 20., palette.ink))
                    .on_click(cx.listener(|view, _, window, cx| {
                        let position = window.mouse_position();
                        view.show_context(Popup::TabBar, position, window, cx);
                    })),
            )
    }
}

fn window_bounds(window: &Window) -> AppBounds {
    let bounds = window.bounds();
    AppBounds {
        x: bounds.origin.x.to_f64().round() as i32,
        y: bounds.origin.y.to_f64().round() as i32,
        width: bounds.size.width.to_f64().round() as i32,
        height: bounds.size.height.to_f64().round() as i32,
    }
}
