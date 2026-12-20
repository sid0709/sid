//! Customize, at the start page's bottom right, as the canvas draws it: a button of glass, and the
//! card it opens with what the page shows (the time, the date and greeting, the shortcuts, Ask the
//! agent), the colorway of the light, and Replay the opening.

use std::time::Duration;

use browser_core::Profile;
use design_tokens::text;
use design_ui::{Switch, Ui};
use gpui::{
    Animation, AnimationExt as _, Context, FontWeight, Rgba, Stateful, div, prelude::*, px, rgb,
};

use super::{Look, css_shadow, ring};
use crate::{chrome::plain, icons::icon, locale::t, window::BrowserWindow};

/// Where a row of the card keeps what it turns on or off in the profile.
type Setting = fn(&mut Profile) -> &mut bool;

/// The colorways' light, by the number the profile keeps: orange, blue, green and pink.
const COLORS: [u32; 4] = [0xFBAF58, 0x5685FB, 0x58FB9C, 0xFB58FB];
/// The colorway with no light of its own.
pub(super) const NO_LIGHT: usize = 4;
/// The colorways as the card lists them, with the number the profile keeps for each.
const COLORWAYS: [(usize, &str); 5] = [
    (NO_LIGHT, "None"),
    (0, "Orange"),
    (1, "Blue"),
    (2, "Green"),
    (3, "Pink"),
];

/// The light of the colorway the profile keeps as `index`: none for None, blue for a number Sid
/// does not know.
pub(super) fn colorway(index: usize) -> Option<u32> {
    if index == NO_LIGHT {
        return None;
    }
    Some(COLORS.get(index).copied().unwrap_or(COLORS[1]))
}

/// The button: glass, 34 pt tall, 20 pt in from the corner.
pub(super) fn button(look: Look, cx: &Context<BrowserWindow>) -> Stateful<gpui::Div> {
    div()
        .id("customize-start")
        .absolute()
        .right(px(20.))
        .bottom(px(20.))
        .h(px(34.))
        .pl(px(10.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(7.))
        .rounded(px(10.))
        .bg(look.glass)
        .border_1()
        .border_color(look.rim_small)
        .shadow(look.small_lift())
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(look.tk.ink_secondary)
        .cursor_pointer()
        .child(icon("controls", 15., plain(look.tk.ink_secondary)))
        .child(t("Customize"))
        .on_click(cx.listener(|view, _, _, cx| {
            view.start_customize = !view.start_customize;
            cx.notify();
        }))
}

/// The card over the button: 300 wide, 18 round, with its rows.
pub(super) fn panel(
    browser: &BrowserWindow,
    look: Look,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let tk = look.tk;
    let ui = Ui::new(tk, text::FAMILY);
    let profile = &browser.profile;
    let toggles: [(&'static str, bool, Setting); 4] = [
        ("Time", profile.start_clock, |p| &mut p.start_clock),
        ("Date and greeting", profile.start_greeting, |p| {
            &mut p.start_greeting
        }),
        ("Shortcuts", profile.start_shortcuts, |p| {
            &mut p.start_shortcuts
        }),
        ("Ask the agent", profile.preferences.start_agent, |p| {
            &mut p.preferences.start_agent
        }),
    ];
    div()
        .id("start-options")
        .absolute()
        .right(px(20.))
        .bottom(px(64.))
        .w(px(300.))
        .p(px(8.))
        .flex()
        .flex_col()
        .occlude()
        .rounded(px(18.))
        .bg(tk.card)
        .shadow(vec![
            ring(tk.hairline, 1.),
            css_shadow(look.panel_near, 2., 2., 0.),
            css_shadow(look.panel_far, 18., 44., 0.),
        ])
        .text_color(tk.ink)
        .child(
            div()
                .px(px(10.))
                .pt(px(8.))
                .pb(px(6.))
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("Start page")),
        )
        .children(
            toggles
                .into_iter()
                .enumerate()
                .map(|(index, (label, on, setting))| {
                    toggle(ui, index, label, on, setting, look, cx)
                }),
        )
        .child(separator(look, 6., 6.))
        .child(
            div()
                .px(px(10.))
                .pt(px(4.))
                .pb(px(2.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tk.ink_secondary)
                .child(t("Colorway")),
        )
        .child(
            div()
                .flex()
                .gap(px(2.))
                .px(px(4.))
                .pt(px(2.))
                .pb(px(4.))
                .children(
                    COLORWAYS
                        .into_iter()
                        .map(|(index, name)| swatch(browser, index, name, look, cx)),
                ),
        )
        .child(separator(look, 4., 6.))
        .child(
            row("replay-start", look)
                .child(icon("replay", 16., plain(tk.ink)))
                .child(t("Replay the opening"))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.start_customize = false;
                    view.start_spin += 1;
                    cx.notify();
                })),
        )
        .with_animation(
            "start-customize-enter",
            Animation::new(Duration::from_millis(140)).with_easing(|t| 1. - (1. - t).powi(3)),
            |panel, t| panel.opacity(t),
        )
}

