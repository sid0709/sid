//! A toolbar menu in a panel of its own, on macOS.
//!
//! Drawn in the window, a menu taller than the room under its button was cut off at the window's
//! bottom edge. Here the menu is a window of its own, as a menu of the system is: a panel at the
//! level of menus, over the browser window and past its edges, and over the page, which is a
//! window of its own too. The browser window keeps the keyboard, since the panel never becomes
//! the key window, and the menu's handlers run in the browser window ([`super::listen`]). Each
//! time the browser window draws it says what the panel shows and where ([`MenuPanels::sync`]);
//! the panel measures the menu and takes its height.
//!
//! Where the screen leaves less room under the button than the menu is tall, the menu stands
//! higher up, as Chrome's does, and scrolls only where it is taller than the whole screen
//! ([`place`]).

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyWindowHandle, App, Bounds, Context, MouseButton, Render, Subscription, WeakEntity, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, canvas, div,
    point, prelude::*, px, rgb, size,
};

use super::Placement;
use crate::{chrome::popup::Popup, window::BrowserWindow};
use place::{ABOVE, Request, SIDE, Spot};

/// A browser window's panel for its toolbar menus.
#[derive(Default)]
pub(crate) struct MenuPanels {
    panel: Option<WindowHandle<MenuPanel>>,
    /// What the panel was last asked to show.
    shown: Option<Request>,
    /// The panel is being made, after the frame that asked for it.
    opening: bool,
    /// No panel could be made: the menus are drawn in the window.
    failed: bool,
    /// Takes the panel away if the browser window goes while a menu is open.
    release: Option<Subscription>,
}

impl MenuPanels {
    /// Whether the toolbar menus go in a panel: unless one could not be made.
    pub(crate) fn usable(&self) -> bool {
        !self.failed
    }

    /// Shows the toolbar menu `menu` in the panel, made for it if need be, or takes the panel
    /// away when there is none. The browser window calls this each time it draws.
    ///
    /// The panel is made, told and closed after the frame: making a window draws it, and its
    /// menu is drawn from the browser window, which is drawing now.
    pub(crate) fn sync(
        &mut self,
        menu: Option<(Popup, Placement)>,
        window: &Window,
        cx: &mut Context<BrowserWindow>,
    ) {
        let request = menu.and_then(|(popup, placement)| request(popup, placement, window));
        if menu.is_some() && request.is_none() {
            // The window's place on the screen could not be read: the menu is drawn in it.
            self.failed = true;
            cx.notify();
        }
        let Some(request) = request else {
            self.shown = None;
            if let Some(panel) = self.panel.take() {
                cx.defer(move |cx| close(panel, cx));
            }
            return;
        };
        if self.shown == Some(request) {
            return;
        }
        self.shown = Some(request);
        if let Some(panel) = self.panel {
            cx.defer(move |cx| tell(panel, request, cx));
        } else if !self.opening {
            self.opening = true;
            let browser = cx.weak_entity();
            let host = window.window_handle();
            cx.defer(move |cx| open(browser, host, cx));
        }
    }
}

/// Where the card of the menu at `placement` in `window` stands under its button on the screen,
/// and what the screen leaves free round it; None if the window's place on the screen cannot be
/// read. The screen is the one the card's right edge is on, where the menu's button is: a window
/// across two screens opens its menus on the screen of the button.
fn request(popup: Popup, placement: Placement, window: &Window) -> Option<Request> {
    let inside = placement.width - 1.;
    let (right, top, screen) = macos::to_screen(window, placement.left + inside, placement.top)?;
    Some(Request::new(
        popup,
        placement.width,
        right - f64::from(inside),
        top,
        screen,
    ))
}

