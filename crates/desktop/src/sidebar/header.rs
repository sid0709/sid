use gpui::{Context, Div, div, prelude::*, px};

use crate::{icons::mark, lively::Palette, window::BrowserWindow};

use super::{Action, Overlay, Scene, Sidebar, components, listener};

impl Sidebar {
    pub(super) fn header(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        let mut header = div()
            .h(px(48.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(16.))
            .pr(px(8.))
            .child(mark(16.))
            .child(
                div()
                    .text_size(px(15.))
                    .line_height(px(18.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Sid"),
            );
        if self.scene == Scene::Running {
            header = header.child(components::status(
                "Working · 48 s",
                "spinner",
                palette.wash,
                palette.ink,
            ));
        } else if self.scene == Scene::Asking {
            header = header.child(components::status(
                "Needs your OK",
                "pause",
                0xf9eddc,
                palette.amber,
            ));
        }
        header = header.child(div().flex_1()).child(
            components::glyph_button(
                "sid-history",
                "history",
                30.,
                16.,
                palette,
                self.overlay == Some(Overlay::History),
            )
            .on_click(listener(cx, Action::Overlay(Overlay::History))),
        );
        if !matches!(self.scene, Scene::Asking | Scene::Problems) {
            let enabled = self.scene != Scene::Empty;
            let button =
                components::glyph_button("sid-new-chat", "compose", 30., 16., palette, false);
            header = header.child(if enabled {
                button.on_click(listener(cx, Action::Scene(Scene::Empty)))
            } else {
                button.opacity(0.34)
            });
        }
        if matches!(self.scene, Scene::Done | Scene::Empty | Scene::Dark)
            && self.overlay != Some(Overlay::History)
        {
            header = header.child(
                components::glyph_button(
                    "sid-more",
                    "more",
                    30.,
                    16.,
                    palette,
                    self.overlay == Some(Overlay::Preview),
                )
                .on_click(listener(cx, Action::Overlay(Overlay::Preview))),
            );
        }
        header.child(
            components::glyph_button("sid-hide", "close", 30., 14., palette, false)
                .on_click(listener(cx, Action::Hide)),
        )
    }
}