/// A row of the card: 40 tall, 10 in from its sides, with the cool wash under the pointer.
fn row(id: impl Into<gpui::ElementId>, look: Look) -> Stateful<gpui::Div> {
    let hover = look.tk.hover_ghost;
    div()
        .id(id)
        .h(px(40.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(10.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

/// A row that turns something on or off, its switch at its end. The whole row is the switch.
fn toggle(
    ui: Ui,
    index: usize,
    label: &'static str,
    on: bool,
    setting: Setting,
    look: Look,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    row(("start-toggle", index), look)
        .child(div().flex_1().child(t(label)))
        .child(Switch::new(ui, ("start-switch", index), on))
        .on_click(cx.listener(move |view, _, _, cx| {
            let field = setting(&mut view.profile);
            *field = !*field;
            view.save_profile();
            cx.notify();
        }))
}

/// A colorway: a disc 26 across in its light (white for None) in a round place 40 across. The chosen
/// one has a white ring and an ink ring round it; the others a faint rim.
fn swatch(
    browser: &BrowserWindow,
    index: usize,
    name: &'static str,
    look: Look,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let chosen = index == browser.profile.start_color;
    let fill: Rgba = colorway(index).map_or(look.tk.card, rgb);
    let disc = div().size(px(26.)).rounded_full().bg(fill);
    let disc = if chosen {
        disc.shadow(vec![ring(look.tk.card, 2.), ring(look.tk.ink, 4.)])
    } else {
        disc.border_1().border_color(look.swatch_rim)
    };
    div()
        .id(("start-color", index))
        .size(px(40.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(disc)
        .tooltip(crate::hint::hint(
            t(name),
            browser.viewport.overlay_cell(),
            look.dark,
        ))
        .on_click(cx.listener(move |view, _, _, cx| {
            view.profile.start_color = index;
            view.save_profile();
            cx.notify();
        }))
}

/// A line across the card, 10 in from its sides.
fn separator(look: Look, above: f32, below: f32) -> gpui::Div {
    div()
        .h(px(1.))
        .mx(px(10.))
        .mt(px(above))
        .mb(px(below))
        .bg(look.tk.hairline_card)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locale::testing::drawn_in;

    #[test]
    fn none_has_no_light_and_an_unknown_number_is_blue() {
        assert_eq!(colorway(NO_LIGHT), None);
        assert_eq!(colorway(0), Some(0xFBAF58));
        assert_eq!(colorway(1), Some(0x5685FB));
        assert_eq!(colorway(9), Some(0x5685FB));
        // The card lists None first, then the four lights the profile has always kept by number.
        assert_eq!(COLORWAYS.map(|(index, _)| index), [NO_LIGHT, 0, 1, 2, 3]);
    }

    #[test]
    fn the_cards_words_have_their_korean() {
        let words = [
            "Customize",
            "Start page",
            "Time",
            "Date and greeting",
            "Shortcuts",
            "Ask the agent",
            "Colorway",
            "Replay the opening",
            "None",
            "Orange",
            "Blue",
            "Green",
            "Pink",
        ];
        let (said, missing) = drawn_in(true, || words.map(t));
        assert!(missing.is_empty(), "no Korean for {missing:?}");
        assert!(
            said.iter()
                .zip(words)
                .all(|(korean, english)| *korean != english)
        );
    }
}
