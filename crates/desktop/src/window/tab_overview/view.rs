//! How the tab overview is drawn: a bar with the count of tabs, New Tab and Close, and below it a
//! grid of cards, one a tab, each with the picture the tab previews took of its page (or its icon
//! when there is none), its title and a button that closes it.

use browser_core::Tab;
use gpui::{
    AnyElement, Context, FontWeight, KeyDownEvent, ObjectFit, Window, div, img, prelude::*, px, rgb,
};

use crate::{
    icons::{icon, site_icon},
    keymap::ShowTabOverview,
    lively::Palette,
    locale::{phrase, t},
    window::BrowserWindow,
};

const CARD_WIDTH: f32 = 248.;
const PICTURE_HEIGHT: f32 = 150.;

impl BrowserWindow {
    pub(in crate::window) fn tab_overview_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.chrome_palette();
        let accent = crate::chrome::accent(palette);
        let picked = self
            .tab_overview
            .picked
            .or_else(|| self.tabs.active().map(|tab| tab.id));
        let order = self.tabs.strip_order();
        let cards: Vec<AnyElement> = order
            .iter()
            .filter_map(|id| self.tabs.iter().find(|tab| tab.id == *id))
            .map(|tab| self.overview_card(tab, picked == Some(tab.id), palette, accent, cx))
            .collect();
        let title = if cards.len() == 1 {
            t("1 Tab").to_owned()
        } else {
            phrase("{} Tabs", &[&cards.len()])
        };
        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette.canvas))
            .text_color(rgb(palette.ink))
            .font_family(".SystemUIFont");
        if let Some(focus) = &self.tab_overview.focus {
            root = root.track_focus(focus);
        }
        root.on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
            view.overview_key(event, window, cx)
        }))
        .on_action(cx.listener(|view, _: &ShowTabOverview, window, cx| {
            view.close_tab_overview(None, window, cx)
        }))
        .child(
            div()
                .h(px(52.))
                .px(px(24.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    bar_button("tab-overview-new", t("New Tab"), palette).on_click(cx.listener(
                        |view, _, window, cx| {
                            view.close_tab_overview(None, window, cx);
                            view.new_tab(window, cx);
                        },
                    )),
                )
                .child(
                    bar_button("tab-overview-done", t("Close"), palette).on_click(
                        cx.listener(|view, _, window, cx| {
                            view.close_tab_overview(None, window, cx)
                        }),
                    ),
                ),
        )
        .child(
            div()
                .id("tab-overview-grid")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(24.))
                .pb(px(24.))
                .child(div().flex().flex_wrap().gap(px(18.)).children(cards)),
        )
        .into_any_element()
    }

    fn overview_card(
        &self,
        tab: &Tab,
        picked: bool,
        palette: Palette,
        accent: u32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = tab.id;
        let picture = match self.overview_picture(tab) {
            Some(image) => img(image)
                .w_full()
                .h(px(PICTURE_HEIGHT))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .w_full()
                .h(px(PICTURE_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(palette.wash))
                .child(site_icon(&tab.address, 36., palette.muted, palette.dark))
                .into_any_element(),
        };
        let small_icon = match self.favicon(tab) {
            Some(image) => img(image).size(px(16.)).flex_none().into_any_element(),
            None => site_icon(&tab.address, 16., palette.muted, palette.dark),
        };
        let close = div()
            .id(("tab-overview-close", id.value()))
            .size(px(22.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(11.))
            .hover(|close| close.bg(rgb(palette.wash)))
            .child(icon("close", 12., palette.muted))
            .on_click(cx.listener(move |view, _, window, cx| {
                cx.stop_propagation();
                view.close_tabs(&[id], window, cx);
                cx.notify();
            }));
        div()
            .id(("tab-overview-card", id.value()))
            .w(px(CARD_WIDTH))
            .flex()
            .flex_col()
            .rounded(px(12.))
            .overflow_hidden()
            .border_2()
            .border_color(rgb(if picked { accent } else { palette.outline }))
            .bg(rgb(palette.surface))
            .shadow(palette.panel_lift())
            .cursor_pointer()
            .on_click(
                cx.listener(move |view, _, window, cx| {
                    view.close_tab_overview(Some(id), window, cx)
                }),
            )
            .child(picture)
            .child(
                div()
                    .h(px(38.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(small_icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .child(tab.label().to_owned()),
                    )
                    .child(close),
            )
            .into_any_element()
    }

    fn overview_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.modified() {
            return;
        }
        match key.key.as_str() {
            "escape" => self.close_tab_overview(None, window, cx),
            "enter" => {
                let picked = self.tab_overview.picked;
                self.close_tab_overview(picked, window, cx);
            }
            "left" => self.pick_in_overview(-1, cx),
            "right" => self.pick_in_overview(1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn bar_button(
    id: &'static str,
    label: &'static str,
    palette: Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(30.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgb(palette.outline))
        .hover(|button| button.bg(rgb(palette.wash)))
        .cursor_pointer()
        .text_size(px(13.))
        .child(label)
}
