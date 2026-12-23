//! A menu in a panel of its own on Windows: the toolbar's menus, and the menus opened at the
//! pointer. This is the `panel` module there (`toolbar.rs`). The Mac's is `panel.rs`, which has its
//! toolbar menus only, its context menus being the system's. Both measure with `place.rs`.
//!
//! Drawn in the window, a menu taller than the room under its button was cut off at the window's
//! bottom edge. Here the menu is a window of its own, as a menu of the system is: a panel over the
//! browser window and past its edges, and over the page, which is a window of its own too. The
//! browser window keeps the keyboard, since the panel does not take it, and the menu's handlers
//! run in the browser window ([`super::listen`]). Each time the browser window draws it says what
//! the panel shows and where ([`MenuPanels::sync`]); the panel measures the menu and takes its
//! height.
//!
//! Where the screen leaves less room under the button than the menu is tall, the menu stands
//! higher up, as Chrome's does, and scrolls only where it is taller than the whole screen
//! ([`place`]).

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, AnyWindowHandle, App, Bounds, Context, MouseButton, Render, Subscription,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, canvas, div, point, prelude::*, px, rgb, size,
};

use super::Placement;
use crate::{chrome::popup::Popup, lively::Palette, window::BrowserWindow};
use place::{ABOVE, Request, SIDE, Spot};

mod place;
mod win32;

use win32 as system;

/// A browser window's panel for its menus.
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
    /// Whether the menus go in a panel: unless one could not be made.
    pub(crate) fn usable(&self) -> bool {
        !self.failed
    }

    /// Whether the panel has the keyboard, which it should never take: a browser window that lost
    /// it to its own menu was not left, and keeps the menu.
    pub(crate) fn is_active(&self, cx: &mut App) -> bool {
        self.panel.is_some_and(|panel| {
            panel
                .update(cx, |_, window, _| window.is_window_active())
                .unwrap_or(false)
        })
    }

    /// Shows the menu `menu` in the panel, made for it if need be, or takes the panel away when
    /// there is none. The browser window calls this each time it draws.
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

/// Where the card of the menu at `placement` in `window` stands on the screen, and what the screen
/// leaves free round it; None if the window's place on the screen cannot be read. A toolbar menu's
/// screen is the one the card's right edge is on, where the menu's button is: a window across two
/// screens opens its menus on the screen of the button. A menu opened at the pointer is on the
/// pointer's.
fn request(popup: Popup, placement: Placement, window: &Window) -> Option<Request> {
    let inside = if popup.at_pointer() {
        0.
    } else {
        placement.width - 1.
    };
    let (x, top, screen) = system::to_screen(window, placement.left + inside, placement.top)?;
    Some(Request::new(
        popup,
        placement.width,
        x - f64::from(inside),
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
    let owner = host
        .update(cx, |_, window, _| system::owner(window))
        .ok()
        .flatten();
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
        let watch = system::configure(window, owner);
        // A press outside the menu asks its panel to close (`platform_windows::outside_press`).
        {
            let browser = browser.clone();
            window.on_window_should_close(cx, move |_, cx| {
                dismiss(&browser, host, cx);
                false
            });
        }
        cx.new(|cx| {
            // Should the panel have the keyboard after all, losing it puts the menu away, as
            // leaving the browser window does.
            cx.observe_window_activation(window, |panel: &mut MenuPanel, window, cx| {
                if !window.is_window_active() {
                    panel.close_menu(cx);
                }
            })
            .detach();
            MenuPanel {
                browser: browser.clone(),
                host,
                request,
                placed: Rc::default(),
                _watch: watch,
            }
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
            eprintln!("Sid: no panel could be made for a menu; it is drawn in the window: {error}");
            entity.update(cx, |browser, cx| {
                browser.menu_panel.failed = true;
                cx.notify();
            });
        }
    }
}

/// Puts away the menu in the panel of the browser window `host`, for a press outside it. Where
/// the press was in another window, which is in front now, the page is not given the keys: that
/// would bring this window back.
fn dismiss(browser: &WeakEntity<BrowserWindow>, host: AnyWindowHandle, cx: &mut App) {
    let _ = host.update(cx, |_, window, cx| {
        browser.update(cx, |browser, cx| {
            if !browser.popup.is_some_and(Popup::in_own_window) {
                return;
            }
            if window.is_window_active() {
                browser.close_popup(window, cx);
            } else {
                browser.dismiss_own_window_menu(window, cx);
            }
        })
    });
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
    /// Where the panel was last put, at what scale. It is put again when its menu or its window
    /// moves, or it goes to a screen of another scale.
    placed: Rc<Cell<Option<(Spot, f32)>>>,
    /// What watches for presses outside the menu while the panel is up.
    _watch: system::Watch,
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

/// The browser window's menu `popup`, and the colours it is drawn in. A menu opened at the pointer
/// reads the window it was opened in, `host`.
fn draw(
    browser: &mut BrowserWindow,
    popup: Popup,
    host: Option<&Window>,
    cx: &mut Context<BrowserWindow>,
) -> (AnyElement, Palette) {
    let palette = browser.chrome_palette();
    let menu = crate::chrome::popup::panel(browser, popup, palette, host, cx);
    (menu.into_any_element(), palette)
}

impl Render for MenuPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(browser) = self.browser.upgrade() else {
            window.remove_window();
            return div().into_any_element();
        };
        let request = self.request;
        let host = self.host;
        let drawn = super::for_panel(host, || {
            if request.popup.at_pointer() {
                host.update(cx, |_, host, cx| {
                    browser.update(cx, |browser, cx| {
                        draw(browser, request.popup, Some(host), cx)
                    })
                })
                .ok()
            } else {
                Some(browser.update(cx, |browser, cx| draw(browser, request.popup, None, cx)))
            }
        });
        let Some((menu, palette)) = drawn else {
            window.remove_window();
            return div().into_any_element();
        };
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
            // As a menu of the system, which a press of either button beside it closes.
            .when(request.popup.at_pointer(), |root| {
                root.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|panel, _, _, cx| panel.close_menu(cx)),
                )
            })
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
                                let now = (spot, window.scale_factor());
                                if placed.get() != Some(now) {
                                    let first = placed.get().is_none();
                                    placed.set(Some(now));
                                    system::place(window.window_handle(), host, spot, first, cx);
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
