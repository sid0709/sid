use std::{f32::consts::TAU, time::Duration};

use gpui::{
    Animation, AnimationExt as _, AnyElement, Div, FontWeight, Transformation, div,
    linear_color_stop, linear_gradient, prelude::*, px, radians, rgb, rgba, svg,
};

use agent_home::frame;

use crate::{chrome::motion, icons::icon, lively::Palette, locale::t};

use super::{Onboarding, Step};

impl Onboarding {
    pub(super) fn stage(&self, preview: Palette, width: f32) -> Div {
        let (top, bottom, color) = match self.step {
            Step::Welcome => (0x263c83, 0x0c1226, 0x9baeff),
            Step::Appearance => (0x394285, 0x161939, 0xaaa9ff),
            Step::Bookmarks => (0x174c5a, 0x0b202c, 0x87e7db),
        };
        let art = match self.step {
            Step::Welcome => constellation(width, color),
            Step::Appearance => browser_preview(self.horizontal_tabs, preview, width),
            Step::Bookmarks => transfer(width, color, self.imported.is_some()),
        };
        let art = if motion::reduced() {
            art.into_any_element()
        } else {
            art.with_animation(
                ("onboarding-scene", self.transition),
                Animation::new(Duration::from_millis(420)).with_easing(|t| 1. - (1. - t).powi(3)),
                |scene, progress| scene.opacity(progress).mt(px(16. * (1. - progress))),
            )
            .into_any_element()
        };
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .rounded(px(22.))
            .border_1()
            .border_color(rgba(0x89a6ef30))
            .bg(gradient(top, bottom))
            .flex()
            .items_center()
            .justify_center()
            .child(art)
            .when(self.step == Step::Appearance, |stage| {
                stage.child(scene_footer(t("Live preview"), color))
            })
            .when(self.step == Step::Bookmarks, |stage| {
                stage.child(scene_footer(
                    t("Your bookmarks stay on this device."),
                    color,
                ))
            })
    }
}

fn constellation(width: f32, color: u32) -> Div {
    let ring = svg()
        .path("setup-orbits")
        .absolute()
        .inset_0()
        .size_full()
        .text_color(rgb(color));
    let stars = svg()
        .path("setup-stars")
        .absolute()
        .inset_0()
        .size_full()
        .text_color(rgb(0xbacbff));
    // The orbit turns once a minute: a step a tenth of a second apart is a step of 0.6°.
    let orbit_step = Duration::from_millis(100);
    let turning = !motion::reduced();
    let ringing: AnyElement = if turning {
        let round = frame::turned(frame::stepped(orbit_step), Duration::from_secs(60));
        ring.with_transformation(Transformation::rotate(radians(round * TAU)))
            .into_any_element()
    } else {
        ring.into_any_element()
    };
    let mark_width = width * 0.30;
    div()
        .relative()
        .size(px(width))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(ringing)
        .when(turning, |sky| sky.child(frame::redraw_after(orbit_step)))
        .child(stars)
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(width * 0.49))
                .rounded_full()
                .border_1()
                .border_color(rgba(0xc8d9ff65))
                .bg(gradient(0x5d79cb, 0x172755))
                .shadow(vec![gpui::BoxShadow {
                    color: rgba(0x6b92ff90).into(),
                    blur_radius: px(55.),
                    spread_radius: px(2.),
                    offset: gpui::point(px(0.), px(5.)),
                }])
                .child(
                    div()
                        .absolute()
                        .inset(px(6.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgba(0xd9e4ff38)),
                )
                .child(
                    svg()
                        .path("sid-mark")
                        .size(px(mark_width))
                        .text_color(rgb(0xecf2ff)),
                ),
        )
}

