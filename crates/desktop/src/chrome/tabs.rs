mod horizontal;
mod list;
mod rail;
mod transitions;

use std::{cell::Cell, rc::Rc, time::Duration};

use agent_home::frame::turning;
use browser_core::{GroupColor, Tab, TabId, container_color};
use gpui::{
    AppContext as _, ClickEvent, Context, Div, FontWeight, IntoElement, MouseButton,
    MouseDownEvent, Render, SharedString, Stateful, Window, WindowId, div, prelude::*, px, rgb,
    rgba,
};

use crate::{
    icons::{icon, site_icon},
    lively::Palette,
    toolbar::close_button,
    window::{
        BrowserWindow,
        tab_drag::{Axis, Edge, Look},
    },
};

use super::{popup::Popup, workspace_style};

pub(crate) use horizontal::{HorizontalTabScroll, horizontal, horizontal_height};
pub(crate) use rail::{collapsed, flyout, vertical};
pub(crate) use transitions::TabTransitions;
use transitions::VisualTab;

/// How far a row's icon is from its start. With the sidebar's padding it puts the icon in the
/// middle of the collapsed sidebar, where that sidebar has the tab's tile: a tab's icon does not
/// move as the sidebar widens.
const ICON_INSET: f32 = 10.;

/// How tall the tile of a pinned tab is, in the sidebar that has the pinned tabs as big tiles.
const FAVORITE_ROW: f32 = 44.;

/// The color a tab group or container is drawn in.
pub(crate) fn group_tone(color: GroupColor) -> u32 {
    match color {
        GroupColor::Blue => 0x1a73e8,
        GroupColor::Red => 0xd93025,
        GroupColor::Yellow => 0xf9ab00,
        GroupColor::Green => 0x1e8e3e,
        GroupColor::Pink => 0xd01884,
        GroupColor::Purple => 0x9334e6,
        GroupColor::Cyan => 0x12b5cb,
        GroupColor::Grey => 0x80868b,
    }
}

fn container_tone(name: &str) -> u32 {
    group_tone(container_color(name))
}

fn workspace_badge(index: usize, size: f32) -> Div {
    let (glyph, tone) = workspace_style(index);
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.28))
        .bg(rgb(tone))
        .child(icon(glyph, size * 0.57, 0xffffff))
}

fn favorite(
    tab: &Tab,
    active: Option<TabId>,
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    tab_control(
        tab,
        Some(tab.id) == active,
        false,
        browser.tab_look(tab.id, Axis::Across),
        14.,
        palette,
        cx,
    )
    .h(px(FAVORITE_ROW))
    .flex_1()
    .min_w_0()
    .justify_center()
    .rounded(px(14.))
    .bg(rgb(palette.surface))
    .shadow(palette.tab_lift())
    .child(tab_icon(tab, browser, 22., palette.ink, palette, false))
}

fn row(
    slot: &VisualTab,
    browser: &BrowserWindow,
    show_ring: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tab = &slot.tab;
    let selected = slot.selected;
    let group = tab_hover(tab.id);
    let row = tab_control(
        tab,
        selected,
        slot.closing,
        browser.tab_look(tab.id, Axis::Down),
        10.,
        palette,
        cx,
    )
    .group(group.clone())
    .h(px(34.))
    .flex_none()
    .when(selected, |row| row.shadow(palette.tab_lift()))
    .pl(px(ICON_INSET))
    .pr(px(4.))
    .gap(px(8.))
    .child(tab_icon(
        tab,
        browser,
        16.,
        palette.muted,
        palette,
        show_ring,
    ))
    .when(tab.audible || tab.muted, |row| {
        row.child(audio_button(tab, palette, cx))
    })
    .child(tab_title(tab, selected, palette).flex_1().min_w_0())
    .when(!slot.closing, |row| {
        row.child(tab_close(tab.id, selected, group, palette, cx))
    });
    div()
        .h(px(34. * slot.extent))
        .flex_none()
        .when(slot.extent < 1., |clip| {
            clip.overflow_hidden().opacity(slot.extent)
        })
        .child(row)
}

