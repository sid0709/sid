//! What Sid's own build of CEF says about each extension's button for the page in front: its
//! badge, its hint, a picture the extension set for that page, and whether it turned the button
//! off. On stock CEF the engine says nothing and the toolbar draws the manifest's button, as
//! before (`Engine::has_extension_actions`).

use browser_core::TabId;
use gpui::Context;

use crate::window::BrowserWindow;

/// How many characters of a badge's text are drawn, as on Chrome's button.
const BADGE_CHARS: usize = 4;

/// What a badge says when the extension has not set colours: Chrome's grey, with text that reads
/// on it.
const DEFAULT_BACKGROUND: u32 = 0xFF66_6666;

impl BrowserWindow {
    /// Asks the engine for the extension buttons of the page in front when it matters: another tab
    /// came to the front, or some extension changed its button (the engine's counter moved). True
    /// when the toolbar has something new to draw. Nothing is asked where the engine is stock CEF
    /// or the window is private (it has no extension buttons).
    pub(crate) fn refresh_extension_actions(&mut self) -> bool {
        if self.kind.is_private()
            || !engine_cef::chrome_style_active()
            || !self.engine.has_extension_actions()
        {
            return self.extension_bar.clear_actions();
        }
        let Some(tab) = self.tabs.active().map(|tab| tab.id) else {
            return self.extension_bar.clear_actions();
        };
        if !self
            .extension_bar
            .actions_stale(tab, self.engine.extension_action_serial())
        {
            return false;
        }
        let snapshot = self.engine.extension_actions(tab);
        // The first read makes the engine start watching, which may move its counter: the counter
        // is taken after the read, so that this read is the one it stands for.
        let serial = self.engine.extension_action_serial();
        self.extension_bar.set_actions(tab, serial, snapshot)
    }

    /// The person picked an entry that an extension added to the page's menu: Chromium runs it, as
    /// it runs the entries of its own menu.
    pub(crate) fn run_page_menu_command(
        &mut self,
        tab: TabId,
        command: i32,
        cx: &mut Context<Self>,
    ) {
        if self.engine.run_page_menu_command(tab, command) {
            cx.notify();
        }
    }
}

/// The text on a badge: the extension's text without the spaces around it, cut to what fits.
pub(crate) fn badge_text(text: &str) -> String {
    text.trim().chars().take(BADGE_CHARS).collect()
}

/// The colours a badge is drawn in as `0xRRGGBBAA` (background, text), from the ARGB the engine
/// reports. A colour that is transparent is one the extension did not set: the background is then
/// grey, and the text is white on a dark background and black on a light one.
pub(crate) fn badge_colors(background: u32, text: u32) -> (u32, u32) {
    let background = if alpha(background) == 0 {
        DEFAULT_BACKGROUND
    } else {
        background
    };
    let text = if alpha(text) == 0 {
        if is_dark(background) {
            0xFFFF_FFFF
        } else {
            0xFF00_0000
        }
    } else {
        text
    };
    (rgba(background), rgba(text))
}

fn alpha(argb: u32) -> u8 {
    (argb >> 24) as u8
}

/// ARGB to the order GPUI's `rgba` takes: alpha moves from the top byte to the bottom one.
fn rgba(argb: u32) -> u32 {
    argb.rotate_left(8)
}

/// Whether white text reads better on `argb` than black: its luminance is under half.
fn is_dark(argb: u32) -> bool {
    let channel = |shift: u32| f32::from((argb >> shift) as u8);
    let luminance = 0.299 * channel(16) + 0.587 * channel(8) + 0.114 * channel(0);
    luminance < 127.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_shows_four_characters_without_the_spaces_around_them() {
        assert_eq!(badge_text("3"), "3");
        assert_eq!(badge_text("  12 "), "12");
        assert_eq!(badge_text("99+"), "99+");
        assert_eq!(badge_text("1234"), "1234");
        assert_eq!(badge_text("12345"), "1234");
        assert_eq!(badge_text("ON AIR"), "ON A");
        assert_eq!(badge_text(""), "");
        assert_eq!(badge_text("   "), "");
        // Characters, not bytes: a Korean or emoji badge is not cut in the middle of one.
        assert_eq!(badge_text("안녕하세요"), "안녕하세");
        assert_eq!(badge_text("🔴🟢🔵🟡🟣"), "🔴🟢🔵🟡");
    }

    #[test]
    fn colours_are_converted_from_argb_to_the_order_the_toolbar_draws_in() {
        // Opaque red background, opaque white text.
        assert_eq!(
            badge_colors(0xFFFF_0000, 0xFFFF_FFFF),
            (0xFF00_00FF, 0xFFFF_FFFF)
        );
        // Alpha is kept: a half see-through blue.
        assert_eq!(
            badge_colors(0x8000_00FF, 0xFF00_0000),
            (0x0000_FF80, 0x0000_00FF)
        );
        assert_eq!(rgba(0x1122_3344), 0x2233_4411);
        assert_eq!(alpha(0xFF00_0000), 255);
        assert_eq!(alpha(0x00FF_FFFF), 0);
    }

    #[test]
    fn a_colour_the_extension_did_not_set_is_grey_with_text_that_reads_on_it() {
        // Neither set: Chrome's grey and white text.
        assert_eq!(badge_colors(0, 0), (0x6666_66FF, 0xFFFF_FFFF));
        // Text not set on a dark background is white, on a light one black.
        assert_eq!(badge_colors(0xFF00_0000, 0).1, 0xFFFF_FFFF);
        assert_eq!(badge_colors(0xFFFF_FF00, 0).1, 0x0000_00FF);
        assert_eq!(
            badge_colors(0xFFFF_0000, 0).1,
            0xFFFF_FFFF,
            "red is dark enough for white"
        );
        assert_eq!(badge_colors(0xFFFF_FFFF, 0).1, 0x0000_00FF);
        // Text set, background not: the text stays what the extension chose.
        assert_eq!(badge_colors(0, 0xFFFF_0000), (0x6666_66FF, 0xFF00_00FF));
    }

    #[test]
    fn the_dark_test_follows_how_bright_a_colour_looks() {
        assert!(is_dark(0xFF00_0000));
        assert!(is_dark(0xFF66_6666));
        assert!(is_dark(0xFF00_00FF));
        assert!(!is_dark(0xFFFF_FFFF));
        assert!(!is_dark(0xFFFF_FF00));
        assert!(!is_dark(0xFF00_FF00));
    }
}
