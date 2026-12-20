//! The start page's shortcuts, as the canvas draws them: a row of tiles, each a disc of glass 48 pt
//! across with the site's icon and its name under it, and a dashed disc at the end that adds one.
//! The row wraps where the page is narrow, and stays in two short rows where the profile asks.

use gpui::{
    Context, Div, EdgesRefinement, FontWeight, SharedString, Stateful, div, prelude::*, px,
    relative,
};

use super::Look;
use crate::{
    chrome::{plain, popup::Popup},
    icons::{icon, site_icon},
    locale::t,
    window::{BrowserWindow, DIALS},
};

const PRIVATE_STARTERS: &[(&str, &str)] = &[
    ("Google", "https://www.google.com/"),
    ("YouTube", "https://www.youtube.com/"),
    ("Gmail", "https://mail.google.com/"),
    ("GitHub", "https://github.com/"),
    ("Wikipedia", "https://www.wikipedia.org/"),
];

/// A tile's width, and the disc in it.
const TILE: f32 = 78.;
const DISC: f32 = 48.;

pub(super) fn render(
    browser: &BrowserWindow,
    look: Look,
    room: f32,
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
    let widest = if browser.profile.preferences.two_shortcut_rows {
        530.
    } else {
        800.
    };
    div()
        .w(px(room.min(widest)))
        .flex()
        .flex_wrap()
        .justify_center()
        .gap_x(px(8.))
        .gap_y(px(6.))
        .children(sites.into_iter().enumerate().map(|(index, (title, url))| {
            let url = url.to_owned();
            tile(index, title, Some(&url), look).on_click(cx.listener(
                move |view, event: &gpui::ClickEvent, window, cx| {
                    let mods = event.modifiers();
                    view.open_url(url.clone(), mods.platform || mods.control, window, cx);
                },
            ))
        }))
        .child(tile(usize::MAX, t("Add"), None, look).on_click(
            cx.listener(|view, _, window, cx| view.begin_input(Popup::AddShortcut, "", window, cx)),
        ))
}

/// A tile: the site's icon on a disc of glass, or the dashed disc that adds one, and the name. Under
/// the pointer the name takes the ink.
fn tile(index: usize, title: &str, url: Option<&str>, look: Look) -> Stateful<Div> {
    let group = SharedString::from(format!("start-tile-{index}"));
    let disc = div()
        .size(px(DISC))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center();
    let disc = match url {
        Some(url) => disc
            .bg(look.glass)
            .border_1()
            .border_color(look.rim_small)
            .shadow(look.small_lift())
            .child(site_icon(url, 22., plain(look.tk.ink_icon), look.dark)),
        None => {
            dashed(disc)
                .border_color(look.dash)
                .child(icon("plus", 16., plain(look.tk.ink_icon)))
        }
    };
    let ink = look.tk.ink;
    div()
        .id(("start-dial", index))
        .group(group.clone())
        .w(px(TILE))
        .flex_none()
        .py(px(6.))
        .px(px(2.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(9.))
        .rounded(px(14.))
        .cursor_pointer()
        .child(disc)
        .child(
            div()
                .max_w(relative(1.))
                .truncate()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.tk.ink_secondary)
                .group_hover(group, move |style| style.text_color(ink))
                .child(SharedString::from(title.to_owned())),
        )
}

/// The disc that adds a shortcut has a dashed rim 1.5 pt wide, as the canvas draws it.
fn dashed(mut disc: Div) -> Div {
    let width = Some(px(1.5).into());
    disc.style().border_widths = EdgesRefinement {
        top: width,
        right: width,
        bottom: width,
        left: width,
    };
    disc.border_dashed()
}
