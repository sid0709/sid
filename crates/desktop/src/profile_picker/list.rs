//! The picker, as the canvas draws it: the Sid logo on a white tile, "Who’s using Sid?" and what a
//! profile is, the cards in the middle of the window, and the footer with Guest mode, Import and
//! Show on startup.

use gpui::{Context, Div, FontWeight, div, prelude::*, px};

use super::{
    PickerMode, ProfilePicker, error_message,
    look::{Look, ring, shadow},
    parts::{Kind, button, checkbox},
};
use crate::{app, locale::t};

impl ProfilePicker {
    pub(super) fn list(&self, look: Look, cx: &Context<Self>) -> Div {
        let profiles = app::directory(cx);
        div().flex_1().min_h_0().flex().flex_col().child(
            div()
                .id("profile-picker-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    div()
                        .min_h_full()
                        .px(px(48.))
                        .py(px(24.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(32.))
                        .child(header(look))
                        .when_some(self.error.clone(), |body, error| {
                            body.child(error_message(error, look))
                        })
                        .child(
                            div()
                                .max_w(px(864.))
                                .flex()
                                .flex_wrap()
                                .justify_center()
                                .gap(px(16.))
                                .children(
                                    profiles
                                        .profiles()
                                        .iter()
                                        .map(|profile| self.card(profile, look, cx)),
                                )
                                .child(self.add_card(look, cx)),
                        ),
                ),
        )
    }

    /// The footer: Guest mode, Import (not while importing) and Show on startup.
    pub(super) fn footer(&self, look: Look, importing: bool, cx: &Context<Self>) -> Div {
        let startup = app::directory(cx).show_on_startup;
        div()
            .flex_none()
            .h(px(64.))
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(12.))
            .bg(look.footer)
            .border_t_1()
            .border_color(look.footer_line)
            .child(
                button("guest-mode", Some("guest"), t("Guest mode"), Kind::Outline, 38., true, look)
                    .pr(px(16.))
                    .tooltip(crate::sidebar::composer::tip(
                        t("A window with nothing of any profile in it: no sign-ins, history or bookmarks, and nothing is kept"),
                        crate::chrome::palette(!look.dark),
                    ))
                    .on_click(cx.listener(|picker, _, window, cx| picker.open(None, window, cx))),
            )
            .when(!importing, |footer| {
                footer.child(
                    button(
                        "profile-picker-import",
                        Some("import"),
                        "Import from Chrome or Safari…",
                        Kind::Link,
                        38.,
                        true,
                        look,
                    )
                    .on_click(cx.listener(|picker, _, window, cx| {
                        picker.show(PickerMode::Import(app::directory(cx).last_used), window, cx);
                    })),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .id("show-profiles-on-startup")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .child(checkbox(startup, look))
                    .child(div().font_weight(FontWeight::MEDIUM).child("Show on startup"))
                    .on_click(cx.listener(|picker, _, _, cx| {
                        if let Err(error) = app::update_profiles(cx, |profiles| {
                            profiles.show_on_startup = !profiles.show_on_startup;
                            Ok(())
                        }) {
                            picker.show_error(error, cx);
                        }
                    })),
            )
    }
}

/// The Sid logo on a white tile 80 across, the question, and what a profile is.
fn header(look: Look) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.))
        .text_center()
        .child(
            div()
                .size(px(80.))
                .rounded(px(20.))
                .bg(look.card)
                .shadow(vec![
                    ring(look.line, 1.),
                    shadow(
                        gpui::Rgba {
                            a: 0.05,
                            ..gpui::rgb(0x15110C)
                        },
                        2.,
                        8.,
                    ),
                ])
                .flex()
                .items_center()
                .justify_center()
                .child(design_ui::agent_mark(px(52.))),
        )
        .child(
            div()
                .mt(px(2.))
                .text_size(px(32.))
                .line_height(px(40.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Who’s using Sid?"),
        )
        .child(
            div()
                .max_w(px(520.))
                .text_size(px(15.))
                .line_height(px(22.))
                .text_color(look.tk.ink_secondary)
                .child("Choose a profile to open its own window, with separate sign-ins, history, bookmarks and tabs."),
        )
}
