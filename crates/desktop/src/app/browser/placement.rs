//! Where browser windows open on the screen.

use gpui::{App, Bounds, DisplayId, Pixels, Point, Size, WindowBounds, point, px, size};

use super::WindowProfile;

/// Where a window for tabs moved out of another opens.
#[derive(Clone, Copy)]
pub(crate) enum Opening {
    /// With its top left corner here on the screen, kept on that display, and in the middle of
    /// the screen when that is not known. It takes the keyboard.
    At(Option<Point<Pixels>>),
    /// Right at `frame` on the screen, under the `pointer` that holds its tabs (only kept from
    /// under the menu bar), and without the keyboard while they are carried.
    Held {
        frame: Bounds<Pixels>,
        pointer: Point<Pixels>,
    },
}

impl Opening {
    /// Where a browser window of `kind` opens: its bounds, and the display they are measured on.
    pub(crate) fn place(self, kind: WindowProfile, cx: &App) -> (WindowBounds, Option<DisplayId>) {
        match self {
            Self::At(origin) => window_place(window_size(kind), origin, cx),
            Self::Held { frame, pointer } => {
                let origin = under_menu_bar(frame.origin, pointer, cx);
                let display = cx
                    .displays()
                    .into_iter()
                    .find(|display| display.bounds().contains(&pointer))
                    .or_else(|| cx.primary_display());
                match display {
                    Some(display) if cfg!(target_os = "macos") => {
                        let area = display.bounds().origin;
                        (
                            WindowBounds::Windowed(Bounds::new(
                                point(origin.x - area.x, origin.y - area.y),
                                frame.size,
                            )),
                            Some(display.id()),
                        )
                    }
                    _ => (
                        WindowBounds::Windowed(Bounds::new(origin, frame.size)),
                        None,
                    ),
                }
            }
        }
    }

    pub(crate) fn takes_keyboard(self) -> bool {
        matches!(self, Self::At(_))
    }
}

/// Where a window that wants its top left corner at `origin` goes while the `pointer` holds it:
/// there, but not under the menu bar of the display the pointer is on, where its title bar could
/// not be reached. Measured from the top left corner of the primary display.
pub(crate) fn under_menu_bar(
    origin: Point<Pixels>,
    pointer: Point<Pixels>,
    cx: &App,
) -> Point<Pixels> {
    let display = cx
        .displays()
        .into_iter()
        .find(|display| display.bounds().contains(&pointer))
        .or_else(|| cx.primary_display());
    match display {
        Some(display) => point(
            origin.x,
            origin.y.max(display.bounds().top() + px(MENU_BAR)),
        ),
        None => origin,
    }
}

/// How far below the top of a display a window is kept, clear of the menu bar.
const MENU_BAR: f32 = 28.;

/// Where a window of `size` opens with its top left corner at `origin` on the screen, kept on the
/// display that corner is on, or in the middle of the screen without an `origin`. GPUI measures
/// where a window is from the corner of the display it is on, on macOS; elsewhere from the corner
/// of the screen.
pub(crate) fn window_place(
    size: Size<Pixels>,
    origin: Option<Point<Pixels>>,
    cx: &App,
) -> (WindowBounds, Option<DisplayId>) {
    let centered = || {
        (
            WindowBounds::Windowed(Bounds::centered(None, size, cx)),
            None,
        )
    };
    let Some(origin) = origin else {
        return centered();
    };
    let (bounds, display) = kept_on_display(size, origin, cx);
    let Some((area, id)) = display else {
        return (WindowBounds::Windowed(bounds), None);
    };
    if cfg!(target_os = "macos") {
        (
            WindowBounds::Windowed(Bounds::new(
                point(bounds.origin.x - area.x, bounds.origin.y - area.y),
                size,
            )),
            Some(id),
        )
    } else {
        (WindowBounds::Windowed(bounds), None)
    }
}

/// Where on the screen a window of `size` goes that wants its top left corner at `origin`: kept
/// on the display that corner is on, else the primary one, and not under the menu bar. Measured
/// from the top left corner of the primary display, with the top left corner and id of the
/// display it is kept on, when there is one.
pub(crate) fn kept_on_display(
    size: Size<Pixels>,
    origin: Point<Pixels>,
    cx: &App,
) -> (Bounds<Pixels>, Option<(Point<Pixels>, DisplayId)>) {
    let Some(display) = cx
        .displays()
        .into_iter()
        .find(|display| display.bounds().contains(&origin))
        .or_else(|| cx.primary_display())
    else {
        return (Bounds::new(origin, size), None);
    };
    // Kept on the display, and not under the menu bar, where a window's title bar could not be
    // reached.
    let area = display.bounds();
    let top = area.top() + px(28.);
    let x = origin
        .x
        .max(area.left())
        .min((area.right() - size.width).max(area.left()));
    let y = origin
        .y
        .max(top)
        .min((area.bottom() - size.height).max(top));
    (
        Bounds::new(point(x, y), size),
        Some((area.origin, display.id())),
    )
}

/// The size a browser window of `kind` opens at.
pub(crate) fn window_size(kind: WindowProfile) -> Size<Pixels> {
    if kind.is_private() {
        size(px(1180.), px(780.))
    } else {
        size(px(1280.), px(880.))
    }
}
