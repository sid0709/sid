//! The side panel's tools beside the chat: bookmarks, the reading list and recent history, as
//! lists whose pages open in the current tab.

use browser_core::{Bookmark, Link};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use super::{Sidebar, view::text_button};
use crate::{lively::Palette, locale::t, window::BrowserWindow};

/// What the side panel shows.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SideTool {
    #[default]
    Chat,
    Bookmarks,
    ReadingList,
    History,
    Runs,
}

const TOOLS: [(SideTool, &str); 5] = [
    (SideTool::Chat, "Sid"),
    (SideTool::Bookmarks, "Bookmarks"),
    (SideTool::ReadingList, "Reading List"),
    (SideTool::History, "History"),
    (SideTool::Runs, "Runs"),
];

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
                        if tool != SideTool::Chat {
                            browser.sidebar.composer.cancel_voice();
                        }
                        browser.sidebar.tool = tool;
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
            SideTool::Bookmarks => bookmarks(&browser.profile.bookmarks),
            SideTool::ReadingList => browser
                .profile
                .reading_list
                .iter()
                .map(|page| (None, page.clone()))
                .collect(),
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

/// Bookmarks in order, each page with the folder it is in, folders inside folders named in
/// full ("Work › Projects").
fn bookmarks(bookmarks: &[Bookmark]) -> Vec<(Option<String>, Link)> {
    let mut pages: Vec<(Option<String>, Link)> = bookmarks
        .iter()
        .filter_map(|bookmark| match bookmark {
            Bookmark::Page(page) => Some((None, page.clone())),
            Bookmark::Folder { .. } => None,
        })
        .collect();
    for (path, name) in browser_core::bookmark_tree::folder_paths(bookmarks) {
        if let Some(Bookmark::Folder { pages: inside, .. }) =
            browser_core::bookmark_tree::folder(bookmarks, &path)
        {
            pages.extend(inside.iter().map(|page| (Some(name.clone()), page.clone())));
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_list_with_their_folders() {
        let saved = vec![
            Bookmark::Page(Link::new("A", "https://a.example/")),
            Bookmark::Folder {
                title: "Work".into(),
                pages: vec![Link::new("B", "https://b.example/")],
                folders: vec![Bookmark::Folder {
                    title: "Projects".into(),
                    pages: vec![Link::new("C", "https://c.example/")],
                    folders: Vec::new(),
                }],
            },
        ];
        let listed: Vec<_> = bookmarks(&saved)
            .into_iter()
            .map(|(folder, page)| (folder, page.title))
            .collect();
        assert_eq!(
            listed,
            [
                (None, "A".to_owned()),
                (Some("Work".to_owned()), "B".to_owned()),
                (Some("Work › Projects".to_owned()), "C".to_owned())
            ]
        );
    }
}
