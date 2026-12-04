use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::lively::Palette;

use super::{PickerMode, ProfilePicker, action, error_message};

impl ProfilePicker {
    /// What removing a profile means, before it is done.
    pub(super) fn form(&self, palette: Palette, cx: &Context<Self>) -> Div {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .child(
                div()
                    .w_full()
                    .max_w(px(380.))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .child(
                        div()
                            .text_size(px(26.))
                            .line_height(px(34.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Remove this profile?"),
                    )
                    .child(div().text_color(rgb(palette.muted)).child(
                        "The profile will disappear from the picker. Its saved data will stay on disk.",
                    ))
                    .when_some(self.error.clone(), |form, error| {
                        form.child(error_message(error, palette))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                action("cancel-profile", "Cancel", palette, false).on_click(
                                    cx.listener(|picker, _, window, cx| {
                                        picker.show(PickerMode::List, window, cx)
                                    }),
                                ),
                            )
                            .child(
                                action("confirm-profile", "Remove from picker", palette, true)
                                    .on_click(cx.listener(|picker, _, window, cx| {
                                        picker.submit(window, cx)
                                    })),
                            ),
                    ),
            )
    }
}
