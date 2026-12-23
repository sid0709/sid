//! Windows' parts of the window's view. The system's caption buttons stand at the top right of the
//! chrome, which leaves them room (`caption.rs`), and a menu opened at the pointer stands in a
//! panel of its own, as the toolbar's menus do.

use gpui::{AnyElement, Context, Deferred, IntoElement, Window, deferred};

use super::{BrowserWindow, banner::with_debugging_banner, overlay};
use crate::{
    chrome::{self, popup, tabs},
    lively::Palette,
    window::caption::{self, Room},
};

impl BrowserWindow {
    /// The private lock's screen, under the system's buttons.
    pub(super) fn locked_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = chrome::palette(self.is_light());
        let screen = with_debugging_banner(self.lock_screen(cx));
        caption::below(window, palette.canvas, palette.dark, screen)
    }

    /// Every tab at once, under the system's buttons.
    pub(super) fn overview_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.chrome_palette();
        let screen = with_debugging_banner(self.tab_overview_view(window, cx));
        caption::below(window, Self::overview_backdrop(palette), palette.dark, screen)
    }

    /// Has the system's buttons stand on the chrome's canvas.
    pub(super) fn paint_caption(&self, window: &Window) {
        if self.picture.is_some() {
            // A picture shown large is dark in both themes, and its bar is the window's top row.
            return caption::paint(window, agent_home::picture::GROUND, true);
        }
        let palette = self.chrome_palette();
        caption::paint(window, palette.canvas, palette.dark);
    }

    /// The system's buttons take the window's top right corner: the panel stands under them when it
    /// is there, `beside` wide, and the top row stops short of what it leaves of them. A maximized
    /// window reaches above the screen, so everything begins under the screen's edge. The rows read
    /// the two measures kept here.
    pub(super) fn make_caption_room(&mut self, window: &Window, beside: f32) -> Room {
        let room = caption::room(window);
        self.top_edge = room.hidden;
        self.caption_clear = (room.width - beside).max(0.);
        room
    }

    /// The strip of tabs as the window's top row, ending short of the system's buttons.
    pub(super) fn strip_beside_buttons(
        &mut self,
        width: f32,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let clear = self.caption_clear;
        let strip = tabs::horizontal(self, width - clear, palette, window, cx);
        caption::clear_of(clear, strip)
    }

    /// What closes a menu that stands in a panel at the pointer when the window is pressed.
    pub(super) fn pointer_menu_press(
        &self,
        popup: popup::Popup,
        width: f32,
        cx: &Context<Self>,
    ) -> Deferred {
        let placement = overlay::pointer_placement(self, popup, width);
        let outside = popup::toolbar::press_outside_pointer_menu(popup, placement, cx);
        deferred(outside.into_any_element()).with_priority(2)
    }
}
