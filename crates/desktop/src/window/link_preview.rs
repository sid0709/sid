//! Preview Link, in a link's menu, or a link held pressed or clicked with Shift and Option: the
//! link opens beside the page as a preview, with a bar that keeps it as a tab or closes it. The
//! page the person was on stays where it was.

use browser_core::{TabId, web_address};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};

use super::BrowserWindow;
use crate::{lively::Palette, locale::t};

impl BrowserWindow {
    pub(crate) fn preview_link(
        &mut self,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if web_address(&address).is_none() {
            return;
        }
        // A preview open already gives way to the new one.
        if let Some(previous) = self.link_preview.take() {
            self.close(previous, window, cx);
        }
        let Some(active) = self
            .tabs
            .active()
            .filter(|tab| !tab.pinned && self.tabs.split_partner(tab.id).is_none())
            .map(|tab| tab.id)
        else {
            self.open_url(address, true, window, cx);
            return;
        };
        self.open_split(active, address, window, cx);
        self.link_preview = self.tabs.split_partner(active);
        cx.notify();
    }

    /// A link the person held pressed, or clicked with Shift and Option, on a page that is shown:
    /// it is previewed as Preview Link in its menu does. The pages are told whether to watch for
    /// this (`poll_gestures`); a page out of sight has nothing to preview beside.
    pub(super) fn peek_link(
        &mut self,
        tab: TabId,
        address: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let front = self.tabs.active().is_some_and(|active| active.id == tab);
        let shown = front || self.visible_split_partner() == Some(tab);
        if !self.profile.preferences.gestures.peek_links || self.full_agent || !shown {
            return;
        }
        if !front && self.tabs.activate(tab) {
            self.selection_changed(window, cx);
        }
        self.preview_link(address, window, cx);
    }

    /// Drops the preview mark of a tab that closed.
    pub(super) fn forget_link_preview(&mut self, tab: TabId) {
        if self.link_preview == Some(tab) {
            self.link_preview = None;
        }
    }

    fn keep_preview(&mut self, cx: &mut Context<Self>) {
        self.link_preview = None;
        cx.notify();
    }

    fn close_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(preview) = self.link_preview.take() {
            self.close(preview, window, cx);
        }
        cx.notify();
    }

    pub(super) fn link_preview_bar(&self, palette: Palette, cx: &Context<Self>) -> Option<Div> {
        let preview = self.link_preview?;
        let shown = self
            .tabs
            .active_split()
            .is_some_and(|(left, right)| left == preview || right == preview);
        if self.full_agent || !shown {
            return None;
        }
        let site = self
            .tabs
            .iter()
            .find(|tab| tab.id == preview)
            .and_then(|tab| url::Url::parse(&tab.address).ok())
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default();
        let button = |id: &'static str, label: &'static str| {
            crate::toolbar::round_button(id, 24., palette, true)
                .px(px(12.))
                .w_auto()
                .child(t(label))
        };
        Some(
            div()
                .mx(px(8.))
                .mb(px(4.))
                .rounded(px(8.))
                .h(px(36.))
                .px(px(12.))
                .flex()
                .gap(px(8.))
                .items_center()
                .bg(rgb(palette.plate))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("{} {site}", t("Preview of"))),
                )
                .child(
                    button("preview-keep", "Keep as Tab")
                        .on_click(cx.listener(|browser, _, _, cx| browser.keep_preview(cx))),
                )
                .child(button("preview-close", "Close Preview").on_click(
                    cx.listener(|browser, _, window, cx| browser.close_preview(window, cx)),
                )),
        )
    }
}
