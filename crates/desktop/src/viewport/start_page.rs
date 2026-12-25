//! The start page, as the canvas draws it: light through glass. A warm ground lit by the colorway and
//! a rainbow arc at its top (`scene`); the date, a big thin clock and the greeting (`masthead`); the
//! glass field that searches or asks the agent (`field`); a row of shortcuts (`shortcuts`); and under
//! a line the space's other tabs to pick up (`recent`). Customize, at the bottom right, sets what
//! shows, the colorway and replays the opening (`customize`), in which every part rises into place
//! (`opening`).

mod customize;
mod field;
mod masthead;
mod opening;
mod recent;
mod scene;
mod shortcuts;
mod tor;

pub(crate) use field::{ASK_HINT, SEARCH_HINT};
pub(crate) use scene::asset;

use design_tokens::Tokens;
use gpui::{BoxShadow, Context, Rgba, Window, div, point, prelude::*, px, rgb};

use crate::{app::WindowProfile, lively::Palette, locale::t, window::BrowserWindow};

/// Below this width the page keeps 24 pt from its sides rather than 32, as the canvas does.
const NARROW: f32 = 620.;

/// What the start page is drawn with in the theme: the tokens, and the glass the canvas lays over
/// the light, which the tokens do not hold.
#[derive(Clone, Copy)]
struct Look {
    dark: bool,
    tk: Tokens,
    /// Under the light, while its picture loads.
    ground: Rgba,
    /// The glass of the field, the shortcuts' discs and the Customize button, and its rims.
    glass: Rgba,
    rim: Rgba,
    rim_small: Rgba,
    /// The ring round the glass in the light theme, and the shadows under it.
    edge: Option<Rgba>,
    near: Rgba,
    far: Rgba,
    far_small: Rgba,
    /// The tray of Search | Ask the agent, and the shadow of the one chosen.
    tray: Rgba,
    lift_chip: Rgba,
    /// The dashed rim of the disc that adds a shortcut.
    dash: Rgba,
    /// The greeting's ink.
    greet: Rgba,
    /// The shadows of the Customize card, and the rim of a colorway not chosen.
    panel_near: Rgba,
    panel_far: Rgba,
    swatch_rim: Rgba,
}

/// `color` with the alpha `alpha`.
fn alpha(color: u32, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..rgb(color)
    }
}

impl Look {
    fn of(dark: bool) -> Self {
        let tk = Tokens::of(dark);
        if dark {
            Self {
                dark,
                tk,
                ground: rgb(0x141311),
                glass: alpha(0x282521, 0.62),
                rim: alpha(0xFFFFFF, 0.09),
                rim_small: alpha(0xFFFFFF, 0.08),
                edge: None,
                near: alpha(0x000000, 0.),
                far: alpha(0x000000, 0.36),
                far_small: alpha(0x000000, 0.28),
                tray: alpha(0xFFFFFF, 0.06),
                lift_chip: alpha(0x000000, 0.28),
                dash: alpha(0xFFFFFF, 0.22),
                greet: rgb(0xFFFFFF),
                panel_near: alpha(0x000000, 0.192),
                panel_far: alpha(0x000000, 0.46),
                swatch_rim: alpha(0xE1EBF5, 0.184),
            }
        } else {
            Self {
                dark,
                tk,
                ground: rgb(0xF8F4ED),
                glass: alpha(0xFFFFFF, 0.66),
                rim: alpha(0xFFFFFF, 0.85),
                rim_small: alpha(0xFFFFFF, 0.9),
                edge: Some(alpha(0x15110C, 0.06)),
                near: alpha(0x15110C, 0.05),
                far: alpha(0x15110C, 0.08),
                far_small: alpha(0x15110C, 0.06),
                tray: alpha(0x15110C, 0.05),
                lift_chip: alpha(0x000000, 0.1),
                dash: alpha(0x15110C, 0.2),
                greet: rgb(0x2E2820),
                panel_near: alpha(0x000000, 0.06),
                panel_far: alpha(0x15110C, 0.2),
                swatch_rim: alpha(0x053659, 0.16),
            }
        }
    }

