mod actions;
mod drag;
mod horizontal;
mod list;
mod rail;
mod transitions;

use std::{rc::Rc, time::Duration};

use browser_core::{GroupColor, Tab, TabId, container_color};
use design_tokens::{Fills, Tokens, rail as sizes, shadow};
use gpui::{
    App, AppContext as _, ClickEvent, Context, Div, FontWeight, IntoElement, MouseButton,
    MouseDownEvent, SharedString, Stateful, Window, div, prelude::*, px, rgb, rgba,
};

use crate::{
    icons::{icon, site_icon},
    lively::Palette,
    window::{
        BrowserWindow,
        tab_drag::{Axis, Edge, Look},
    },
};

use super::{popup::Popup, rings::turning};

use drag::TabPreview;
pub(crate) use drag::{DraggedTab, DraggingTab};
pub(crate) use horizontal::{HorizontalTabScroll, horizontal, horizontal_height, lights_row};
pub(crate) use rail::{collapsed, flyout, vertical};
pub(crate) use transitions::TabTransitions;
use transitions::VisualTab;

/// How far a row's icon is from its start. With the sidebar's padding it puts the icon in the
/// middle of the collapsed sidebar, where that sidebar has the tab's tile: a tab's icon does not
/// move as the sidebar widens.
const ICON_INSET: f32 = 10.;

/// What a right press on a space does, wherever the strip or the sidebar draws one: the spaces are
/// listed, as the chips across the top list them. The press goes no further, or the sidebar's own
/// right press would open the menu of the tab bar over the list.
fn list_spaces(
    cx: &Context<BrowserWindow>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(|view, event: &MouseDownEvent, window, cx| {
        cx.stop_propagation();
        view.show_context(Popup::Workspaces, event.position, window, cx);
    })
}

/// The hue of the tokens a tab group or container is drawn in.
pub(crate) fn hue(color: GroupColor) -> design_tokens::Hue {
    use design_tokens::Hue;
    match color {
        GroupColor::Blue => Hue::Blue,
        GroupColor::Red => Hue::Red,
        GroupColor::Yellow => Hue::Yellow,
        GroupColor::Green => Hue::Green,
        GroupColor::Pink => Hue::Pink,
        GroupColor::Purple => Hue::Purple,
        GroupColor::Cyan => Hue::Cyan,
        GroupColor::Grey => Hue::Grey,
    }
}

/// The color a tab group or container is drawn in: the hue's own, as a dot or a line.
pub(crate) fn group_tone(color: GroupColor) -> u32 {
    super::plain(hue(color).tone(false).icon)
}

fn container_tone(name: &str) -> u32 {
    group_tone(container_color(name))
}

fn favorite(
    tab: &Tab,
    active: Option<TabId>,
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let selected = Some(tab.id) == active;
    tab_control(
        tab,
        selected,
        false,
        browser.tab_look(tab.id, Axis::Across),
        Skin::tile(sizes::FAVORITE_RADIUS.into(), palette),
        palette,
        cx,
    )
    .h(sizes::FAVORITE_HEIGHT)
    .flex_1()
    .min_w_0()
    .justify_center()
    .when(selected, |tile| tile.shadow(shadow(tokens.row_edge)))
    .child(tab_icon(tab, browser, 22., palette.ink, palette, false))
}

