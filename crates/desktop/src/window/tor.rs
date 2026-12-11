//! The bar of a Tor window: where Tor stands, with a line that fills as Tor connects, whether the
//! Tor Project's check service saw the window's traffic come from Tor, and that the window is not
//! Tor Browser. It stays as long as the window does. A Tor window is also drawn in Tor's purple
//! (`CANVAS`, `ACCENT`), so that it is never taken for another.

use gpui::{Context, Div, FontWeight, div, prelude::*, px, relative, rgb};

use super::BrowserWindow;
use crate::{
    app::{
        WindowProfile,
        tor::{self, Check, Status, stage},
    },
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
};

/// The ground of a Tor window's chrome.
pub(crate) const CANVAS: u32 = 0x221833;
/// Tor's purple, the accent of a Tor window.
pub(crate) const ACCENT: u32 = 0xa678ff;
/// The bar's own ground.
const PLATE: u32 = 0x34244d;
/// What went well, and what did not.
pub(crate) const GOOD: u32 = 0x5fd39a;
pub(crate) const BAD: u32 = 0xff7b7b;

/// What the bar and the start page say of Tor: a headline, and how far it has come (0 to 1).
pub(crate) fn headline(status: &Status) -> (String, f32) {
    match status {
        Status::Off | Status::Starting => (t("Starting Tor…").to_owned(), 0.02),
        Status::Connecting { percent, .. } => (
            phrase("Connecting to Tor… {}%", &[percent]),
            f32::from(*percent).clamp(2., 100.) / 100.,
        ),
        Status::Ready => (t("Connected through Tor").to_owned(), 1.),
        Status::Failed(_) => (t("Tor stopped.").to_owned(), 1.),
    }
}

/// What the check service saw, in a sentence, and its color. None while nothing is to be said.
pub(crate) fn check_line(check: &Check) -> Option<(String, u32)> {
    Some(match check {
        Check::Idle => return None,
        Check::Checking => (
            t("Asking check.torproject.org whether pages go out through Tor…").to_owned(),
            0xc9b8e8,
        ),
        Check::Through(address) if address.is_empty() => (
            t("Verified by check.torproject.org: pages go out through Tor.").to_owned(),
            GOOD,
        ),
        Check::Through(address) => (
            phrase(
                "Verified by check.torproject.org: sites see the Tor address {}, not yours.",
                &[address],
            ),
            GOOD,
        ),
        Check::NotThrough(_) => (
            t("check.torproject.org says this request did not come through Tor. Do not use this window.").to_owned(),
            BAD,
        ),
        Check::Failed(why) => (phrase("The check could not be done: {}", &[why]), BAD),
    })
}

impl BrowserWindow {
    /// Tor or its download moved on: a Tor window draws its bar again, and Settings > Tor, when it
    /// is the tab in front, is loaded again to show where things stand.
    pub(crate) fn tor_changed(&self, cx: &mut Context<Self>) {
        if matches!(self.kind, WindowProfile::Tor) {
            cx.notify();
        }
        if self
            .tabs
            .active()
            .is_some_and(|tab| shows_tor_settings(&tab.address))
        {
            self.command(browser_core::NavigationCommand::Reload);
        }
    }

    /// Opens the Tor Project's check page in a new tab of this window: it says whether the page
    /// came through Tor.
    pub(crate) fn open_tor_check(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.open_url(tor::CHECK_PAGE.to_owned(), true, window, cx);
    }