fn tab_icon(
    tab: &Tab,
    browser: &BrowserWindow,
    size: f32,
    color: u32,
    palette: Palette,
    show_ring: bool,
) -> Div {
    // While the page loads, as in Chrome's tabs, an arc turns round the site's icon when Sid has
    // it (the one the page sent, or the one the window has from the site), and a ring turns where
    // the icon goes when it has none.
    let loading = tab.navigation.loading;
    let accent = crate::chrome::accent(palette);
    let favicon = browser.favicon(tab);
    let round_icon = loading && favicon.is_some();
    let glyph = match favicon {
        Some(image) => gpui::img(image).size(px(size)).into_any_element(),
        None if loading => {
            turning(icon("spinner", size, accent), Duration::from_millis(900)).into_any_element()
        }
        None => site_icon(&tab.address, size, color, palette.dark),
    };
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .child(glyph)
        .when(round_icon, |icon_box| {
            icon_box.child(div().absolute().top(px(-3.)).left(px(-3.)).child(turning(
                icon("loading-arc", size + 6., accent),
                Duration::from_millis(900),
            )))
        })
        .when(tab.inactive && show_ring, |icon| {
            icon.child(
                div()
                    .absolute()
                    .inset(px(-3.))
                    .rounded_full()
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(palette.subtle)),
            )
        })
        .when_some(tab.container.as_deref(), |icon, name| {
            icon.child(
                div()
                    .absolute()
                    .right(px(-3.))
                    .bottom(px(-3.))
                    .size(px(7.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(palette.surface))
                    .bg(rgb(container_tone(name))),
            )
        })
}

/// The speaker shown on a tab that is playing sound or is muted. A click mutes or unmutes it.
pub(super) fn audio_button(
    tab: &Tab,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let color = if tab.muted {
        palette.muted
    } else {
        crate::chrome::accent(palette)
    };
    div()
        .id(("tab-audio", id.value()))
        .flex_none()
        .cursor_pointer()
        .child(icon("waveform", 14., color))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.toggle_tab_mute(id, window, cx);
        }))
}

fn tab_hover(id: TabId) -> SharedString {
    format!("tab-hover-{}", id.value()).into()
}

fn tab_title(tab: &Tab, selected: bool, palette: Palette) -> Div {
    div()
        .truncate()
        .text_size(px(13.))
        .text_color(rgb(if selected { palette.ink } else { palette.muted }))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .child(SharedString::from(tab.label().to_owned()))
}

fn tab_close(
    id: TabId,
    selected: bool,
    group: SharedString,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    close_button(palette)
        .when(!selected, |button| {
            button
                .opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.close(id, window, cx);
        }))
}

/// A tab as a control: what it shows when it is in front or picked, and what a press, a click and a
/// drag on it do. Each caller adds what it holds. `radius` is how round its corners are.
fn tab_control(
    tab: &Tab,
    selected: bool,
    closing: bool,
    look: Look,
    radius: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let accent = crate::chrome::accent(palette);
    let control = div()
        .id(("browser-tab", id.value()))
        .relative()
        .flex()
        .items_center()
        .rounded(px(radius))
        .when(selected, |row| row.bg(rgb(palette.surface)))
        // Tabs picked together are tinted and outlined, the one in front among them.
        .when(look.picked, |row| {
            row.child(picked_mark(selected, radius, accent))
        })
        .when(look.carried, |row| row.opacity(0.4))
        .when(!closing, |row| row.child(look.rects.tab(id, look.axis)))
        .children(look.edge.map(|edge| drop_line(edge, look.axis, accent)));
    if closing {
        return control;
    }
    let label = SharedString::from(tab.label().to_owned());
    let view = cx.weak_entity();
    control
        .cursor_pointer()
        .when(!selected, |row| {
            row.hover(move |style| style.bg(rgb(palette.wash)))
        })
        .on_hover(
            cx.listener(move |view, hovered, window, cx| view.hover_tab(id, *hovered, window, cx)),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                view.press_tab(id, event.position, event.modifiers, window, cx)
            }),
        )
        .on_click(
            cx.listener(move |view, _: &ClickEvent, window, cx| view.click_tab(id, window, cx)),
        )
        .on_mouse_up(
            MouseButton::Middle,
            cx.listener(move |view, _, window, cx| view.close(id, window, cx)),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                view.show_context(Popup::Tab(id), event.position, window, cx);
            }),
        )
        .on_drag(DraggedTab(id), move |dragged, _, window, cx| {
            let begun = view.update(cx, |browser, cx| {
                (
                    browser.begin_tab_drag(dragged.0, cx),
                    browser.page_focus.clone(),
                    browser.tab_drag.hide_chip.clone(),
                )
            });
            let (count, hidden) = match begun {
                Ok((count, focus, hidden)) => {
                    window.focus(&focus);
                    (count, hidden)
                }
                Err(_) => (1, Rc::default()),
            };
            cx.set_global(DraggingTab(dragged.0));
            cx.new(|_| TabPreview {
                label: label.clone(),
                count,
                palette,
                home: window.window_handle().window_id(),
                hidden,
            })
        })
}

