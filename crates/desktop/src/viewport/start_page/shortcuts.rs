use super::StartPalette;
use crate::{
    chrome::{popup::Popup, shadow},
    icons::{icon, site_icon},
    window::{BrowserWindow, DIALS},
};
use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px, rgba};

const PRIVATE_STARTERS: &[(&str, &str)] = &[
    ("Google", "https://www.google.com/"),
    ("YouTube", "https://www.youtube.com/"),
    ("Gmail", "https://mail.google.com/"),
    ("GitHub", "https://github.com/"),
    ("Wikipedia", "https://www.wikipedia.org/"),
];

pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    height: f32,
    palette: StartPalette,
    color: u32,
    cx: &Context<BrowserWindow>,
) -> Div {
    let custom = browser
        .profile
        .shortcuts
        .iter()
        .map(|link| (link.title.as_str(), link.url.as_str()));
    let sites: Vec<_> = if browser.kind.is_private() {
        custom
            .chain(PRIVATE_STARTERS.iter().copied())
            .take(15)
            .collect()
    } else {
        DIALS.into_iter().chain(custom).collect()
    };
    div()
        .w_full()
        .max_w(px(if browser.profile.preferences.two_shortcut_rows {
            530.
        } else {
            820.
        }))
        .mt(px(if height < 600. { 16. } else { 38. }))
        .flex()
        .flex_wrap()
        .justify_center()
        .gap_x(px(6.))
        .gap_y(px(10.))
        .children(sites.into_iter().enumerate().map(|(index, (title, url))| {
            let url = url.to_owned();
            tile(index, title, Some(&url), width, palette, color).on_click(cx.listener(
                move |view, event: &gpui::ClickEvent, window, cx| {
                    let mods = event.modifiers();
                    view.open_url(url.clone(), mods.platform || mods.control, window, cx);
                },
            ))
        }))
        .child(
            tile(
                usize::MAX,
                crate::locale::t("Add"),
                None,
                width,
                palette,
                color,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.begin_input(Popup::AddShortcut, "", window, cx)
            })),
        )
}

fn tile(
    index: usize,
    title: &str,
    url: Option<&str>,
    width: f32,
    palette: StartPalette,
    color: u32,
) -> gpui::Stateful<Div> {
    let hover = SharedString::from(format!("dial-{index}"));
    let glyph = url.map_or_else(
        || icon("plus", 18., palette.muted).into_any_element(),
        |url| site_icon(url, 26., palette.muted, palette.dark),
    );
    div()
        .id(("start-dial", index))
        .group(hover.clone())
        .w(px(if width < 570. { 78. } else { 96. }))
        .flex_none()
        .rounded(px(16.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(9.))
        .pt(px(10.))
        .pb(px(8.))
        .hover(move |style| style.bg(rgba(palette.hover)))
        .cursor_pointer()
        .child(
            div()
                .size(px(56.))
                .rounded_full()
                .border_1()
                .border_color(rgba(palette.line))
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(rgba((color << 8) | 0x31), 0.0),
                    gpui::linear_color_stop(rgba(palette.orb), 0.72),
                ))
                .group_hover(hover, move |style| {
                    style.shadow(vec![shadow(0., 24., (color << 8) | 0x59)])
                })
                .child(glyph),
        )
        .child(
            div()
                .max_w(px(88.))
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .opacity(0.86)
                .child(SharedString::from(title.to_owned())),
        )
}
