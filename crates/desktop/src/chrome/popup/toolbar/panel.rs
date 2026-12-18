//! A toolbar menu in a panel of its own, on macOS.
//!
//! Drawn in the window, a menu taller than the room under its button was cut off at the window's
//! bottom edge. Here the menu is a window of its own, as a menu of the system is: a panel at the
//! level of menus, over the browser window and past its edges, and over the page, which is a
//! window of its own too. The browser window keeps the keyboard, since the panel never becomes
//! the key window, and the menu's handlers run in the browser window ([`super::listen`]). Each
//! time the browser window draws it says what the panel shows and where ([`MenuPanels::sync`]);
//! the panel measures the menu and takes its height.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyWindowHandle, App, Bounds, Context, MouseButton, Render, Subscription, WeakEntity, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, canvas, div,
    point, prelude::*, px, rgb, size,
};

use design_tokens::popup as measure;

use super::Placement;
use crate::{chrome::popup::Popup, window::BrowserWindow};

/// The room above, beside and under the menu for the shadow the panel draws round it. Above is
/// only the gap to the menu's button: the panel stays under the toolbar and never covers a button.
/// The shadow of the canvas's menus reaches 40 points to the sides and 60 below.
const ABOVE: f32 = measure::GAP;
const SIDE: f32 = 44.;
const BELOW: f32 = 64.;
/// How near the bottom of the screen the menu's own bottom edge may come.
const MARGIN: f32 = 16.;
/// The least height a menu is given under its button where the screen leaves less: it scrolls.
const LEAST_ROOM: f32 = 160.;

/// What a browser window asks its panel to show, and where.
#[derive(Clone, Copy, PartialEq)]
struct Request {
    popup: Popup,
    /// The menu's width.
    width: f32,
    /// The panel's top left corner on the screen, in AppKit's points from the bottom left of the
    /// primary screen.
    left: f64,
    top: f64,
    /// The most height the menu may take before it scrolls: down to the bottom of the screen,
    /// above the Dock.
    room: f32,
    /// How far the screen's visible part reaches under the panel's top edge, down to the Dock.
    span: f64,
}

impl Request {
    /// Where the panel goes for a menu `height` high. It never reaches under the bottom of the
    /// screen's visible part: a window that does is moved up by the system until it does not,
    /// and the panel then covers the buttons the menu hangs from.
    fn spot(&self, height: f32) -> Spot {
        let least = f64::from(ABOVE + LEAST_ROOM);
        Spot {
            left: self.left,
            top: self.top,
            width: f64::from(self.width + 2. * SIDE),
            height: f64::from(ABOVE + height + BELOW).min(self.span.max(least)),
        }
    }
}

/// Where a panel is put on the screen, in AppKit's points.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    left: f64,
    /// The panel's top edge, which stays under the button whatever the menu's height.
    top: f64,
    width: f64,
    height: f64,
}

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

/// Where the panel goes for the menu at `placement` in `window`, and how much room the screen
/// leaves under it; None if the window's place on the screen cannot be read.
fn request(popup: Popup, placement: Placement, window: &Window) -> Option<Request> {
    let (left, top, bottom) =
        macos::to_screen(window, placement.left - SIDE, placement.top - ABOVE)?;
    let room = ((top - bottom) as f32 - ABOVE - MARGIN).max(LEAST_ROOM);
    Some(Request {
        popup,
        width: placement.width,
        left: left.round(),
        top: top.round(),
        room,
        span: top.round() - bottom.round(),
    })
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
    let spot = request.spot(request.room);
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
                        Some(request.room),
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

#[cfg(test)]
mod tests {
    use super::{ABOVE, BELOW, LEAST_ROOM, MARGIN, Request, SIDE, Spot};
    use crate::chrome::popup::Popup;

    #[test]
    fn the_panel_keeps_its_top_under_the_button_and_takes_the_menus_height() {
        let request = Request {
            popup: Popup::More,
            width: 300.,
            left: 1000.,
            top: 800.,
            room: 600.,
            span: 5000.,
        };
        let short = request.spot(200.);
        let tall = request.spot(900.);
        assert_eq!(short.top, tall.top);
        assert_eq!(short.left, tall.left);
        assert_eq!(short.width, f64::from(300. + 2. * SIDE));
        assert_eq!(
            short,
            Spot {
                left: 1000.,
                top: 800.,
                width: f64::from(300. + 2. * SIDE),
                height: f64::from(ABOVE + 200. + BELOW),
            }
        );
        assert_eq!(tall.height, f64::from(ABOVE + 900. + BELOW));
    }

    /// A menu as tall as the screen leaves room for, which then scrolls, once had a panel that
    /// reached under the Dock by what the shadow takes below the card: the system moved such a
    /// window up, over the buttons the menu hangs from. The panel now ends where the screen's
    /// visible part does, however tall the menu is.
    #[test]
    fn the_panel_never_reaches_under_the_bottom_of_the_screen() {
        let span = 700.;
        let request = Request {
            popup: Popup::More,
            width: 288.,
            left: 1000.,
            top: 800.,
            // What `request` gives a menu under a button with 700 points of screen below it.
            room: span as f32 - ABOVE - MARGIN,
            span,
        };
        let spot = request.spot(request.room);
        assert!(spot.top - spot.height >= request.top - span);
        assert_eq!(spot.height, span);
        // A menu that fits with its shadow keeps the room for it.
        let short = request.spot(300.);
        assert_eq!(short.height, f64::from(ABOVE + 300. + BELOW));
        // Where the screen leaves almost nothing, the least room is still given.
        let cramped = Request {
            span: 40.,
            ..request
        };
        assert_eq!(cramped.spot(1000.).height, f64::from(ABOVE + LEAST_ROOM));
    }
}