fn open(browser: WeakEntity<BrowserWindow>, host: AnyWindowHandle, cx: &mut App) {
    let Some(entity) = browser.upgrade() else {
        return;
    };
    let request = entity.update(cx, |browser, _| {
        browser.menu_panel.opening = false;
        browser.menu_panel.shown
    });
    // The menu was closed before its panel could be made.
    let Some(request) = request else {
        return;
    };
    let spot = request.spot(request.room());
    let options = WindowOptions {
        // Where it goes is set once its menu is measured (`MenuPanel::render`); it is shown then.
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(spot.width as f32), px(spot.height as f32)),
        ))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        macos::configure(window);
        cx.new(|_| MenuPanel {
            browser: browser.clone(),
            host,
            request,
            placed: Rc::default(),
        })
    });
    match opened {
        Ok(panel) => {
            let release = cx.observe_release(&entity, move |_, cx| close(panel, cx));
            entity.update(cx, |browser, cx| {
                browser.menu_panel.release = Some(release);
                match browser.menu_panel.shown {
                    Some(latest) => {
                        browser.menu_panel.panel = Some(panel);
                        if latest != request {
                            cx.defer(move |cx| tell(panel, latest, cx));
                        }
                    }
                    None => cx.defer(move |cx| close(panel, cx)),
                }
            });
        }
        Err(error) => {
            eprintln!(
                "Sid: no panel could be made for a toolbar menu; it is drawn in the window: {error}"
            );
            entity.update(cx, |browser, cx| {
                browser.menu_panel.failed = true;
                cx.notify();
            });
        }
    }
}

fn tell(panel: WindowHandle<MenuPanel>, request: Request, cx: &mut App) {
    let _ = panel.update(cx, |panel, _, cx| {
        panel.request = request;
        cx.notify();
    });
}

fn close(panel: WindowHandle<MenuPanel>, cx: &mut App) {
    let _ = panel.update(cx, |_, window, _| window.remove_window());
}

/// The panel's view: the browser window's menu, and the shadow round it.
pub(crate) struct MenuPanel {
    browser: WeakEntity<BrowserWindow>,
    /// The browser window the panel belongs to, where the menu's handlers run.
    host: AnyWindowHandle,
    request: Request,
    /// Where the panel was last put. It is put again when its menu or its window moves.
    placed: Rc<Cell<Option<Spot>>>,
}

impl MenuPanel {
    /// A press beside the menu, on its shadow, is a press outside it.
    fn close_menu(&mut self, cx: &mut Context<Self>) {
        let browser = self.browser.clone();
        let popup = self.request.popup;
        let _ = self.host.update(cx, |_, window, cx| {
            browser.update(cx, |browser, cx| {
                if browser.popup == Some(popup) {
                    browser.close_popup(window, cx);
                }
            })
        });
    }
}

impl Render for MenuPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(browser) = self.browser.upgrade() else {
            window.remove_window();
            return div().into_any_element();
        };
        let request = self.request;
        let (menu, palette) = super::for_panel(self.host, || {
            browser.update(cx, |browser, cx| {
                let palette = browser.chrome_palette();
                let menu = crate::chrome::popup::panel(browser, request.popup, palette, None, cx);
                (menu.into_any_element(), palette)
            })
        });
        let placed = self.placed.clone();
        div()
            .size_full()
            // As the browser window's root sets them for the menus it draws itself.
            .font_family(design_tokens::text::FAMILY)
            .text_size(px(13.))
            .line_height(px(17.))
            .text_color(rgb(palette.ink))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|panel, _, _, cx| panel.close_menu(cx)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(ABOVE))
                    .left(px(SIDE))
                    .w(px(request.width))
                    .child(crate::chrome::popup::look::lifted(
                        request.popup,
                        palette,
                        Some(request.room()),
                        [menu],
                    ))
                    .child(
                        canvas(
                            move |bounds, window, cx| {
                                let spot = request.spot(bounds.size.height.to_f64() as f32);
                                if placed.get() != Some(spot) {
                                    let first = placed.get().is_none();
                                    placed.set(Some(spot));
                                    macos::place(window.window_handle(), spot, first, cx);
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
            .into_any_element()
    }
}

mod macos;
mod place;
