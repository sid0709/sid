mod list;
mod rail;

use browser_core::{Tab, TabId};
use gpui::{
    AppContext as _, Context, Div, FontWeight, IntoElement, MouseButton, Render, SharedString,
    Stateful, Window, div, prelude::*, px, rgb,
};

use crate::{
    icons::{icon, site_icon},
    lively::Palette,
    toolbar::{chrome_button, close_button},
    window::BrowserWindow,
};

use super::{drag_region, popup::Popup, window_inset, workspace_style};

pub(crate) use rail::vertical;

pub(crate) const HORIZONTAL_HEIGHT: f32 = 44.;

pub(crate) fn horizontal(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    let inset = window_inset(window);
    let pinned = browser.tabs.visible().filter(|tab| tab.pinned);
    let pinned_count = browser.tabs.visible().filter(|tab| tab.pinned).count();
    let pages = browser.tabs.visible().filter(|tab| !tab.pinned);
    let page_count = browser
        .tabs
        .visible()
        .filter(|tab| !tab.pinned)
        .count()
        .max(1) as f32;
    let available = width - inset - 31. - 78. - 40. * pinned_count as f32;
    let tab_width = (available / page_count - 4.).clamp(72., 216.);
    let active = browser.tabs.active().map(|tab| tab.id);
    let workspace = browser.tabs.workspace();
    div()
        .h(px(HORIZONTAL_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .pr(px(10.))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::TabBar, event.position, window, cx);
            }),
        )
        .child(drag_region(inset))
        .child(
            chrome_button("rail", 28., palette, true)
                .on_click(cx.listener(|view, _, _, cx| view.toggle_rail(cx))),
        )
        .child(workspace_badge(workspace, 20.))
        .child(
            div()
                .id("horizontal-tabs")
                .h_full()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(4.))
                .overflow_x_scroll()
                .children(pinned.map(|tab| favorite(tab, active, 34., palette, cx)))
                .children(pages.map(|tab| row(tab, active, Some(tab_width), palette, cx))),
        )
        .child(
            chrome_button("plus", 30., palette, true)
                .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx))),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .min_w(px(12.))
                .window_control_area(gpui::WindowControlArea::Drag),
        )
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
    height: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    tab_control(tab, active, palette, cx)
        .h(px(height))
        .when(height == 34., |tile| tile.w(px(34.)).flex_none())
        .when(height != 34., |tile| tile.flex_1().min_w_0())
        .justify_center()
        .rounded(px(if height == 34. { 10. } else { 14. }))
        .when(Some(tab.id) != active && height != 34., |tile| {
            tile.bg(rgb(palette.surface)).shadow(palette.tab_lift())
        })
        .child(site_icon(
            &tab.address,
            if height == 34. { 16. } else { 22. },
            palette.ink,
            palette.dark,
        ))
}

fn row(
    tab: &Tab,
    active: Option<TabId>,
    width: Option<f32>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let selected = Some(tab.id) == active;
    let id = tab.id;
    let group = SharedString::from(format!("tab-hover-{}", id.value()));
    let close = close_button(palette)
        .when(!selected, |button| {
            button
                .opacity(0.)
                .group_hover(group.clone(), |style| style.opacity(1.))
        })
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.close(id, window, cx);
        }));
    tab_control(tab, active, palette, cx)
        .group(group)
        .h(px(34.))
        .flex_none()
        .when_some(width, |row, width| row.w(px(width)).rounded(px(12.)))
        .pl(px(10.))
        .pr(px(4.))
        .gap(px(8.))
        .child(site_icon(&tab.address, 16., palette.muted, palette.dark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .text_color(rgb(if selected { palette.ink } else { palette.muted }))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .child(SharedString::from(tab.label().to_owned())),
        )
        .child(close)
}

fn tab_control(
    tab: &Tab,
    active: Option<TabId>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let id = tab.id;
    let selected = Some(id) == active;
    let label = SharedString::from(tab.label().to_owned());
    div()
        .id(("browser-tab", id.value()))
        .flex()
        .items_center()
        .rounded(px(10.))
        .cursor_pointer()
        .when(selected, |row| {
            row.bg(rgb(palette.surface)).shadow(palette.tab_lift())
        })
        .when(!selected, |row| {
            row.hover(move |style| style.bg(rgb(palette.wash)))
        })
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