/// A tab as a row of the sidebar. A tab of a group is a row further in (`kid`).
fn row(
    slot: &VisualTab,
    browser: &BrowserWindow,
    show_ring: bool,
    kid: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tab = &slot.tab;
    let selected = slot.selected;
    let group = tab_hover(tab.id);
    let tokens = Tokens::of(palette.dark);
    let row = tab_control(
        tab,
        selected,
        slot.closing,
        browser.tab_look(tab.id, Axis::Down),
        Skin::card(sizes::ROW_RADIUS.into(), palette),
        palette,
        cx,
    )
    .group(group.clone())
    .h(sizes::ROW_HEIGHT)
    .flex_none()
    .when(selected, |row| row.shadow(shadow(tokens.row_edge)))
    .pl(sizes::ROW_INSET + if kid { sizes::KID_INDENT } else { px(0.) })
    .pr(sizes::CLOSE_ROOM)
    .gap(px(10.))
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
        row.child(row_close(tab.id, group, palette, cx))
    });
    div()
        .h(sizes::ROW_HEIGHT * slot.extent)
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
        Some(image) => gpui::img(image)
            .size(px(size))
            .rounded(px((size * 0.25).round()))
            .into_any_element(),
        None if loading => turning("spinner", size, accent, Duration::from_millis(900)),
        None => site_icon(&tab.address, size, color, palette.dark),
    };
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .child(glyph)
        .when(round_icon, |icon_box| {
            icon_box.child(div().absolute().top(px(-3.)).left(px(-3.)).child(turning(
                "loading-arc",
                size + 6.,
                accent,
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
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(rgb(palette.ink))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .child(SharedString::from(tab.label().to_owned()))
}

/// The × at the end of a row, which is there while the pointer is over the row.
fn row_close(
    id: TabId,
    group: SharedString,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id(("row-close", id.value()))
        .absolute()
        .right(px(6.))
        .top(px(6.))
        .size(sizes::CLOSE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(sizes::CLOSE_RADIUS)
        .cursor_pointer()
        .opacity(0.)
        .group_hover(group, |style| style.opacity(1.))
        .hover(move |style| style.bg(fills.ghost_cool))
        .child(icon("tab-close", 13., palette.icon))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.close(id, window, cx);
        }))
}

/// How a tab is drawn as a control: the radii of its corners (top left, top right, bottom right,
/// bottom left), what fills it while it is in front, what fills it otherwise, and the wash under the
/// pointer, if it has one.
#[derive(Clone, Copy)]
pub(super) struct Skin {
    pub radii: [f32; 4],
    pub front: u32,
    pub rest: Option<gpui::Rgba>,
    pub hover: Option<gpui::Rgba>,
}

impl Skin {
    /// A row of the sidebar, on the window's frame: round on every side, the surface when it is in
    /// front, a wash of white under the pointer.
    pub(super) fn card(radius: f32, palette: Palette) -> Self {
        Self {
            radii: [radius; 4],
            front: palette.surface,
            rest: None,
            hover: Some(design_tokens::Fills::of(palette.dark).tab_wash),
        }
    }

    /// A favourite of the sidebar: a tile that is a little white at rest and whiter under the
    /// pointer, the surface when it is in front.
    pub(super) fn tile(radius: f32, palette: Palette) -> Self {
        let fills = design_tokens::Fills::of(palette.dark);
        Self {
            radii: [radius; 4],
            front: palette.surface,
            rest: Some(fills.tile),
            hover: Some(fills.tile_hover),
        }
    }

    /// A tab of the strip across the top: it stands on the strip's bottom edge, round at the top,
    /// and in front it is the surface its flares join it to. The wash under the pointer is drawn
    /// inside it.
    pub(super) fn strip(palette: Palette) -> Self {
        let corner: f32 = design_tokens::strip::TAB_RADIUS.into();
        Self {
            radii: [corner, corner, 0., 0.],
            front: palette.surf,
            rest: None,
            hover: None,
        }
    }
}

/// A tab as a control: what it shows when it is in front or picked, and what a press, a click and a
/// drag on it do. Each caller adds what it holds. `skin` is how it is drawn.
fn tab_control(
    tab: &Tab,
    selected: bool,
    closing: bool,
    look: Look,
    skin: Skin,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let accent = crate::chrome::accent(palette);
    let [top_left, top_right, bottom_right, bottom_left] = skin.radii.map(px);
    let control = div()
        .id(("browser-tab", id.value()))
        .relative()
        .flex()
        .items_center()
        .rounded_tl(top_left)
        .rounded_tr(top_right)
        .rounded_br(bottom_right)
        .rounded_bl(bottom_left)
        .when(selected, |row| row.bg(rgb(skin.front)))
        .when_some(skin.rest.filter(|_| !selected), |row, fill| row.bg(fill))
        // Tabs picked together are tinted and outlined, the one in front among them.
        .when(look.picked, |row| {
            row.child(picked_mark(selected, skin.radii, accent))
        })
        .when(look.carried, |row| row.opacity(0.4))
        // Dragged tabs held over this one make a group with it: it is ringed while they wait.
        .when(look.onto, |row| row.child(onto_ring(skin.radii, accent)))
        .when(!closing, |row| row.child(look.rects.tab(id, look.axis)))
        .children(
            look.edge
                .map(|edge| drop_line(edge, look.axis, palette.ink)),
        );
    if closing {
        return control;
    }
    let label = SharedString::from(tab.label().to_owned());
    let view = cx.weak_entity();
    control
        .cursor_pointer()
        .when_some(skin.hover.filter(|_| !selected), |row, wash| {
            row.hover(move |style| style.bg(wash))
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
fn picked_mark(selected: bool, radii: [f32; 4], accent: u32) -> Div {
    let [top_left, top_right, bottom_right, bottom_left] = radii.map(px);
    div()
        .absolute()
        .inset_0()
        .rounded_tl(top_left)
        .rounded_tr(top_right)
        .rounded_br(bottom_right)
        .rounded_bl(bottom_left)
        .border_1()
        .border_color(rgba(accent << 8 | 0xb0))
        .when(!selected, |mark| mark.bg(rgba(accent << 8 | 0x2a)))
}

/// The ring of a tab that dragged tabs are held over, to make a group with it: the accent, 2 px,
/// inside the tab's corners.
fn onto_ring(radii: [f32; 4], accent: u32) -> Div {
    let [top_left, top_right, bottom_right, bottom_left] = radii.map(px);
    div()
        .absolute()
        .inset_0()
        .rounded_tl(top_left)
        .rounded_tr(top_right)
        .rounded_br(bottom_right)
        .rounded_bl(bottom_left)
        .border_2()
        .border_color(rgb(accent))
        .bg(rgba(accent << 8 | 0x1f))
}

/// The line that shows where dragged tabs would land, along the edge of the tab they land beside:
/// two points of ink, as the canvas draws it.
fn drop_line(edge: Edge, axis: Axis, ink: u32) -> Div {
    let line = div().absolute().rounded_full().bg(rgb(ink));
    match (axis, edge) {
        (Axis::Across, Edge::Before) => line.top(px(6.)).bottom(px(6.)).left(px(-2.)).w(px(2.)),
        (Axis::Across, Edge::After) => line.top(px(6.)).bottom(px(6.)).right(px(-2.)).w(px(2.)),
        (Axis::Down, Edge::Before) => line.left(px(6.)).right(px(6.)).top(px(-1.)).h(px(2.)),
        (Axis::Down, Edge::After) => line.left(px(6.)).right(px(6.)).bottom(px(-1.)).h(px(2.)),
    }
}
