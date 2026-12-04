use browser_core::{Tab, TabId};
use gpui::{
    AppContext as _, Context, Div, Render, SharedString, Stateful, Window, div, prelude::*, px,
    rgb, rgba,
};

use crate::{icons::site_icon, lively::Palette, toolbar::CLOSE_BUTTON_SIZE, window::BrowserWindow};

use super::super::{tab_close, tab_control, tab_hover, tab_title};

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
        .child(site_icon(
            &tab.address,
            ICON_SIZE,
            palette.muted,
            palette.dark,
        ))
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
    let title = SharedString::from(tab.label().to_owned());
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
        .tooltip(move |_, cx| cx.new(|_| TitleTooltip(title.clone(), palette)).into())
}

struct TitleTooltip(SharedString, Palette);

impl Render for TitleTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(360.))
            .rounded(px(7.))
            .px(px(8.))
            .py(px(4.))
            .border_1()
            .border_color(rgb(self.1.outline))
            .bg(rgb(self.1.surface))
            .text_color(rgb(self.1.ink))
            .text_size(px(12.))
            .child(self.0.clone())
    }
}
