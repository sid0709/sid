use browser_core::{NEW_TAB, TabId};
use engine_cef::Viewport;
use gpui::{Context, Div, canvas, div, prelude::*, px, rgb};

use crate::{lively::Palette, window::BrowserWindow};

use super::ViewportState;

impl ViewportState {
    pub(crate) fn bounds_for(&self, id: TabId) -> Option<Viewport> {
        let panes = self.split_bounds.get();
        if panes[0].0.is_none() && panes[1].0.is_none() {
            return self.bounds();
        }
        panes
            .into_iter()
            .find_map(|(tab, bounds)| (tab == Some(id)).then_some(bounds).flatten())
    }

    pub(super) fn render_split(
        &self,
        browser: &BrowserWindow,
        left: TabId,
        right: TabId,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let active = browser.tabs.active().map(|tab| tab.id);
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(5.))
            .track_focus(&browser.page_focus)
            .children(
                [left, right]
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, id)| {
                        let tab = browser.tabs.iter().find(|tab| tab.id == id)?;
                        let selected = active == Some(id);
                        let layout = self.split_bounds.clone();
                        #[cfg(target_os = "linux")]
                        let frames = if index == 0 {
                            self.frames.clone()
                        } else {
                            self.split_frames.clone()
                        };
                        let surface = canvas(
                            move |bounds, window, _| {
                                let mut panes = layout.get();
                                panes[index] = (
                                    Some(id),
                                    Some(Viewport {
                                        x: bounds.origin.x.to_f64().round() as i32,
                                        y: bounds.origin.y.to_f64().round() as i32,
                                        width: bounds.size.width.to_f64().round().max(1.) as i32,
                                        height: bounds.size.height.to_f64().round().max(1.) as i32,
                                        scale: window.scale_factor(),
                                    }),
                                );
                                layout.set(panes);
                            },
                            move |_bounds, _, _window, _| {
                                #[cfg(target_os = "linux")]
                                frames.paint(_bounds, _window);
                            },
                        )
                        .absolute()
                        .size_full();
                        let pane = div()
                            .flex_1()
                            .min_w_0()
                            .relative()
                            .overflow_hidden()
                            .rounded(px(14.))
                            .border_1()
                            .border_color(rgb(if selected {
                                palette.accent.unwrap_or(crate::lively::ACCENT)
                            } else {
                                palette.line
                            }))
                            .bg(rgb(palette.plate))
                            .child(surface);
                        if let Some(reason) = tab.renderer_exit {
                            Some(
                                pane.child(super::renderer_exit_page(id, reason, palette, cx))
                                    .into_any_element(),
                            )
                        } else if tab.address == NEW_TAB {
                            Some(
                                pane.items_center()
                                    .justify_center()
                                    .flex()
                                    .child(
                                        div()
                                            .id(("split-address", id.value()))
                                            .cursor_pointer()
                                            .child(crate::locale::t("Enter an address"))
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                view.activate(id, window, cx);
                                                view.focus_address(window, cx);
                                            })),
                                    )
                                    .into_any_element(),
                            )
                        } else {
                            #[cfg(target_os = "linux")]
                            let pane = self.bind_input(pane, Some(id), cx);
                            Some(pane.into_any_element())
                        }
                    }),
            )
    }
}
