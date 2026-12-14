//! The window that tabs dragged out of the strip would open as, following the pointer, as
//! Chrome's does.
//!
//! While a release would take the dragged tabs into a window of their own, that window is shown
//! where it would open: as large as it, with the grabbed tab and a picture of its page, a little
//! see-through, and moving with the pointer. Let go, the real window opens right there and this
//! one stays over it a moment while the page settles in. Over a strip, a split side or back near
//! the strip it goes, as a release there would not make a window.
//!
//! It is a window of its own (a panel at the level of menus, which takes no click and never the
//! keyboard), since it goes past the edges of the window the drag began in. The drag stays that
//! window's all along: nothing moves until the release, which `end_tab_drag` handles as before.
//! Only on macOS, where the pointer and the windows can be placed on the screen; elsewhere the
//! window opens on release, as before.

use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

use engine_cef::PageRequest;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, ObjectFit, Pixels, RenderImage, Rgba,
    SharedString, Task, Timer, WeakEntity, Window, WindowBackgroundAppearance, WindowHandle,
    WindowKind, WindowOptions, div, img, prelude::*, px, rgb, rgba,
};

use super::{BrowserWindow, new_window_origin, screen};
use crate::{app, icons::icon, lively::Palette, window::page_interaction::PageInteraction};

/// How long the window that followed the pointer stays over the one that opened where it was let
/// go, while that one draws itself and its page.
const LINGER: Duration = Duration::from_millis(260);
/// How long the picture of the dragged tab's page may take.
const PICTURE_WAIT: Duration = Duration::from_millis(1500);

/// The window that follows the pointer, from the move that first asks for it until the drag ends.
#[derive(Default)]
pub(crate) struct TearOff {
    window: Option<WindowHandle<Ghost>>,
    /// It is being made, after the move that asked for it.
    opening: bool,
    /// Where it is wanted on the screen, from the top left corner of the primary display. None
    /// while a release would not open a window.
    wanted: Option<Bounds<Pixels>>,
    /// Where the next move puts it, and whether a move is on its way already.
    target: Rc<Cell<Option<Bounds<Pixels>>>>,
    moving: Rc<Cell<bool>>,
    /// What it shows, once it was first asked for.
    look: Option<Look>,
    _picture: Option<Task<()>>,
}

/// What the window that follows the pointer shows.
#[derive(Clone)]
struct Look {
    title: SharedString,
    count: usize,
    favicon: Option<Arc<RenderImage>>,
    picture: Option<Arc<RenderImage>>,
    palette: Palette,
    canvas: Rgba,
}

