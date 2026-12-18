mod customize;
mod masthead;
mod shortcuts;
mod tor;

use design_tokens::radius;
use gpui::{Context, Focusable as _, ObjectFit, Window, div, prelude::*, px, rgb, rgba};

use crate::{
    chrome::shadow,
    icons::{embedded, icon},
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let height = window.viewport_size().height.to_f64() as f32;
    let palette = StartPalette::new(palette.dark);
    let color = customize::color(browser.profile.start_color);
    let focused = browser
        .home_search
        .read(cx)
        .focus_handle(cx)
        .is_focused(window);
    let mark_height = (height * 0.14)
        .min(window.viewport_size().width.to_f64() as f32 * 0.17)
        .clamp(92., 170.)
        * 1.15;
    let open = browser.start_customize;
    // A Tor window's start page says where Tor stands instead of greeting.
    let tor = matches!(browser.kind, crate::app::WindowProfile::Tor);
    div()
        .id("sid-start")
        .absolute()
        .inset_0()
        .rounded(px(13.))
        .overflow_hidden()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .pt(px(if height < 520. { 12. } else { 28. }))
        .pb(px(36.))
        .px(px(24.))
        .bg(rgb(if tor { tor::GROUND } else { palette.ground }))
        .text_color(rgb(palette.ink))
        .child(
            embedded("vignette.svg")
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill)
                .opacity(if palette.dark { 1. } else { 0.24 }),
        )
        .when(tor, |page| page.child(tor::render(palette, cx)))
        .when(!tor, |page| {
            page.child(masthead::render(browser, width, height, palette, cx))
                .child(masthead::mark(
                    mark_height,
                    color,
                    height,
                    browser.start_spin,
                    focused,
                    browser.profile.preferences.start_motion,
                ))
        })
        .child(search(browser, palette, focused, color, cx))
        .when(asks_agent(browser), |page| {
            page.child(ask(palette, color, cx))
        })
        .when(browser.profile.start_shortcuts && !tor, |page| {
            page.child(shortcuts::render(
                browser, width, height, palette, color, cx,
            ))
        })
        .child(
            div()
                .id("customize-start")
                .absolute()
                .right(px(16.))
                .bottom(px(16.))
                .size(px(38.))
                .rounded(radius::button(38.))
                .border_1()
                .border_color(rgba(palette.line))
                .bg(rgba(palette.glass))
                .flex()
                .items_center()
                .justify_center()
                .hover(move |style| style.bg(rgba(palette.hover)))
                .cursor_pointer()
                .on_click(cx.listener(|view, _, _, cx| {
                    view.start_customize = !view.start_customize;
                    cx.notify();
                }))
                .child(icon("controls", 16., palette.muted)),
        )
        .when(open, |page| {
            page.child(customize::panel(browser, palette, cx))
        })
}

fn search(
    browser: &BrowserWindow,
    palette: StartPalette,
    focused: bool,
    color: u32,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    div()
        .id("start-search-pill")
        .w_full()
        .max_w(px(640.))
        .h(px(56.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(14.))
        .px(px(20.))
        .rounded_full()
        .border_1()
        .border_color(rgba(if focused {
            (color << 8) | 0x8c
        } else {
            palette.line
        }))
        .bg(rgba(if focused {
            palette.focus
        } else {
            palette.glass
        }))
        .shadow(if focused {
            vec![
                shadow(16., 50., 0x00000088),
                shadow(0., 12., (color << 8) | 0x44),
            ]
        } else {
            vec![shadow(18., 50., palette.shadow)]
        })
        .text_size(px(16.))
        .line_height(px(20.))
        .on_click(cx.listener(|view, _, window, cx| {
            window.focus(&view.home_search.read(cx).focus_handle(cx));
            cx.notify();
        }))
        .child(icon("search", 18., palette.muted))
        .child(browser.home_search.clone())
}

/// Whether the Ask button shows: the option is on, and AI is on in a window that may use it.
fn asks_agent(browser: &BrowserWindow) -> bool {
    browser.profile.preferences.start_agent && browser.uses_ai() && !browser.kind.is_private()
}

/// The Ask button under the search box: what was typed there goes to the agent.
fn ask(palette: StartPalette, color: u32, cx: &Context<BrowserWindow>) -> impl IntoElement {
    div()
        .id("start-ask-agent")
        .mt(px(14.))
        .h(px(40.))
        .px(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(radius::button(40.))
        .border_1()
        .border_color(rgba((color << 8) | 0x55))
        .bg(rgba(palette.glass))
        .text_size(px(14.))
        .text_color(rgb(palette.ink))
        .cursor_pointer()
        .hover(move |style| style.bg(rgba(palette.hover)))
        .on_click(cx.listener(|view, _, window, cx| view.ask_from_start(window, cx)))
        .child(crate::icons::mark(14.))
        .child(t("Ask the agent"))
}

#[derive(Clone, Copy)]
struct StartPalette {
    dark: bool,
    ground: u32,
    ink: u32,
    muted: u32,
    line: u32,
    glass: u32,
    focus: u32,
    orb: u32,
    hover: u32,
    shadow: u32,
}

impl StartPalette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                ground: 0x030307,
                ink: 0xeaf0ff,
                muted: 0xb3bdd3,
                line: 0xffffff21,
                glass: 0xffffff0e,
                focus: 0xffffff13,
                orb: 0xffffff0d,
                hover: 0xffffff0d,
                shadow: 0x00000073,
            }
        } else {
            Self {
                dark,
                ground: 0xf4f6fb,
                ink: 0x18203a,
                muted: 0x4a566f,
                line: 0x18203a24,
                glass: 0xffffffb8,
                focus: 0xfffffff5,
                orb: 0x18203a0a,
                hover: 0x18203a0d,
                shadow: 0x28386424,
            }
        }
    }
}
