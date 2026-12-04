use browser_core::{Tab, TabId};
use gpui::{Context, Div, Stateful, prelude::*, px, rgb, rgba};

use crate::{icons::site_icon, lively::Palette, toolbar::CLOSE_BUTTON_SIZE, window::BrowserWindow};

use super::super::{tab_close, tab_control, tab_hover, tab_icon, tab_title};

const ICON_SIZE: f32 = 16.;
const CONTENT_GAP: f32 = 6.;
const INSET_LEFT: f32 = 9.;
const INSET_RIGHT: f32 = 4.;
const BORDER: f32 = 1.;

pub(super) fn pinned(
    tab: &Tab,
    active: Option<TabId>,
    width: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    control(tab, active, width, palette, cx)
        .justify_center()
        .child(site_icon(
            &tab.address,
            ICON_SIZE,
            palette.ink,
            palette.dark,
        ))
}

pub(super) fn page(
    tab: &Tab,
    active: Option<TabId>,
    show_ring: bool,
    width: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let selected = Some(tab.id) == active;
    let show_close = selected || width >= 96.;
    let close_width = if show_close {
        CLOSE_BUTTON_SIZE + CONTENT_GAP
    } else {
        0.
    };
    let title_width =
        width - (2. * BORDER + INSET_LEFT + INSET_RIGHT + ICON_SIZE + CONTENT_GAP + close_width);
    let group = tab_hover(tab.id);
    control(tab, active, width, palette, cx)
        .group(group.clone())
        .gap(px(CONTENT_GAP))
        .child(tab_icon(tab, ICON_SIZE, palette.muted, palette, show_ring))
        .when(title_width >= 28., |row| {
            row.pl(px(INSET_LEFT)).pr(px(INSET_RIGHT)).child(
                tab_title(tab, selected, palette)
                    .w(px(title_width))
                    .flex_none()
                    .whitespace_normal()
                    .line_clamp(1),
            )
        })
        .when(title_width < 28., |row| row.justify_center())
        .when(show_close, |row| {
            row.child(tab_close(tab.id, selected, group, palette, cx))
        })
}

fn control(
    tab: &Tab,
    active: Option<TabId>,
    width: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    tab_control(tab, active, palette, cx)
        .flex_none()
        .w(px(width))
        .h(px(32.))
        .rounded(px(9.))
        .border(px(BORDER))
        .border_color(if Some(tab.id) == active {
            rgb(palette.outline)
        } else {
            rgba(0)
        })
}