impl BrowserWindow {
    /// While tabs are dragged: the window they would open as follows the pointer while a release
    /// would take them into a window of their own, and goes otherwise.
    pub(super) fn follow_with_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.tear_off_frame(window, cx);
        self.tab_drag.tear_off.wanted = wanted;
        let tear_off = &mut self.tab_drag.tear_off;
        match (wanted, tear_off.window) {
            (Some(frame), Some(handle)) => {
                tear_off.target.set(Some(frame));
                move_later(
                    handle.into(),
                    tear_off.target.clone(),
                    tear_off.moving.clone(),
                    cx,
                );
            }
            (Some(frame), None) if !tear_off.opening => {
                tear_off.opening = true;
                tear_off.target.set(Some(frame));
                if tear_off.look.is_none() {
                    let look = self.tear_off_look();
                    self.tab_drag.tear_off._picture = self.picture_dragged_tab(window, cx);
                    self.tab_drag.tear_off.look = look;
                }
                let browser = cx.weak_entity();
                cx.defer(move |cx| open(browser, cx));
            }
            (None, Some(handle)) => {
                tear_off.window = None;
                close(handle, cx);
            }
            _ => {}
        }
    }

    /// The drag ended. The window that followed the pointer goes: a moment `later` when the tabs
    /// went into a window of their own where it was, which it covers meanwhile.
    pub(super) fn end_tear_off(&mut self, later: bool, cx: &mut Context<Self>) {
        let tear_off = std::mem::take(&mut self.tab_drag.tear_off);
        let Some(handle) = tear_off.window else {
            return;
        };
        if later {
            cx.spawn(async move |_, cx| {
                Timer::after(LINGER).await;
                let _ = cx.update(|cx| close(handle, cx));
            })
            .detach();
        } else {
            close(handle, cx);
        }
    }

    /// Where the window the dragged tabs would open as is, while a release would open one: as
    /// `tab_transfer` opens it, under the pointer and kept on its display.
    fn tear_off_frame(&self, window: &Window, cx: &App) -> Option<Bounds<Pixels>> {
        if !cfg!(target_os = "macos") || self.kind.is_private() {
            return None;
        }
        let drag = self.tab_drag.active.as_ref()?;
        if !drag.away || drag.split.is_some() || drag.over.is_some() {
            return None;
        }
        let pointer = screen::pointer_now(window)?;
        let size = app::window_size(self.kind);
        Some(app::kept_on_display(size, new_window_origin(pointer), cx).0)
    }

    fn tear_off_look(&self) -> Option<Look> {
        let drag = self.tab_drag.active.as_ref()?;
        let tab = self.tabs.iter().find(|tab| tab.id == drag.grab)?;
        let palette = self.chrome_palette();
        Some(Look {
            title: tab.label().to_owned().into(),
            count: drag.carried.len(),
            favicon: self.favicons.get(tab),
            picture: self.overview_picture(tab),
            palette,
            canvas: crate::chrome::canvas(palette, self.tabs.workspace()),
        })
    }

    /// Takes a picture of the dragged tab's page, when it is the page in front, for the window
    /// that follows the pointer.
    fn picture_dragged_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Task<()>> {
        let grab = self.tab_drag.active.as_ref()?.grab;
        let tab = self.tabs.active().filter(|tab| tab.id == grab)?;
        if self.shows_start_page() || !self.engine.has_page(grab) {
            return None;
        }
        let address = tab.address.clone();
        Some(cx.spawn_in(window, async move |view, cx| {
            let request = PageInteraction {
                view,
                tab: grab,
                address,
            };
            let Some(encoded) = request
                .request(PageRequest::Screenshot, PICTURE_WAIT, cx)
                .await
                .ok()
                .and_then(|mut reply| reply["data"].take().as_str().map(str::to_owned))
            else {
                return;
            };
            let Some(picture) = cx
                .background_spawn(async move { crate::window::link_preview::picture(encoded) })
                .await
            else {
                return;
            };
            let _ = request.view.update(cx, |browser, cx| {
                let tear_off = &mut browser.tab_drag.tear_off;
                if let Some(look) = tear_off.look.as_mut() {
                    look.picture = Some(picture.clone());
                }
                if let Some(handle) = tear_off.window {
                    let _ = handle.update(cx, |ghost, _, cx| {
                        ghost.look.picture = Some(picture);
                        cx.notify();
                    });
                }
            });
        }))
    }
}

/// Makes the window that follows the pointer, if it is still wanted by the time it can be made.
fn open(browser: WeakEntity<BrowserWindow>, cx: &mut App) {
    let Some(entity) = browser.upgrade() else {
        return;
    };
    let (wanted, look, kind) = entity.update(cx, |browser, _| {
        browser.tab_drag.tear_off.opening = false;
        (
            browser.tab_drag.tear_off.wanted,
            browser.tab_drag.tear_off.look.clone(),
            browser.kind,
        )
    });
    // The tabs were let go, or came back to a strip, before it could be made.
    let (Some(frame), Some(look)) = (wanted, look) else {
        return;
    };
    let (window_bounds, display_id) =
        app::window_place(app::window_size(kind), Some(frame.origin), cx);
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        titlebar: None,
        focus: false,
        // Shown once it is where the pointer is (`move_later`).
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        #[cfg(target_os = "macos")]
        macos::configure(window);
        cx.new(|_| Ghost { look })
    });
    let handle = match opened {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("Sid: no window could follow the dragged tab: {error}");
            return;
        }
    };
    entity.update(cx, |browser, cx| {
        let tear_off = &mut browser.tab_drag.tear_off;
        if tear_off.wanted.is_none() || tear_off.window.is_some() {
            close(handle, cx);
            return;
        }
        tear_off.window = Some(handle);
        if let Some(frame) = tear_off.wanted {
            tear_off.target.set(Some(frame));
        }
        let (target, moving) = (tear_off.target.clone(), tear_off.moving.clone());
        move_later(handle.into(), target, moving, cx);
    });
}

/// Puts the window at its latest target, and shows it, once the window that is busy now is done.
/// Moves asked for meanwhile come to one.
fn move_later(
    handle: AnyWindowHandle,
    target: Rc<Cell<Option<Bounds<Pixels>>>>,
    moving: Rc<Cell<bool>>,
    cx: &mut App,
) {
    if moving.replace(true) {
        return;
    }
    cx.spawn(async move |cx| {
        moving.set(false);
        let Some(frame) = target.get() else {
            return;
        };
        #[cfg(target_os = "macos")]
        macos::place(handle, frame, cx);
        #[cfg(not(target_os = "macos"))]
        let _ = (handle, frame, cx);
    })
    .detach();
}

