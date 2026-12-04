use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{chrome::popup::toolbar::PROFILE_COLORS, icons::icon, lively::Palette};

use super::{PickerMode, ProfilePicker, action, error_message};

const COLOR_NAMES: [&str; 6] = ["Blue", "Pink", "Sky", "Purple", "Teal", "Orange"];

impl ProfilePicker {
    pub(super) fn form(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let (title, button) = match self.mode {
            PickerMode::Add => ("Add a profile", "Create profile"),
            PickerMode::Rename(_) => ("Rename profile", "Save"),
            PickerMode::Remove(_) => ("Remove this profile?", "Remove from picker"),
            PickerMode::List | PickerMode::Import(_) => unreachable!(),
        };
        div()
            .flex_1()
            .flex().items_center().justify_center().p(px(24.))
            .child(
                div().w_full().max_w(px(380.)).flex().flex_col().gap(px(16.))
                    .child(
                        div().text_size(px(26.)).line_height(px(34.))
                            .font_weight(FontWeight::SEMIBOLD).child(title),
                    )
                    .when(matches!(self.mode, PickerMode::Remove(_)), |form| {
                        form.child(div().text_color(rgb(palette.muted)).child(
                            "The profile will disappear from the picker. Its saved data will stay on disk.",
                        ))
                    })
                    .when(matches!(self.mode, PickerMode::Add | PickerMode::Rename(_)), |form| {
                        form.child(
                            div().px(px(12.)).py(px(7.)).rounded(px(10.)).border_1()
                                .border_color(rgb(palette.outline)).bg(rgb(palette.surface))
                                .child(self.input.clone()),
                        )
                        .child(self.color_picker(palette, cx))
                    })
                    .when_some(self.error.clone(), |form, error| form.child(error_message(error, palette)))
                    .child(
                        div().flex().justify_end().gap(px(8.))
                            .child(action("cancel-profile", "Cancel", palette, false).on_click(
                                cx.listener(|picker, _, window, cx| picker.show(PickerMode::List, window, cx)),
                            ))
                            .child(action("confirm-profile", button, palette, true).on_click(
                                cx.listener(|picker, _, window, cx| picker.submit(window, cx)),
                            )),
                    ),
            )
    }
}

impl ProfilePicker {
    fn color_picker(&self, palette: Palette, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().text_color(rgb(palette.muted)).child("Profile color"))
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .children(
                        PROFILE_COLORS
                            .into_iter()
                            .enumerate()
                            .map(|(index, color)| {
                                let selected = self.color == Some(index as u8);
                                div()
                                    .id(("profile-color", index))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(4.))
                                    .cursor_pointer()
                                    .text_size(px(10.))
                                    .child(
                                        div()
                                            .size(px(24.))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(rgb(if selected {
                                                palette.ink
                                            } else {
                                                palette.outline
                                            }))
                                            .bg(rgb(color))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(selected, |swatch| {
                                                swatch.child(icon("check", 14., 0xffffff))
                                            }),
                                    )
                                    .child(COLOR_NAMES[index])
                                    .on_click(cx.listener(move |picker, _, _, cx| {
                                        picker.color = Some(index as u8);
                                        cx.notify();
                                    }))
                            }),
                    ),
            )
    }
}