fn browser_preview(horizontal: bool, palette: Palette, width: f32) -> Div {
    let tabs = div()
        .flex_none()
        .flex()
        .gap(px(5.))
        .p(px(7.))
        .bg(rgb(palette.canvas))
        .when(horizontal, |tabs| tabs.border_b_1())
        .when(!horizontal, |tabs| tabs.flex_col().w(px(84.)).border_r_1())
        .border_color(rgb(palette.line))
        .children(
            [(0x7277ef, 34.), (0x7ba99e, 21.), (0xe5a278, 27.)]
                .into_iter()
                .enumerate()
                .map(|(index, (color, length))| {
                    div()
                        .h(px(21.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .px(px(5.))
                        .rounded(px(5.))
                        .when(index == 0, |tab| tab.bg(palette.tint(0.16)))
                        .child(div().size(px(6.)).rounded_full().bg(rgb(color)))
                        .child(line(length, palette.faded(palette.muted, 0.35)))
                }),
        );
    let page = div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .bg(gradient(
            if palette.dark { 0x212346 } else { 0xe9eaff },
            palette.surface,
        ))
        .child(
            svg()
                .path("sid-mark")
                .size(px(25.))
                .text_color(rgb(palette.accent_ink())),
        )
        .child(
            div()
                .w(px(114.))
                .h(px(16.))
                .rounded_full()
                .bg(rgb(palette.plate))
                .border_1()
                .border_color(rgb(palette.line))
                .flex()
                .items_center()
                .pl(px(6.))
                .child(icon("search", 8., palette.muted)),
        );
    div()
        .relative()
        .size(px(width))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path("setup-orbits")
                .absolute()
                .inset_0()
                .size_full()
                .text_color(rgba(0xbcbcff99)),
        )
        .child(
            div()
                .relative()
                .w(px(width * 0.86))
                .h(px(width * 0.56))
                .rounded(px(12.))
                .overflow_hidden()
                .border_1()
                .border_color(rgba(0xa3afff85))
                .shadow(vec![gpui::BoxShadow {
                    color: rgba(0x05051e90).into(),
                    blur_radius: px(30.),
                    spread_radius: px(0.),
                    offset: gpui::point(px(0.), px(14.)),
                }])
                .flex()
                .flex_col()
                .bg(rgb(palette.surface))
                .child(
                    div()
                        .h(px(30.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .px(px(10.))
                        .border_b_1()
                        .border_color(rgb(palette.line))
                        .children(
                            [0xf17b79, 0xe9ba67, 0x78bb98]
                                .map(|color| div().size(px(5.)).rounded_full().bg(rgb(color))),
                        )
                        .child(
                            div()
                                .mx_auto()
                                .w(px(width * 0.31))
                                .h(px(11.))
                                .rounded_full()
                                .bg(rgb(palette.wash)),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .when(horizontal, |frame| frame.flex_col())
                        .child(tabs)
                        .child(page),
                ),
        )
}

fn transfer(width: f32, color: u32, ready: bool) -> Div {
    div()
        .relative()
        .w(px(width))
        .h(px(width * 0.9))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path("setup-transfer")
                .absolute()
                .inset_0()
                .size_full()
                .text_color(rgb(color)),
        )
        .child(
            div()
                .relative()
                .w(px(width * 0.30))
                .h(px(width * 0.38))
                .rounded(px(15.))
                .border_1()
                .border_color(rgba(0xacf4e5a0))
                .bg(gradient(0x358476, 0x16404b))
                .shadow(vec![gpui::BoxShadow {
                    color: rgba(0x53e1cb50).into(),
                    blur_radius: px(36.),
                    spread_radius: px(0.),
                    offset: gpui::point(px(0.), px(5.)),
                }])
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(icon(
                    if ready {
                        "check-circle-fill"
                    } else {
                        "bookmark"
                    },
                    24.,
                    0xc0f4e8,
                ))
                .child(div().flex_1())
                .child(line(width * 0.17, rgba(0xcbfff4a0)))
                .child(line(width * 0.12, rgba(0xcbfff460))),
        )
}

fn scene_footer(label: &'static str, color: u32) -> Div {
    div()
        .absolute()
        .bottom(px(21.))
        .left_0()
        .right_0()
        .text_center()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .child(label)
}

fn line(width: f32, color: gpui::Rgba) -> Div {
    div().w(px(width)).h(px(3.)).rounded_full().bg(color)
}

fn gradient(top: u32, bottom: u32) -> gpui::Background {
    linear_gradient(
        145.,
        linear_color_stop(rgb(top), 0.),
        linear_color_stop(rgb(bottom), 1.),
    )
}
