use std::{cell::RefCell, collections::HashMap, sync::Arc};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{App, Context, Div, FontWeight, RenderImage, div, img, prelude::*, px, rgb};

use crate::{app, lively::Palette, profile_picker::PickerMode, window::BrowserWindow};

use super::rows::{actionable, menu_row};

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
fn picture_image(text: &str) -> Option<Arc<RenderImage>> {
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
    let others = app::directory(cx)
        .profiles()
        .iter()
        .filter(|profile| Some(profile.id) != current);
    let unread = browser.received_tab_count();

    div()
        .flex()
        .flex_col()
        .p(px(12.))
        .child(account_card(browser, palette, cx))
        .when_some(current, |panel, id| {
            panel
                .when(browser.account_available(), |panel| {
                    panel.child(
                        actionable(
                            menu_row("passwords", "key", "Passwords and Autofill", palette),
                            palette,
                        )
                        .on_click(super::listen(
                            cx,
                            |view, _, window, cx| {
                                view.close_popup(window, cx);
                                view.open_builtin("sid://settings/sign-in", window, cx);
                            },
                        )),
                    )
                })
                .child(
                    actionable(
                        menu_row("edit-profile", "pencil", "Customize Profile", palette),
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
                    menu_row("received-tabs", "send", "Tabs from Your Devices", palette),
                    palette,
                )
                .child(div().ml_auto().child(unread.to_string()))
                .on_click(super::listen(cx, |view, _, window, cx| {
                    view.close_popup(window, cx);
                    view.open_builtin("sid://settings/account", window, cx);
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
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Other Sid Profiles"),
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
        .child(profile_divider(palette))
        .child(
            actionable(
                menu_row("add-profile", "plus", "Add Sid Profile", palette),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.show_profile_picker(PickerMode::Add, window, cx);
            })),
        )
        .child(
            actionable(
                menu_row("guest-window", "guest", "Open Guest Profile", palette),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.open_profile(None, window, cx)
            })),
        )
        .child(
            actionable(
                menu_row("manage-profiles", "people", "Manage Sid Profiles", palette),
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

/// The card at the top, as in Chrome's profile menu: the profile, then the offer to sign in, or
/// the account it is signed in to and whether it syncs.
fn account_card(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let current = browser.profile_id;
    let card = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .mb(px(6.))
        .px(px(16.))
        .pt(px(18.))
        .pb(px(16.))
        .rounded(px(14.))
        .bg(rgb(palette.wash))
        .child(profile_mark(56., current, cx))
        .child(
            div()
                .mt(px(6.))
                .w_full()
                .text_center()
                .truncate()
                .text_size(px(15.))
                .line_height(px(19.))
                .font_weight(FontWeight::BOLD)
                .child(browser.profile_name(cx)),
        );
    if !browser.account_available() {
        return card.child(caption(
            match current {
                Some(0) => "The agent works in this profile",
                Some(_) => "This window’s profile",
                None => "This session is temporary",
            },
            palette,
        ));
    }
    if browser.signed_in_account().is_none() {
        return card
            .child(caption(
                "Sign in to get your passwords, bookmarks, and more on all your devices",
                palette,
            ))
            .child(
                pill("sign-in-to-sid", "Sign in to Sid", palette, true).on_click(super::listen(
                    cx,
                    |view, _, window, cx| {
                        view.close_popup(window, cx);
                        view.sign_in_to_sid(window, cx);
                    },
                )),
            );
    }
    let email = browser
        .account_email()
        .unwrap_or_else(|| "Sid account".into());
    let status = if browser.profile.preferences.account.syncs_anything() {
        "Sync is on"
    } else {
        "Sync is off"
    };
    card.child(caption(email, palette))
        .child(
            pill("sync-status", status, palette, false).on_click(super::listen(
                cx,
                |view, _, window, cx| {
                    view.close_popup(window, cx);
                    view.open_builtin("sid://settings/account", window, cx);
                },
            )),
        )
}

fn caption(text: impl Into<gpui::SharedString>, palette: Palette) -> Div {
    div()
        .w_full()
        .text_center()
        .text_size(px(12.5))
        .line_height(px(17.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

/// A rounded button of the card: filled with the accent for the offer to sign in, plain for the
/// state of sync.
fn pill(
    id: &'static str,
    label: &'static str,
    palette: Palette,
    filled: bool,
) -> gpui::Stateful<Div> {
    let button = div()
        .id(id)
        .mt(px(10.))
        .h(px(34.))
        .px(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label);
    if filled {
        button
            .bg(rgb(crate::chrome::accent(palette)))
            .text_color(rgb(0xffffff))
            .hover(|style| style.opacity(0.9))
    } else {
        button
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgb(palette.outline))
            .text_color(rgb(palette.ink))
            .hover(move |style| style.bg(rgb(palette.line)))
    }
}

fn profile_divider(palette: Palette) -> Div {
    div().h(px(1.)).my(px(11.)).bg(rgb(palette.line))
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
