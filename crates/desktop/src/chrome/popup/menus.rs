use browser_core::{NEW_TAB, TabId};
use gpui::{Context, Div, div, prelude::*};

use crate::{
    chrome::{accent, workspace_style},
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

use super::{Popup, body, detail, row, scroll};

pub(super) fn close_related(
    browser: &mut BrowserWindow,
    id: TabId,
    to_right: bool,
    window: &mut gpui::Window,
    cx: &mut Context<BrowserWindow>,
) {
    let tabs = browser.tabs.related_to_close(id, to_right);
    browser.activate(id, window, cx);
    for tab in tabs {
        browser.close(tab, window, cx);
    }
}

pub(super) fn workspaces(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body("Workspaces", palette)
        .child(
            scroll("workspace-list").children(browser.workspace_names().enumerate().map(
                |(index, label)| {
                    let (glyph, _) = workspace_style(index);
                    row(("workspace", index), glyph, label.to_owned(), palette)
                        .child(div().flex_1())
                        .when(index == browser.tabs.workspace(), |row| {
                            row.child(icon("check", 14., accent(palette)))
                        })
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.switch_workspace(index, window, cx)
                        }))
                },
            )),
        )
        .child(
            row("create-workspace", "plus", "New Workspace…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddWorkspace, "", window, cx),
            )),
        )
}

pub(super) fn site(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let Some(tab) = browser.tabs.active() else {
        return body("Site Information", palette);
    };
    if tab.address == NEW_TAB {
        return body("Sid Start Page", palette).child(detail("Built into Sid", palette));
    }
    let security = if tab.address.starts_with("sid://") {
        "Built into Sid"
    } else if tab.address.starts_with("https://") {
        "HTTPS"
    } else {
        "HTTP"
    };
    let host = url::Url::parse(&tab.address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    body(host.unwrap_or_else(|| "Site Information".into()), palette)
        .child(detail(security, palette))
        .child(
            row("site-copy-address", "link", "Copy Address", palette).on_click(cx.listener(
                |view, _, window, cx| {
                    view.copy_address(cx);
                    view.close_popup(window, cx);
                },
            )),
        )
}
