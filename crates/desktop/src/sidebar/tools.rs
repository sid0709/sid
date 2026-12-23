//! The side panel's tools: the chat, recent history and the runs, as the row of tabs under the
//! header shows them, the one that is shown underlined. Bookmarks and the reading list have
//! their own places in Sid.

use browser_core::Link;
use design_tokens::{Tokens, agent, radius};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use super::Sidebar;
use crate::{chrome::KeepsPress, icons::icon, lively::Palette, locale::t, window::BrowserWindow};

/// What the side panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SideTool {
    #[default]
    Chat,
    History,
    Runs,
}

const TOOLS: [(SideTool, &str, &str); 3] = [
    (SideTool::Chat, "Chat", "tab-chat"),
    (SideTool::History, "History", "history"),
    (SideTool::Runs, "Runs", "tab-runs"),
];

/// Pages of history the panel lists.
const HISTORY: usize = 100;

impl Sidebar {
    pub(crate) fn is_runs_open(&self) -> bool {
        self.open && self.tool == SideTool::Runs
    }

    /// Brings `tool` in front.
    pub(super) fn show_tool(&mut self, tool: SideTool) {
        self.composer.cancel_voice();
        self.tool = tool;
    }

    pub(super) fn tools_row(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        let tokens = Tokens::of(palette.dark);
        // What waits on the person is counted on the chat's tab, in amber.
        let waiting = self.questions.len();
        div()
            .relative()
            .flex_none()
            .h(agent::TABS_HEIGHT)
            .flex()
            .gap(agent::TABS_GAP)
            .px(agent::TABS_PAD)
            // The line under the tools; the one that is shown has its own over it.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.))
                    .bg(tokens.hairline),
            )
            .children(
                TOOLS
                    .into_iter()
                    .enumerate()
                    .map(|(index, (tool, label, glyph))| {
                        let on = self.tool == tool;
                        let color = if on { tokens.ink } else { tokens.ink_tertiary };
                        div()
                            .id(("side-tool", index))
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(5.))
                            .px(px(6.))
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(if on {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(color)
                            .cursor_pointer()
                            .when(!on, |tab| {
                                tab.hover(move |style| style.text_color(tokens.ink))
                            })
                            .child(icon(
                                glyph,
                                14.,
                                if on { palette.ink } else { palette.subtle },
                            ))
                            .child(div().truncate().child(t(label)))
                            .when(tool == SideTool::Chat && waiting > 0, |tab| {
                                tab.child(
                                    div()
                                        .flex_none()
                                        .min_w(px(18.))
                                        .h(px(18.))
                                        .px(px(5.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .bg(tokens.waiting_dot)
                                        .text_color(tokens.card)
                                        .text_size(px(11.))
                                        .line_height(px(11.))
                                        .font_weight(FontWeight::BOLD)
                                        .child(waiting.to_string()),
                                )
                            })
                            .when(on, |tab| {
                                tab.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .bottom_0()
                                        .h(agent::TAB_UNDERLINE)
                                        .bg(tokens.ink),
                                )
                            })
                            .keeps_press()
                            .on_click(cx.listener(move |browser, _, _, cx| {
                                browser.sidebar.show_tool(tool);
                                cx.notify();
                            }))
                    }),
            )
    }

    pub(super) fn tool_list(
        &self,
        browser: &BrowserWindow,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let mut list = div().flex().flex_col().gap(px(2.));
        let hover = Tokens::of(palette.dark).hover_ghost;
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
                    .line_height(px(20.))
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
                            .text_size(px(12.))
                            .line_height(px(16.))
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
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(radius::ROW)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().truncate().child(title))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::NORMAL)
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
