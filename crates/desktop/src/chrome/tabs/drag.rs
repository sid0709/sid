//! What a drag of tabs is made of: the tab that was grabbed, the record of the drag in progress, and
//! what follows the pointer while it goes.

use std::{cell::Cell, rc::Rc};

use browser_core::TabId;
use gpui::{
    Context, FontWeight, IntoElement, Render, SharedString, Window, WindowId, div, prelude::*, px,
    rgb,
};

use crate::lively::Palette;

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
pub(super) struct TabPreview {
    pub(super) label: SharedString,
    pub(super) count: usize,
    pub(super) palette: Palette,
    /// The window the drag began in. GPUI draws what follows the pointer in every window, each at
    /// where the pointer last was in it; only this one hears it move.
    pub(super) home: WindowId,
    /// Not drawn while the window it is in goes with the pointer (`tab_drag/carry.rs`).
    pub(super) hidden: Rc<Cell<bool>>,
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
