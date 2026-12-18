use design_tokens::radius;
use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px, rgb};

use crate::{
    app,
    icons::{icon, mark},
    lively::Palette,
};

use super::{PickerMode, ProfilePicker, action, error_message};

impl ProfilePicker {
    pub(super) fn list(&self, window: &Window, palette: Palette, cx: &Context<Self>) -> Div {
        let width = (window.viewport_size().width.to_f64() as f32 - 64.).min(880.);
        let columns = ((width + 16.) / 176.).floor().clamp(2., 4.);
        let card_width = (width - 16. * (columns - 1.)) / columns - 0.5;
        let profiles = app::directory(cx);

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("profile-picker-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .mx_auto()
                            .w(px(width))
                            .pt(px(24.))
                            .pb(px(24.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .text_center()
                                    .gap(px(16.))
                                    .pb(px(20.))
                                    .child(
                                        div()
                                            .size(px(92.))
                                            .rounded(px(20.))
                                            .border_1()
                                            .border_color(rgb(palette.line))
                                            .bg(rgb(if palette.dark { 0x10121c } else { palette.surface }))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(mark(58.)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(32.))
                                            .line_height(px(40.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Who’s using Sid?"),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(570.))
                                            .text_color(rgb(palette.muted))
                                            .child("Choose a profile to open its own window, with separate sign-ins, history, bookmarks, and tabs."),
                                    ),
                            )
                            .when_some(self.error.clone(), |body, error| {
                                body.child(error_message(error, palette).mb(px(12.)))
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(16.))
                                    .children(profiles.profiles().iter().map(|profile| {
                                        self.card(profile, card_width, palette, cx)
                                    }))
                                    .child(self.add_card(card_width, palette, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .px(px(24.))
                    .py(px(14.))
                    .border_t_1()
                    .border_color(rgb(palette.line))
                    .child(
                        div()
                            .id("guest-mode")
                            .h(px(36.))
                            .px(px(16.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .rounded(radius::button(36.))
                            .border_1()
                            .border_color(palette.faded(crate::chrome::accent(palette), 0.55))
                            .text_color(rgb(crate::chrome::accent(palette)))
                            .text_size(px(13.5))
                            .font_weight(crate::lively::MEDIUM)
                            .cursor_pointer()
                            .hover(move |button| button.bg(palette.faded(crate::chrome::accent(palette), 0.16)))
                            .child(icon("guest", 14., crate::chrome::accent(palette)))
                            .child(crate::locale::t("Guest mode"))
                            .tooltip(crate::sidebar::composer::tip(
                                crate::locale::t("A window with nothing of any profile in it: no sign-ins, history or bookmarks, and nothing is kept"),
                                palette,
                            ))
                            .on_click(cx.listener(|picker, _, window, cx| picker.open(None, window, cx))),
                    )
                    .child(
                        action("profile-picker-import", "Import from Chrome or Safari…", palette, false)
                            .child(icon("import", 15., palette.muted))
                            .on_click(cx.listener(|picker, _, window, cx| {
                                picker.show(PickerMode::Import(app::directory(cx).last_used), window, cx);
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("show-profiles-on-startup")
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .child(
                                div()
                                    .size(px(18.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(rgb(palette.outline))
                                    .when(profiles.show_on_startup, |check| {
                                        check.bg(rgb(crate::lively::ACCENT)).child(icon("check", 14., 0xffffff))
                                    }),
                            )
                            .child("Show on startup")
                            .on_click(cx.listener(|picker, _, _, cx| {
                                if let Err(error) = app::update_profiles(cx, |profiles| {
                                    profiles.show_on_startup = !profiles.show_on_startup;
                                    Ok(())
                                }) {
                                    picker.show_error(error, cx);
                                }
                            })),
                    ),
            )
    }
}
