use std::time::Duration;

use browser_core::Profile;
use gpui::{Animation, AnimationExt as _, Context, FontWeight, div, prelude::*, px, rgb, rgba};

use super::StartPalette;
use crate::{chrome::shadow, locale::t, window::BrowserWindow};

const COLORS: [u32; 4] = [0xfbaf58, 0x5685fb, 0x58fb9c, 0xfb58fb];

pub(super) fn color(index: usize) -> u32 {
    COLORS.get(index).copied().unwrap_or(COLORS[1])
}

pub(super) fn panel(
    browser: &BrowserWindow,
    palette: StartPalette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    div()
        .id("start-options")
        .absolute()
        .right(px(16.))
        .bottom(px(64.))
        .w(px(280.))
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .occlude()
        .rounded(px(20.))
        .border_1()
        .border_color(rgba(palette.line))
        .bg(rgb(if palette.dark { 0x0d101d } else { 0xffffff }))
        .shadow(vec![shadow(24., 60., 0x00000080)])
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("Start Page")),
        )
        .child(toggle(
            "Time",
            browser.profile.start_clock,
            |profile| &mut profile.start_clock,
            cx,
        ))
        .child(toggle(
            "Date and greeting",
            browser.profile.start_greeting,
            |profile| &mut profile.start_greeting,
            cx,
        ))
        .child(toggle(
            "Shortcuts",
            browser.profile.start_shortcuts,
            |profile| &mut profile.start_shortcuts,
            cx,
        ))
        .child(toggle(
            "Ask the agent",
            browser.profile.preferences.start_agent,
            |profile| &mut profile.preferences.start_agent,
            cx,
        ))
        .child(div().h(px(1.)).bg(rgba(palette.line)))
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(palette.muted))
                .child(t("Colorway")),
        )
        .child(
            div()
                .flex()
                .gap(px(10.))
                .children(COLORS.into_iter().enumerate().map(|(index, color)| {
                    div()
                        .id(("start-color", index))
                        .size(px(32.))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(gpui::linear_gradient(
                            145.,
                            gpui::linear_color_stop(rgb(0xf2eaff), 0.),
                            gpui::linear_color_stop(rgb(color), 0.66),
                        ))
                        .when(index == browser.profile.start_color, |swatch| {
                            swatch.border_2().border_color(rgb(palette.ink))
                        })
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.profile.start_color = index;
                            view.save_profile();
                            cx.notify();
                        }))
                })),
        )
        .child(div().h(px(1.)).bg(rgba(palette.line)))
        .child(
            div()
                .id("replay-start")
                .text_size(px(13.))
                .text_color(rgb(palette.muted))
                .cursor_pointer()
                .hover(move |s| s.text_color(rgb(palette.ink)))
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

fn toggle(
    label: &'static str,
    checked: bool,
    setting: fn(&mut Profile) -> &mut bool,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    div()
        .id(label)
        .h(px(28.))
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .text_size(px(13.))
        .child(t(label))
        .child(
            div()
                .w(px(32.))
                .h(px(18.))
                .rounded_full()
                .flex()
                .items_center()
                .px(px(2.))
                .bg(rgb(if checked { 0x3d6cf5 } else { 0x525565 }))
                .when(checked, |toggle| toggle.justify_end())
                .child(div().size(px(14.)).rounded_full().bg(rgb(0xffffff))),
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            let field = setting(&mut view.profile);
            *field = !*field;
            view.save_profile();
            cx.notify();
        }))
}

#[cfg(test)]
mod tests {
    use crate::locale::{t, testing::drawn_in};

    /// The toggles' labels, as the calls of `toggle` write them: `t(label)` shows them, so no
    /// literal `t("..")` names them.
    fn toggle_labels() -> Vec<&'static str> {
        let source = include_str!("customize.rs");
        let panel = source.split("#[cfg(test)]").next().unwrap_or(source);
        panel
            .match_indices("toggle(")
            .filter_map(|(at, _)| {
                let rest = panel[at + "toggle(".len()..].trim_start();
                rest.strip_prefix('"')?
                    .split_once('"')
                    .map(|(label, _)| label)
            })
            .collect()
    }

    #[test]
    fn every_toggle_label_has_its_korean() {
        let labels = toggle_labels();
        assert!(labels.contains(&"Time") && labels.contains(&"Ask the agent"));
        let (said, missing) = drawn_in(true, || {
            labels.iter().map(|label| t(label)).collect::<Vec<_>>()
        });
        assert!(missing.is_empty(), "no Korean for {missing:?}");
        assert!(
            said.iter()
                .zip(&labels)
                .all(|(korean, english)| korean != english)
        );
    }
}
