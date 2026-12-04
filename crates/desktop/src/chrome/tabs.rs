mod horizontal;
mod list;
mod rail;
mod transitions;

use browser_core::{Tab, TabId};
use gpui::{
    AppContext as _, Context, Div, FontWeight, IntoElement, MouseButton, Render, SharedString,
    Stateful, Window, div, prelude::*, px, rgb,
};

use crate::{
    icons::{icon, site_icon},
    lively::Palette,
    toolbar::close_button,
    window::BrowserWindow,
};

use super::{popup::Popup, workspace_style};

pub(crate) use horizontal::{HORIZONTAL_HEIGHT, HorizontalTabScroll, horizontal};
pub(crate) use rail::vertical;
pub(crate) use transitions::TabTransitions;
use transitions::VisualTab;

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
    tab_control(tab, Some(tab.id) == active, false, palette, cx)
        .h(px(44.))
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
    let row = tab_control(tab, selected, slot.closing, palette, cx)
        .group(group.clone())
        .h(px(34.))
        .flex_none()
        .when(selected, |row| row.shadow(palette.tab_lift()))
        .pl(px(10.))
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
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let control = div()
        .id(("browser-tab", id.value()))
        .flex()
        .items_center()
        .rounded(px(10.))
        .when(selected, |row| row.bg(rgb(palette.surface)));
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
        .on_click(cx.listener(move |view, _, window, cx| view.activate(id, window, cx)))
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
