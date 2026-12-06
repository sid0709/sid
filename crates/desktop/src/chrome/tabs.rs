mod horizontal;
mod list;
mod rail;
mod transitions;

use browser_core::{GroupColor, Tab, TabId, container_color};
use gpui::{
    AppContext as _, ClickEvent, Context, Div, FontWeight, IntoElement, MouseButton, Render,
    SharedString, Stateful, Window, div, prelude::*, px, rgb,
};

use crate::{
    icons::{icon, site_icon},
    lively::Palette,
    toolbar::close_button,
    window::BrowserWindow,
};

use super::{popup::Popup, workspace_style};

pub(crate) use horizontal::{HORIZONTAL_HEIGHT, HorizontalTabScroll, horizontal};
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
        browser.tabs.is_selected(tab.id),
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
        browser.tabs.is_selected(tab.id),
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
    let glyph = if let Some(image) = browser.favicon(tab) {
        gpui::img(image).size(px(size)).into_any_element()
    } else {
        site_icon(&tab.address, size, color, palette.dark)
    };
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .child(glyph)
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
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.close(id, window, cx);
        }))
}

fn tab_control(
    tab: &Tab,
    selected: bool,
    closing: bool,
    picked: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let control = div()
        .id(("browser-tab", id.value()))
        .relative()
        .flex()
        .items_center()
        .rounded(px(10.))
        .when(selected, |row| row.bg(rgb(palette.surface)))
        .when(picked && !selected, |row| row.bg(rgb(palette.outline)));
    if closing {
        return control;
    }
    let label = SharedString::from(tab.label().to_owned());
    control
        .cursor_pointer()
        .when(!selected, |row| {
            row.hover(move |style| style.bg(rgb(palette.wash)))
        })
        .on_hover(
            cx.listener(move |view, hovered, window, cx| view.hover_tab(id, *hovered, window, cx)),
        )
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            view.click_tab(id, event.modifiers(), window, cx)
        }))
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
        .on_drag(DraggedTab(id), move |_, _, _, cx| {
            cx.set_global(DraggingTab(id));
            cx.new(|_| TabPreview(label.clone(), palette))
        })
        .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(rgb(palette.outline)))
        .on_drop(cx.listener(move |view, dragged: &DraggedTab, _, cx| {
            if view.tabs.move_before(dragged.0, id) {
                cx.notify();
            }
        }))
}

struct DraggedTab(TabId);

/// The tab a drag is carrying. The window reads it when the drag is released outside it, to tear
/// the tab off into a window of its own or into the window under the pointer.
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

struct TabPreview(SharedString, Palette);

impl Render for TabPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(200.))
            .truncate()
            .rounded(px(10.))
            .p(px(8.))
            .bg(rgb(self.1.surface))
            .text_color(rgb(self.1.ink))
            .text_size(px(13.))
            .child(self.0.clone())
    }
}