    /// Under the field: a hairline ring, `0 1px 2px` and `0 14px 36px`.
    fn field_lift(self) -> Vec<BoxShadow> {
        let mut layers = Vec::new();
        if let Some(edge) = self.edge {
            layers.push(ring(edge, 1.));
            layers.push(css_shadow(self.near, 1., 2., 0.));
        }
        layers.push(css_shadow(self.far, 14., 36., 0.));
        layers
    }

    /// Under the smaller glass: a fainter ring and `0 6px 16px`.
    fn small_lift(self) -> Vec<BoxShadow> {
        let mut layers = Vec::new();
        if self.edge.is_some() {
            layers.push(ring(alpha(0x15110C, 0.05), 1.));
        }
        layers.push(css_shadow(self.far_small, 6., 16., 0.));
        layers
    }
}

/// A shadow as CSS writes it: `0 {y}px {blur}px {spread}px`, its blur as the deviation GPUI takes.
fn css_shadow(color: Rgba, y: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(y)),
        blur_radius: design_tokens::blur_radius(blur),
        spread_radius: px(spread),
    }
}

/// A ring `width` wide round an element, as CSS's `0 0 0 {width}px`.
fn ring(color: Rgba, width: f32) -> BoxShadow {
    css_shadow(color, 0., 0., width)
}

pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    _window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let look = Look::of(palette.dark);
    let tor = matches!(browser.kind, WindowProfile::Tor);
    let light = customize::colorway(browser.profile.start_color);
    let motion = opening::Motion::of(browser.profile.preferences.start_motion);
    let take = browser.start_spin;
    let side = if width < NARROW { 24. } else { 32. };
    let room = (width - 2. * side).max(0.);
    let recent = if tor {
        Vec::new()
    } else {
        recent::tabs(browser)
    };
    let page = div()
        .id("sid-start")
        .absolute()
        .inset_0()
        .rounded(design_tokens::pane::RADIUS)
        .overflow_hidden()
        .text_color(look.tk.ink);
    let page = if tor {
        page.bg(rgb(tor::GROUND))
    } else {
        page.bg(look.ground)
            .child(scene::ground(look.dark, light))
            .child(opening::arc(
                scene::arc(width, look.dark, light),
                width,
                motion,
                take,
            ))
    };
    let content = div()
        .flex_1()
        .flex_shrink_0()
        .w_full()
        .pt(px(96.))
        .pb(px(44.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(40.))
        .when(tor, |content| {
            content.child(tor::render(tor::Palette::new(palette.dark), cx))
        })
        .when(!tor, |content| {
            content.children(masthead::render(browser, look, motion, take, cx))
        })
        .child(opening::rise(
            field::render(browser, look, room, cx),
            motion,
            take,
            1,
        ))
        .when(browser.profile.start_shortcuts && !tor, |content| {
            content.child(opening::rise(
                shortcuts::render(browser, look, room, cx),
                motion,
                take,
                2,
            ))
        });
    page.child(
        div()
            .id("start-scroll")
            .absolute()
            .inset_0()
            .overflow_y_scroll()
            .child(
                div()
                    .min_h_full()
                    .w_full()
                    .px(px(side))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(content)
                    .when(!recent.is_empty(), |column| {
                        column.child(opening::rise(
                            recent::render(browser, &recent, look, room, cx),
                            motion,
                            take,
                            3,
                        ))
                    }),
            ),
    )
    .child(customize::button(look, cx))
    .when(browser.start_customize, |page| {
        page.child(customize::panel(browser, look, cx))
    })
}

impl BrowserWindow {
    /// Whether the start page's field offers to ask the agent: the option is on, and AI is on in a
    /// window that may use it.
    pub(crate) fn start_offers_agent(&self) -> bool {
        self.profile.preferences.start_agent && self.uses_ai() && !self.kind.is_private()
    }

    /// Whether Return in the start page's field gives what is typed to the agent.
    pub(crate) fn start_asks_agent(&self) -> bool {
        self.start_ask && self.start_offers_agent()
    }

    /// Sets the start page's field to ask the agent (`ask`) or to search, with its words to match.
    pub(crate) fn set_start_ask(&mut self, ask: bool, cx: &mut Context<Self>) {
        self.start_ask = ask;
        let hint = t(if ask { ASK_HINT } else { SEARCH_HINT });
        self.home_search
            .update(cx, |input, cx| input.set_placeholder(hint, cx));
        cx.notify();
    }
}
