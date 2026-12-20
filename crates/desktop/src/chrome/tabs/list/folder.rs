//! A group of tabs as the canvas draws a folder: its icon in the group's color, its name, and, with
//! the group folded, how many tabs are in it. Its tabs are rows further in.

use browser_core::GroupColor;
use design_tokens::{Fills, Tokens, rail, shadow};
use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{chrome::plain, icons::icon, lively::Palette, window::BrowserWindow};

use super::{
    super::{VisualTab, hue},
    pair,
};

pub(super) fn group(
    name: &str,
    tabs: &[&VisualTab],
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let members = || {
        tabs.iter()
            .copied()
            .filter(|tab| tab.tab.group.as_deref() == Some(name))
    };
    let count = members().filter(|slot| !slot.closing).count();
    let label = SharedString::from(name.to_owned());
    let collapsed = browser.tabs.group_collapsed(name);
    let color = members()
        .next()
        .map_or(GroupColor::default(), |slot| slot.tab.group_color);
    // A folded group holds the tab in front: it stands for it, as the tab would.
    let holds_front = collapsed && members().any(|tab| tab.selected && !tab.closing);
    let (tokens, fills) = (Tokens::of(palette.dark), Fills::of(palette.dark));
    let show_ring = browser.profile.preferences.performance.show_inactive_ring;
    let toggled = name.to_owned();
    div()
        .flex()
        .flex_col()
        .gap(rail::ROW_GAP)
        .child(
            browser.flip.part(
                crate::chrome::flip::Key::group(name),
                div()
                    .id(label.clone())
                    .relative()
                    .h(rail::ROW_HEIGHT)
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(rail::ROW_INSET)
                    .rounded(rail::ROW_RADIUS)
                    .cursor_pointer()
                    // Tabs dragged onto the folder go into the group.
                    .child(browser.tab_drag.rects.group(name))
                    // Dragged tabs let go now would go into the group: its folder is ringed in its colour.
                    .when(
                        browser.tab_drag.onto_mark
                            == Some(crate::window::tab_drag::maths::Onto::Group(name.to_owned())),
                        |row| {
                            row.border_2()
                                .border_color(hue(color).tone(palette.dark).icon)
                        },
                    )
                    .when(holds_front, |row| {
                        row.bg(tokens.card).shadow(shadow(tokens.row_edge))
                    })
                    .when(!holds_front, |row| {
                        row.hover(move |style| style.bg(fills.tab_wash))
                    })
                    .child(
                        div()
                            .w(px(16.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(
                                if collapsed {
                                    "folder-closed"
                                } else {
                                    "folder-open"
                                },
                                17.,
                                plain(hue(color).tone(palette.dark).icon),
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
                    )
                    .when(collapsed, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(rgb(palette.muted))
                                .child(count.to_string()),
                        )
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.tabs.toggle_group(&toggled);
                        cx.notify();
                    })),
            ),
        )
        .when(!collapsed, |folder| {
            folder.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(rail::ROW_GAP)
                    .children(pair::rows(
                        &members().collect::<Vec<_>>(),
                        true,
                        browser,
                        show_ring,
                        palette,
                        cx,
                    )),
            )
        })
}