/// What marks a tab as one of the picked: a tint, which the tab in front has no use for, and an
/// outline. It lies over the whole tab and takes no press.
fn picked_mark(selected: bool, radius: f32, accent: u32) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .border_1()
        .border_color(rgba(accent << 8 | 0xb0))
        .when(!selected, |mark| mark.bg(rgba(accent << 8 | 0x2a)))
}

/// The line that shows where dragged tabs would land, along the edge of the tab they land beside.
fn drop_line(edge: Edge, axis: Axis, accent: u32) -> Div {
    let line = div().absolute().rounded_full().bg(rgb(accent));
    match (axis, edge) {
        (Axis::Across, Edge::Before) => line.top(px(3.)).bottom(px(3.)).left(px(0.)).w(px(3.)),
        (Axis::Across, Edge::After) => line.top(px(3.)).bottom(px(3.)).right(px(0.)).w(px(3.)),
        (Axis::Down, Edge::Before) => line.left(px(6.)).right(px(6.)).top(px(0.)).h(px(3.)),
        (Axis::Down, Edge::After) => line.left(px(6.)).right(px(6.)).bottom(px(0.)).h(px(3.)),
    }
}

/// The tab a drag grabbed. The tabs it carries are the picked ones when this is one of them.
pub(crate) struct DraggedTab(pub(crate) TabId);

/// The tab a drag is carrying. The window reads it when the drag is released, to put the tabs where
/// they were dropped, or to take them out of the strip.
pub(crate) struct DraggingTab(pub(crate) TabId);

impl gpui::Global for DraggingTab {}

impl DraggingTab {
    /// Takes the record of the drag that a release of the mouse ends, if it was a tab's.
    ///
    /// Every release of every button asks, and almost none of them end a tab drag, so having no
    /// record is the usual answer. `remove_global` panics without one, and a panic in a mouse
    /// handler ends the whole browser.
    pub(crate) fn take(cx: &mut gpui::App) -> Option<TabId> {
        cx.has_global::<Self>()
            .then(|| cx.remove_global::<Self>().0)
    }
}

/// What follows the pointer while tabs are dragged: the grabbed tab's name, as a stack with the
/// number of tabs on it when there are several.
struct TabPreview {
    label: SharedString,
    count: usize,
    palette: Palette,
    /// The window the drag began in. GPUI draws what follows the pointer in every window, each at
    /// where the pointer last was in it; only this one hears it move.
    home: WindowId,
    /// Not drawn while the window it is in goes with the pointer (`tab_drag/carry.rs`).
    hidden: Rc<Cell<bool>>,
}

impl Render for TabPreview {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if window.window_handle().window_id() != self.home || self.hidden.get() {
            return div().into_any_element();
        }
        let palette = self.palette;
        let accent = crate::chrome::accent(palette);
        let layer = |offset: f32| {
            div()
                .absolute()
                .top(px(offset))
                .left(px(offset))
                .right(px(-offset))
                .bottom(px(-offset))
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(palette.outline))
                .bg(rgb(palette.wash))
        };
        div()
            .relative()
            .pb(px(if self.count > 1 { 8. } else { 0. }))
            .pr(px(if self.count > 1 { 8. } else { 0. }))
            .when(self.count > 2, |stack| stack.child(layer(8.)))
            .when(self.count > 1, |stack| stack.child(layer(4.)))
            .child(
                div()
                    .relative()
                    .max_w(px(200.))
                    .truncate()
                    .rounded(px(10.))
                    .p(px(8.))
                    .border_1()
                    .border_color(rgb(palette.outline))
                    .bg(rgb(palette.surface))
                    .shadow(palette.tab_lift())
                    .text_color(rgb(palette.ink))
                    .text_size(px(13.))
                    .child(self.label.clone()),
            )
            .when(self.count > 1, |stack| {
                stack.child(
                    div()
                        .absolute()
                        .top(px(-8.))
                        .right(px(0.))
                        .min_w(px(20.))
                        .h(px(20.))
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(accent))
                        .text_color(rgb(0xffffff))
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .child(SharedString::from(self.count.to_string())),
                )
            })
            .into_any_element()
    }
}
