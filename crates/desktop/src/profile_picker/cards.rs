use browser_core::ProfileIdentity;
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::{self, popup::toolbar::profile_mark},
    icons::icon,
    lively::Palette,
    toolbar::round_button,
};

use super::{PickerMode, ProfilePicker, action};

impl ProfilePicker {
    pub(super) fn card(
        &self,
        profile: &ProfileIdentity,
        width: f32,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = profile.id;
        div()
            .id(("profile-card", id))
            .relative()
            .when(self.menu == Some(id), |card| {
                card.on_mouse_down_out(cx.listener(move |picker, _, _, cx| {
                    if picker.menu == Some(id) {
                        picker.menu = None;
                        cx.notify();
                    }
                }))
            })
            .child(
                card("open-profile", id, width, palette)
                    .bg(rgb(if palette.dark {
                        0x141419
                    } else {
                        palette.surface
                    }))
                    .on_click(
                        cx.listener(move |picker, _, window, cx| picker.open(Some(id), window, cx)),
                    )
                    .child(
                        div()
                            .w_full()
                            .px(px(24.))
                            .text_center()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(profile.name.clone()),
                    )
                    .child(profile_mark(76., Some(id), cx))
                    .child(
                        div()
                            .h(px(18.))
                            .text_size(px(12.))
                            .text_color(rgb(palette.muted))
                            .when(id == 0, |label| label.child("Default profile")),
                    ),
            )
            .child(
                div().absolute().top(px(10.)).right(px(8.)).child(
                    round_button("profile-options", 28., palette, true)
                        .id(("profile-options", id))
                        .occlude()
                        .child(icon("menu", 16., palette.muted))
                        .on_click(cx.listener(move |picker, _, _, cx| {
                            picker.menu = (picker.menu != Some(id)).then_some(id);
                            cx.notify();
                        })),
                ),
            )
            .when(self.menu == Some(id), |card| {
                card.child(
                    div()
                        .id(("profile-card-menu", id))
                        .absolute()
                        .top(px(44.))
                        .left(px(10.))
                        .right(px(10.))
                        .occlude()
                        .rounded(px(12.))
                        .p(px(6.))
                        .border_1()
                        .border_color(rgb(palette.outline))
                        .bg(rgb(palette.surface))
                        .shadow(palette.panel_lift())
                        .child(
                            action("rename-profile", "Edit\u{2026}", palette, false).on_click(
                                cx.listener(move |picker, _, window, cx| {
                                    picker.show(PickerMode::Rename(id), window, cx);
                                }),
                            ),
                        )
                        .when(id != 0, |menu| {
                            menu.child(
                                action("remove-profile", "Remove from picker…", palette, false)
                                    .on_click(cx.listener(move |picker, _, window, cx| {
                                        picker.show(PickerMode::Remove(id), window, cx);
                                    })),
                            )
                        }),
                )
            })
    }

    pub(super) fn add_card(
        &self,
        width: f32,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let accent = chrome::accent(palette);
        card("add-profile-card", 0, width, palette)
            .on_click(cx.listener(|picker, _, window, cx| picker.show(PickerMode::Add, window, cx)))
            .child(
                div()
                    .size(px(76.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(if palette.dark { 0x12192a } else { 0xe8eeff }))
                    .child(icon("plus", 34., accent)),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Add"))
    }
}

fn card(label: &'static str, id: u64, width: f32, palette: Palette) -> Stateful<Div> {
    div()
        .id((label, id))
        .w(px(width))
        .h(px(180.))
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .rounded(px(18.))
        .border_1()
        .border_color(rgb(palette.outline))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
}
