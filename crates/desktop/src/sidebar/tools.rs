//! The side panel's tools beside the chat: recent history and the runs, shown in place of the
//! chat while one is chosen and the chat again when it is chosen once more. The chat has no
//! tab of its own, and bookmarks and the reading list have their own places in Sid.

use browser_core::Link;
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use super::{Sidebar, view::text_button};
use crate::{lively::Palette, locale::t, window::BrowserWindow};

/// What the side panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SideTool {
    #[default]
    Chat,
    History,
    Runs,
}

const TOOLS: [(SideTool, &str); 2] = [(SideTool::History, "History"), (SideTool::Runs, "Runs")];

/// Pages of history the panel lists.
const HISTORY: usize = 100;

impl Sidebar {
    pub(crate) fn is_runs_open(&self) -> bool {
        self.open && self.tool == SideTool::Runs
    }

    pub(super) fn tools_row(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap(px(4.))
            .px(px(12.))
            .pb(px(6.))
            .text_size(px(12.))
            .children(TOOLS.into_iter().map(|(tool, label)| {
                let chosen = self.tool == tool;
                text_button(format!("side-tool-{label}"), t(label).into(), palette)
                    .when(chosen, |button| {
                        button
                            .bg(rgb(palette.wash))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .on_click(cx.listener(move |browser, _, _, cx| {
                        browser.sidebar.composer.cancel_voice();
                        browser.sidebar.tool = next_tool(browser.sidebar.tool, tool);
                        cx.notify();
                    }))
            }))
            // The room after the tools takes the window by a press, as the panel's header does.
            .child(crate::chrome::drag_handle().flex_1())
    }

    pub(super) fn tool_list(
        &self,
        browser: &BrowserWindow,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let mut list = div().flex().flex_col().gap(px(2.));
        let pages: Vec<(Option<String>, Link)> = match self.tool {
            SideTool::Runs => return browser.render_runs(palette, cx),
            SideTool::Chat => Vec::new(),
            SideTool::History => browser
                .profile
                .history
                .iter()
                .rev()
                .take(HISTORY)
                .map(|page| (None, page.clone()))
                .collect(),
        };
        if pages.is_empty() {
            return list.child(
                div()
                    .py(px(12.))
                    .text_size(px(13.))
                    .text_color(rgb(palette.muted))
                    .child(t("Nothing here yet.")),
            );
        }
        let mut folder: Option<String> = None;
        for (index, (inside, page)) in pages.into_iter().enumerate() {
            if inside != folder {
                if let Some(title) = &inside {
                    list = list.child(
                        div()
                            .pt(px(8.))
                            .pb(px(2.))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.muted))
                            .child(title.clone()),
                    );
                }
                folder = inside;
            }
            let address = page.url.clone();
            let title = if page.title.trim().is_empty() {
                page.url.clone()
            } else {
                page.title.clone()
            };
            list = list.child(
                div()
                    .id(("side-page", index))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(palette.wash)))
                    .text_size(px(13.))
                    .child(div().truncate().child(title))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(rgb(palette.muted))
                            .child(page.url.clone()),
                    )
                    .on_click(cx.listener(move |browser, _, window, cx| {
                        browser.open_url(address.clone(), false, window, cx)
                    })),
            );
        }
        list
    }
}

/// What the panel shows after `chosen` is pressed: that tool, or the chat when it is the one on
/// show already.
fn next_tool(current: SideTool, chosen: SideTool) -> SideTool {
    if current == chosen {
        SideTool::Chat
    } else {
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_pressed_twice_gives_the_panel_back_to_the_chat() {
        assert_eq!(next_tool(SideTool::Chat, SideTool::Runs), SideTool::Runs);
        assert_eq!(
            next_tool(SideTool::Runs, SideTool::History),
            SideTool::History
        );
        assert_eq!(
            next_tool(SideTool::History, SideTool::History),
            SideTool::Chat
        );
    }
}
