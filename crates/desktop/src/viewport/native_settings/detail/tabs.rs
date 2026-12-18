//! Open tabs: the tabs of this window, narrowed by what is typed, each leading to its page. Its
//! rows and words are the page's (`pages/settings/library.rs`, `tabs`).

use gpui::{AnyElement, Context, prelude::*};

use super::super::{
    Look,
    library::{filter, found, limit, show_more},
    parts::{card, link_row, row},
    wire::go,
};
use crate::{locale::t, pages::PageSnapshot, window::BrowserWindow};

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.tabs.is_empty() {
        return vec![
            card(
                tk,
                vec![row(tk, medium, t("No tabs are open"), None, Vec::new())],
            )
            .into_any_element(),
        ];
    }
    let (search, words) = filter(look, cx, "tabs", t("Search open tabs"));
    let limit = limit(look, "tabs");
    let mut links = Vec::new();
    let mut more = false;
    for (index, (title, address)) in snap.tabs.iter().enumerate() {
        let Some(address) = browser_core::navigation_address(address) else {
            continue;
        };
        let title = if title.is_empty() {
            address.clone()
        } else {
            title.clone()
        };
        if !found(&words, &title, &address) {
            continue;
        }
        if links.len() == limit {
            more = true;
            break;
        }
        links.push(link_row(
            tk,
            medium,
            ("tab", index),
            (title.into(), Some(address.clone().into())),
            None,
            go(cx, address),
        ));
    }
    let mut cards = vec![search];
    if links.is_empty() {
        cards.push(
            card(
                tk,
                vec![row(tk, medium, t("No matching pages."), None, Vec::new())],
            )
            .into_any_element(),
        );
    } else {
        cards.push(card(tk, links).into_any_element());
    }
    if more {
        cards.push(show_more(look, cx, "tabs"));
    }
    cards
}
