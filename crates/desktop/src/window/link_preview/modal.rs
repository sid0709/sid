//! How a link's preview is drawn: over the page area, the page behind dimmed, and in the middle
//! a card with the preview's site, its buttons, and the rectangle its page is shown in.

use engine_cef::Viewport;
use gpui::{
    Context, Div, FontWeight, MouseButton, ObjectFit, Stateful, canvas, div, img, prelude::*, px,
    relative, rgb, rgba,
};

use super::BrowserWindow;
use crate::{chrome, icons::icon, lively::Palette, locale::t};

/// How dark the page behind the preview is made, as the alpha of black over it.
const SCRIM: u32 = 0x0000_0073;
/// The card's share of the page area's width, and the most it takes.
const WIDTH: f32 = 0.86;
const WIDEST: f32 = 1240.;
/// The room above and below the card, and the height of its bar.
const ROOM: f32 = 22.;
const BAR: f32 = 44.;

impl BrowserWindow {
    /// The preview over the page area, while it is on show.
    pub(in crate::window) fn link_preview_modal(
        &self,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let preview = self.link_preview_open()?;
        let bounds = preview.bounds.clone();
        let surface = canvas(
            move |area, window, _| {
                bounds.set(Some(Viewport {
                    x: area.origin.x.to_f64().round() as i32,
                    y: area.origin.y.to_f64().round() as i32,
                    width: area.size.width.to_f64().round().max(1.) as i32,
                    height: area.size.height.to_f64().round().max(1.) as i32,
                    scale: window.scale_factor(),
                }));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let card = div()
            .id("link-preview-card")
            .flex()
            .flex_col()
            .w(relative(WIDTH))
            .max_w(px(WIDEST))
            .h_full()
            .rounded(px(18.))
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgb(palette.line))
            .shadow(vec![
                chrome::shadow(18., 48., 0x0000_0059),
                chrome::shadow(2., 6., 0x0000_0026),
            ])
            // A press on the card is the card's, and not one beside the preview.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.link_preview_bar(palette, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .mx(px(6.))
                    .mb(px(6.))
                    .rounded(px(14.))
                    .overflow_hidden()
                    .bg(rgb(palette.plate))
                    .child(surface),
            );
        let mut modal = div()
            .id("link-preview")
            .absolute()
            .inset_0()
            .rounded(px(14.))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .py(px(ROOM))
            .px(px(ROOM))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|browser, _, window, cx| {
                    browser.close_link_preview(window, cx);
                }),
            );
        if let Some(picture) = preview.backdrop.clone() {
            modal = modal.child(
                img(picture)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }
        Some(
            modal
                .child(div().absolute().inset_0().bg(rgba(SCRIM)))
                .child(card),
        )
    }

    /// The card's bar: the preview's icon, title and site, Open in New Tab and the close button.
    fn link_preview_bar(&self, palette: Palette, cx: &Context<Self>) -> Div {
        let Some(preview) = self.link_preview.as_ref() else {
            return div();
        };
        let site = url::Url::parse(&preview.address)
            .ok()
            .and_then(|url| {
                url.host_str()
                    .map(|host| host.trim_start_matches("www.").to_owned())
            })
            .unwrap_or_default();
        let title = if preview.title.is_empty() {
            if preview.navigation.loading {
                format!("{}…", t("Loading"))
            } else {
                site.clone()
            }
        } else {
            preview.title.clone()
        };
        let mark = match self.favicons.of(preview.page, &preview.address) {
            Some(image) => img(image).size(px(16.)).flex_none().into_any_element(),
            None => icon("globe", 15., palette.muted)
                .flex_none()
                .into_any_element(),
        };
        let open = crate::toolbar::round_button("link-preview-open", 28., palette, true)
            .w_auto()
            .px(px(12.))
            .gap(px(6.))
            .child(icon("external", 14., palette.ink))
            .child(t("Open in New Tab"))
            .on_click(cx.listener(|browser, _, window, cx| browser.keep_link_preview(window, cx)));
        let close = crate::toolbar::round_button("link-preview-close", 28., palette, true)
            .child(icon("close", 14., palette.ink))
            .on_click(cx.listener(|browser, _, window, cx| {
                browser.close_link_preview(window, cx);
            }));
        div()
            .h(px(BAR))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(16.))
            .pr(px(8.))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when(!site.is_empty() && !preview.title.is_empty(), |line| {
                        line.child(
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(rgb(palette.muted))
                                .child(site),
                        )
                    }),
            )
            .child(open)
            .child(close)
    }
}
