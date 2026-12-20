use std::{cell::RefCell, collections::HashMap, sync::Arc};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use design_tokens::Tokens;
use gpui::{
    App, Context, Div, FontWeight, RenderImage, SharedString, div, img, prelude::*, px, rgb,
};

use crate::{
    app,
    icons::icon,
    lively::{self, Palette},
    profile_picker::PickerMode,
    window::BrowserWindow,
};

use super::avatar::profile_avatar;
use super::rows::{actionable, menu_row};

mod card;

pub(crate) const PROFILE_COLORS: [u32; 6] =
    [0x4285f4, 0xea579e, 0x70adf0, 0x9b79ee, 0x45ad92, 0xe99846];

/// The profile's mark: the picture of the account it signed in with, else a ring of its color.
pub(crate) fn profile_mark(size: f32, id: Option<u64>, cx: &App) -> Div {
    let picture = id
        .and_then(|id| app::directory(cx).get(id))
        .and_then(|profile| profile.picture.as_deref())
        .and_then(picture_image);
    if let Some(picture) = picture {
        return div()
            .flex_none()
            .size(px(size))
            .rounded_full()
            .overflow_hidden()
            .child(img(picture).size(px(size)).rounded_full());
    }
    let color = id.map_or(0x9396a1, |id| {
        let selected = app::directory(cx)
            .get(id)
            .and_then(|profile| profile.color)
            .map_or(id as usize, usize::from);
        PROFILE_COLORS[selected % PROFILE_COLORS.len()]
    });
    avatar_ring(size, color)
}

/// The profile as the Full Agent's top bar shows it: its name, its color and the picture of the
/// account it signed in with, as its mark in the toolbar has them.
pub(crate) fn profile_badge(id: u64, cx: &App) -> Option<agent_home::ProfileBadge> {
    let profile = app::directory(cx).get(id)?;
    let selected = profile.color.map_or(id as usize, usize::from);
    Some(agent_home::ProfileBadge {
        name: profile.name.clone().into(),
        color: PROFILE_COLORS[selected % PROFILE_COLORS.len()],
        picture: profile.picture.as_deref().and_then(picture_image),
    })
}

thread_local! {
    /// The pictures drawn so far, by their text: a profile's picture is decoded once, not on every frame.
    static PICTURES: RefCell<HashMap<String, Arc<RenderImage>>> = RefCell::new(HashMap::new());
}