fn close(handle: WindowHandle<Ghost>, cx: &mut App) {
    // Taken away after the event or frame that is being handled now.
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    });
}

/// The view of the window that follows the pointer: a browser window with the grabbed tab and a
/// picture of its page.
struct Ghost {
    look: Look,
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let palette = look.palette;
        let dot = || div().size(px(12.)).rounded_full().bg(rgba(0x8080_8055));
        let mark = match look.favicon.clone() {
            Some(favicon) => img(favicon).size(px(16.)).flex_none().into_any_element(),
            None => icon("globe", 15., palette.muted)
                .flex_none()
                .into_any_element(),
        };
        let tab = div()
            .ml(px(22.))
            .h(px(30.))
            .max_w(px(280.))
            .min_w_0()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(9.))
            .bg(rgb(palette.surface))
            .child(mark)
            .child(div().min_w_0().truncate().child(look.title.clone()))
            .when(look.count > 1, |tab| {
                tab.child(
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(rgb(palette.muted))
                        .child(format!("+{}", look.count - 1)),
                )
            });
        let page = div()
            .relative()
            .flex_1()
            .min_h_0()
            .mx(px(crate::chrome::GUTTER))
            .mb(px(crate::chrome::GUTTER))
            .rounded(px(14.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(palette.line))
            .bg(rgb(palette.plate))
            .when_some(look.picture.clone(), |page, picture| {
                page.child(
                    img(picture)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(11.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(palette.outline))
            .bg(look.canvas)
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .line_height(px(17.))
            .text_color(rgb(palette.ink))
            .child(
                div()
                    .h(px(46.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(16.))
                    .gap(px(8.))
                    .child(dot())
                    .child(dot())
                    .child(dot())
                    .child(tab),
            )
            .child(page)
    }
}

#[cfg(target_os = "macos")]
mod macos {
    #![allow(unexpected_cfgs)]

    use cocoa::base::{id, nil};
    use gpui::{AnyWindowHandle, AsyncApp, Bounds, Pixels, Window};
    use objc::{msg_send, runtime::YES, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// `NSWindowCollectionBehaviorTransient`, `IgnoresCycle` and `FullScreenAuxiliary`: out of
    /// Mission Control and ⌘`, and over a window in full screen.
    const COLLECTION: usize = (1 << 3) | (1 << 6) | (1 << 8);
    /// How see-through it is, so that it reads as a window on its way.
    const ALPHA: f64 = 0.93;

    fn ns_window(window: &Window) -> Option<id> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let view: id = handle.ns_view.as_ptr().cast();
        // SAFETY: GPUI's view, live on the main thread.
        let ns_window: id = unsafe { msg_send![view, window] };
        (!ns_window.is_null()).then_some(ns_window)
    }

    /// Takes no click, so the pointer's moves still reach the window of the drag, and has a
    /// window's shadow and no window buttons.
    pub(super) fn configure(window: &Window) {
        let Some(ns_window) = ns_window(window) else {
            return;
        };
        // SAFETY: The new panel, on the main thread. None of these calls back into GPUI.
        unsafe {
            let _: () = msg_send![ns_window, setIgnoresMouseEvents: YES];
            let _: () = msg_send![ns_window, setHasShadow: YES];
            let _: () = msg_send![ns_window, setAlphaValue: ALPHA];
            let _: () = msg_send![ns_window, setCollectionBehavior: COLLECTION];
            for kind in 0..3_usize {
                let button: id = msg_send![ns_window, standardWindowButton: kind];
                if !button.is_null() {
                    let _: () = msg_send![button, setHidden: YES];
                }
            }
        }
    }

    /// Puts the window at `frame` (from the top left corner of the primary display) and shows it.
    /// Called outside any GPUI update: moving a window tells GPUI.
    pub(super) fn place(handle: AnyWindowHandle, frame: Bounds<Pixels>, cx: &mut AsyncApp) {
        let Ok(Some(ns_window)) = handle.update(cx, |_, window, _| ns_window(window)) else {
            return;
        };
        let rect = crate::window::screen::appkit_frame(frame);
        // SAFETY: The window, just seen alive, on the main thread, outside GPUI's updates.
        unsafe {
            let _: () = msg_send![ns_window, setFrame: rect display: YES];
            let _: () = msg_send![ns_window, orderFront: nil];
        }
    }
}
