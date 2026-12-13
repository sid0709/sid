use gpui::{App, Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{
    app, icons::icon, lively::Palette, profile_picker::PickerMode, toolbar::round_button,
    window::BrowserWindow,
};

use super::rows::{actionable, menu_row};

pub(crate) const PROFILE_COLORS: [u32; 6] =
    [0x4285f4, 0xea579e, 0x70adf0, 0x9b79ee, 0x45ad92, 0xe99846];

pub(crate) fn profile_mark(size: f32, id: Option<u64>, cx: &App) -> Div {
    let color = id.map_or(0x9396a1, |id| {
        let selected = app::directory(cx)
            .get(id)
            .and_then(|profile| profile.color)
            .map_or(id as usize, usize::from);
        PROFILE_COLORS[selected % PROFILE_COLORS.len()]
    });
    avatar_ring(size, color)
}

/// The mark of a profile of the `index`th color, for one being made.
pub(crate) fn color_mark(size: f32, index: usize) -> Div {
    avatar_ring(size, PROFILE_COLORS[index % PROFILE_COLORS.len()])
}

fn avatar_ring(size: f32, color: u32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border(px((size / 18.).max(1.)))
        .border_color(rgb(color))
        .child(div().size(px(size * 0.61)).rounded_full().bg(rgb(color)))
}

pub(in crate::chrome::popup) fn profile(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let current = browser.profile_id;
    let others = app::directory(cx)
        .profiles()
        .iter()
        .filter(|profile| Some(profile.id) != current);

    div()
        .flex()
        .flex_col()
        .p(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(8.))
                .child(profile_mark(56., current, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(19.))
                                .line_height(px(23.))
                                .font_weight(FontWeight::BOLD)
                                .child(browser.profile_name(cx)),
                        )
                        .child(
                            div()
                                .mt(px(2.))
                                .text_size(px(11.5))
                                .line_height(px(14.))
                                .text_color(rgb(palette.muted))
                                .child(match current {
                                    Some(0) => "The agent works in this profile",
                                    Some(_) => "This window’s profile",
                                    None => "This session is temporary",
                                }),
                        ),
                )
                .when_some(current, |header, id| {
                    header.child(
                        round_button("edit-profile", 30., palette, true)
                            .child(icon("pencil", 14., palette.muted))
                            .on_click(super::listen(cx, move |view, _, window, cx| {
                                view.show_profile_picker(PickerMode::Rename(id), window, cx);
                            })),
                    )
                }),
        )
        .when(browser.account_available(), |panel| {
            let unread = browser.received_tab_count();
            // As in Chrome's profile menu, a profile that is not signed in is offered sync.
            let signed_in = browser.signed_in_account().is_some();
            let label = if signed_in {
                "Sid Account"
            } else {
                "Turn on sync…"
            };
            panel.child(
                actionable(menu_row("sid-account", "people", label, palette), palette)
                    .when(unread > 0, |row| {
                        row.child(div().ml_auto().child(unread.to_string()))
                    })
                    .on_click(super::listen(cx, move |view, _, window, cx| {
                        view.close_popup(window, cx);
                        if signed_in {
                            view.open_builtin("sid://settings/account", window, cx);
                        } else {
                            view.turn_on_sync(window, cx);
                        }
                    })),
            )
        })
        .when(others.clone().next().is_some(), |panel| {
            panel
                .child(profile_divider(palette))
                .child(
                    div()
                        .px(px(8.))
                        .pb(px(4.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.muted))
                        .child("OTHER PROFILES"),
                )
                .children(others.map(|profile| {
                    let id = profile.id;
                    actionable(
                        div()
                            .id(("profile-switch", id))
                            .flex()
                            .items_center()
                            .px(px(8.))
                            .h(px(40.))
                            .gap(px(12.))
                            .rounded(px(10.))
                            .text_size(px(13.))
                            .child(profile_mark(36., Some(id), cx))
                            .child(div().truncate().child(profile.name.clone())),
                        palette,
                    )
                    .on_click(super::listen(cx, move |view, _, window, cx| {
                        view.open_profile(Some(id), window, cx);
                    }))
                }))
        })
        .child(
            actionable(
                menu_row("add-profile", "plus", "Add Profile…", palette),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.show_profile_picker(PickerMode::Add, window, cx);
            })),
        )
        .child(
            actionable(
                menu_row("guest-window", "guest", "Open Guest Window", palette),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.open_profile(None, window, cx)
            })),
        )
        .child(profile_divider(palette))
        .child(
            actionable(
                menu_row("manage-profiles", "people", "Manage Profiles…", palette),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.show_profile_picker(PickerMode::List, window, cx);
            })),
        )
        .child(
            actionable(
                menu_row(
                    "import-profile",
                    "import",
                    "Import from Chrome or Safari…",
                    palette,
                ),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.show_import(window, cx)
            })),
        )
}

fn profile_divider(palette: Palette) -> Div {
    div().h(px(1.)).my(px(11.)).bg(rgb(palette.line))
}