/// A profile's picture (a PNG in base64) as GPUI draws it, with its channels in GPUI's order.
pub(super) fn picture_image(text: &str) -> Option<Arc<RenderImage>> {
    if let Some(image) = PICTURES.with(|pictures| pictures.borrow().get(text).cloned()) {
        return Some(image);
    }
    let bytes = STANDARD.decode(text).ok()?;
    let mut buffer = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    for pixel in buffer.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let image = Arc::new(RenderImage::new([image::Frame::new(buffer)]));
    PICTURES.with(|pictures| {
        let mut pictures = pictures.borrow_mut();
        if pictures.len() >= 16 {
            pictures.clear();
        }
        pictures.insert(text.to_owned(), image.clone());
    });
    Some(image)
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
    let others: Vec<(u64, SharedString)> = app::directory(cx)
        .profiles()
        .iter()
        .filter(|profile| Some(profile.id) != current)
        .map(|profile| (profile.id, SharedString::from(profile.name.clone())))
        .collect();
    let unread = browser.received_tab_count();

    div()
        .flex()
        .flex_col()
        .p(px(8.))
        .text_color(rgb(palette.ink))
        .child(card::account_card(browser, palette, cx))
        .when_some(current, |panel, id| {
            panel
                .when(browser.account_available(), |panel| {
                    panel.child(autofill(palette, cx))
                })
                .child(
                    actionable(
                        menu_row("edit-profile", "menu-pencil", "Customize Profile", palette),
                        palette,
                    )
                    .on_click(super::listen(cx, move |view, _, window, cx| {
                        view.show_profile_picker(PickerMode::Rename(id), window, cx);
                    })),
                )
        })
        .when(unread > 0, |panel| {
            panel.child(
                actionable(
                    menu_row(
                        "received-tabs",
                        "menu-send",
                        "Tabs from Your Devices",
                        palette,
                    ),
                    palette,
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(rgb(palette.subtle))
                        .child(unread.to_string()),
                )
                .on_click(super::listen(cx, |view, _, window, cx| {
                    view.close_popup(window, cx);
                    view.open_builtin("sid://settings/account", window, cx);
                })),
            )
        })
        .when(!others.is_empty(), |panel| {
            panel
                .child(divider(palette))
                .child(
                    div()
                        .px(px(10.))
                        .py(px(4.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.muted))
                        .child("Other Sid Profiles"),
                )
                .children(
                    others
                        .into_iter()
                        .map(|(id, name)| switch_row(id, name, palette, cx)),
                )
        })
        .child(divider(palette))
        .child(
            div()
                .flex()
                .gap(px(6.))
                .p(px(2.))
                .child(
                    side_button("add-profile", "menu-person-add", "Add Sid Profile", palette)
                        .on_click(super::listen(cx, |view, _, window, cx| {
                            view.show_profile_picker(PickerMode::Add, window, cx);
                        })),
                )
                .child(
                    side_button("guest-window", "menu-guest", "Open Guest Profile", palette)
                        .on_click(super::listen(cx, |view, _, window, cx| {
                            view.open_profile(None, window, cx)
                        })),
                ),
        )
        .child(divider(palette))
        .child(
            actionable(
                menu_row(
                    "manage-profiles",
                    "menu-people",
                    "Manage Sid Profiles",
                    palette,
                ),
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
                    "menu-download",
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

/// What the profile keeps of passwords and the forms it fills, as a tile of the canvas's: an
/// outline round it, its icon over its name.
fn autofill(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div().px(px(2.)).pt(px(8.)).pb(px(4.)).child(
        actionable(
            div()
                .id("passwords")
                .w_full()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(12.))
                .border_1()
                .border_color(Tokens::of(palette.dark).hairline_card)
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(lively::MEDIUM)
                .child(icon("menu-key", 17., palette.icon))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child("Passwords and Autofill"),
                ),
            palette,
        )
        .on_click(super::listen(cx, |view, _, window, cx| {
            view.close_popup(window, cx);
            view.open_builtin("sid://settings/sign-in", window, cx);
        })),
    )
}

/// Another profile of the browser: its mark, its name, and "Switch" at the end.
fn switch_row(
    id: u64,
    name: SharedString,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> gpui::Stateful<Div> {
    actionable(
        div()
            .id(("profile-switch", id))
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(7.))
            .rounded(px(12.))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(profile_avatar(30., 11., Some(id), &name, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(lively::MEDIUM)
                    .child(name),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(rgb(palette.subtle))
                    .child("Switch"),
            ),
        palette,
    )
    .on_click(super::listen(cx, move |view, _, window, cx| {
        view.open_profile(Some(id), window, cx);
    }))
}

/// One of the two buttons side by side under the profiles: its icon and its name, centred.
fn side_button(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> gpui::Stateful<Div> {
    actionable(
        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .h(px(34.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .rounded(px(10.))
            .text_size(px(13.))
            .line_height(px(18.))
            .font_weight(lively::MEDIUM)
            .child(icon(glyph, 14., palette.ink))
            .child(div().truncate().child(label)),
        palette,
    )
}

/// The hairline between the groups of the card: 6 above and below it, 8 in from its sides.
fn divider(palette: Palette) -> Div {
    div()
        .flex_none()
        .h(px(1.))
        .mx(px(8.))
        .my(px(6.))
        .bg(Tokens::of(palette.dark).hairline_card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_picture_is_decoded_once_and_a_bad_one_is_not_drawn() {
        let photo = image::RgbImage::from_pixel(120, 80, image::Rgb([10, 20, 250]));
        let mut jpeg = Vec::new();
        image::DynamicImage::ImageRgb8(photo)
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        let kept = crate::services::profile_picture::kept(&jpeg).unwrap();
        let first = picture_image(&kept).expect("drawn");
        let side = crate::services::profile_picture::SIDE as i32;
        assert_eq!(
            (first.size(0).width.0, first.size(0).height.0),
            (side, side)
        );
        assert!(Arc::ptr_eq(&first, &picture_image(&kept).unwrap()));
        assert!(picture_image("not base64!").is_none());
        assert!(picture_image("AAAA").is_none());
    }
}