    pub(super) fn tor_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        if !matches!(self.kind, WindowProfile::Tor) {
            return None;
        }
        let view = tor::published();
        let (status, filled) = headline(&view.status);
        let (detail, detail_color) = match &view.status {
            Status::Connecting { percent, .. } => {
                let step = stage::step(*percent);
                (
                    phrase(
                        "Step {} of 4: {}",
                        &[&(step + 1), &t(stage::STEPS[step])],
                    ),
                    0xc9b8e8,
                )
            }
            Status::Failed(why) => (why.lines().next().unwrap_or_default().to_owned(), BAD),
            Status::Ready => check_line(&view.check).unwrap_or_else(|| {
                (stage::connected_meaning().to_owned(), 0xc9b8e8)
            }),
            Status::Off | Status::Starting => (
                t("Nothing this window loads leaves your computer until Tor is connected.")
                    .to_owned(),
                0xc9b8e8,
            ),
        };
        let line = match &view.status {
            Status::Failed(_) => BAD,
            Status::Ready if matches!(view.check, Check::Through(_)) => GOOD,
            _ => ACCENT,
        };
        let button = |id: &'static str, label: &'static str| {
            crate::toolbar::round_button(id, 24., palette, true)
                .px(px(12.))
                .w_auto()
                .child(t(label))
        };
        let failed = matches!(view.status, Status::Failed(_));
        let ready = matches!(view.status, Status::Ready);
        Some(
            div()
                .relative()
                .overflow_hidden()
                .mx(px(8.))
                .mb(px(4.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(0x4a3470))
                .bg(rgb(PLATE))
                .text_color(rgb(0xf4efff))
                .child(
                    div()
                        .h(px(40.))
                        .px(px(12.))
                        .flex()
                        .gap(px(8.))
                        .items_center()
                        .child(icon("shield", 16., ACCENT))
                        .child(
                            div()
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(status),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(rgb(detail_color))
                                .child(detail),
                        )
                        .when(failed, |bar| {
                            bar.child(
                                button("tor-retry", "Try again").on_click(cx.listener(
                                    |_, _, _, cx| {
                                        tor::act(tor::Action::Retry, cx);
                                    },
                                )),
                            )
                        })
                        .when(ready, |bar| {
                            bar.child(button("tor-test", "Test in a page").on_click(
                                cx.listener(|browser, _, window, cx| {
                                    browser.open_tor_check(window, cx);
                                }),
                            ))
                        })
                        .child(button("tor-details", "Details").on_click(cx.listener(
                            |browser, _, window, cx| {
                                browser.open_builtin("sid://settings/tor", window, cx);
                            },
                        ))),
                )
                .child(
                    div()
                        .px(px(12.))
                        .pb(px(7.))
                        .text_size(px(11.5))
                        .text_color(rgb(0xb7a6d6))
                        .truncate()
                        .child(t("This is not Tor Browser: it does not hide that it is Sid or what your browser reveals about itself.")),
                )
                // How far Tor has come, as a line along the bottom of the bar.
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .bottom_0()
                        .h(px(3.))
                        .w(relative(filled))
                        .bg(rgb(line)),
                ),
        )
    }
}

/// Whether an address is Settings > Tor Window.
fn shows_tor_settings(address: &str) -> bool {
    address
        .strip_prefix("sid://settings/tor")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['?', '#']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tor_page_of_settings_is_loaded_again() {
        assert!(shows_tor_settings("sid://settings/tor"));
        assert!(shows_tor_settings("sid://settings/tor#status"));
        assert!(!shows_tor_settings("sid://settings/torrent"));
        assert!(!shows_tor_settings("sid://settings/apply/tor-install?back=tor"));
        assert!(!shows_tor_settings("https://example.com/sid://settings/tor"));
    }

    #[test]
    fn the_bar_fills_as_tor_connects_and_says_what_the_check_saw() {
        let connecting = Status::Connecting {
            percent: 45,
            summary: "Loading relay descriptors".into(),
        };
        let (_, filled) = headline(&connecting);
        assert!((filled - 0.45).abs() < f32::EPSILON);
        assert_eq!(headline(&Status::Ready).1, 1.);
        assert_eq!(check_line(&Check::Idle), None);
        let (said, color) = check_line(&Check::Through("185.220.101.4".into())).unwrap();
        assert!(said.contains("185.220.101.4"), "{said}");
        assert_eq!(color, GOOD);
        assert_eq!(check_line(&Check::NotThrough(String::new())).unwrap().1, BAD);
    }
}
