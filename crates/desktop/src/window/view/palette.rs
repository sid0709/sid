//! What the window's chrome is drawn in, and whether its tabs stand across the top.

use crate::{chrome, window::BrowserWindow};

impl BrowserWindow {
    /// The colors of the window's chrome: the theme's, with the profile's accent and tint, and a
    /// private window's own canvas.
    pub(crate) fn chrome_palette(&self) -> crate::lively::Palette {
        let mut palette = chrome::in_space(chrome::palette(self.is_light()), self.tabs.workspace());
        let private = self.kind.is_private();
        palette.accent = self.profile.accent.filter(|_| !private);
        if matches!(self.kind, crate::app::WindowProfile::Tor) {
            // A Tor window is told apart from every other at a glance: Tor's purple.
            palette.canvas = crate::window::tor::CANVAS;
            palette.accent = Some(crate::window::tor::ACCENT);
        } else if private {
            palette.canvas = 0x1d1d24;
        } else if let Some(tint) = &self.profile.preferences.theme_tint {
            palette.canvas = tint.canvas_color(palette.canvas, self.is_light());
        }
        chrome::with_surf(palette)
    }

    pub(crate) fn uses_horizontal_tabs(&self, width: f32) -> bool {
        self.profile.horizontal_tabs || width - self.sidebar.width(width) < 622.
    }
}
