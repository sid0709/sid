use browser_core::{NEW_TAB, TabId};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette, toolbar::round_button, window::BrowserWindow};

use super::{
    Popup,
    rows::{actionable, menu_row},
};

fn panel(title: &'static str, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div().flex().flex_col().gap(px(4.)).p(px(12.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                round_button("back-to-browser-menu", 26., palette, true)
                    .child(icon("back", 12., palette.muted))
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.toggle_popup(Popup::More, window, cx)
                    })),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title)),
    )
}

pub(in crate::chrome::popup) fn language_picker(
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    panel("Translate to", palette, cx)
        .child(
            div()
                .px(px(9.))
                .text_color(rgb(palette.muted))
                .child("Page text is sent to Google Translate."),
        )
        .children(
            browser_core::TRANSLATION_LANGUAGES
                .iter()
                .map(|&(code, label)| {
                    let code = match code {
                        "he" => "iw",
                        "jv" => "jw",
                        "fil" => "tl",
                        code => code,
                    };
                    actionable(
                        menu_row(
                            gpui::SharedString::from(format!("translation-language-{code}")),
                            "globe",
                            label,
                            palette,
                        ),
                        palette,
                    )
                    .on_click(
                        cx.listener(move |view, _, window, cx| {
                            view.translate_page(code, window, cx)
                        }),
                    )
                }),
        )
}

pub(in crate::chrome::popup) fn split_picker(
    browser: &BrowserWindow,
    current: TabId,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    panel("Open beside this tab", palette, cx)
        .child(
            actionable(
                menu_row("split-new-tab", "plus", "New Tab", palette),
                palette,
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                view.open_split(current, NEW_TAB.into(), window, cx)
            })),
        )
        .children(
            browser
                .tabs
                .visible()
                .filter(|tab| tab.id != current && !tab.pinned)
                .map(|tab| {
                    let id = tab.id;
                    actionable(
                        menu_row(
                            ("split-existing-tab", id.value()),
                            "split",
                            tab.label().to_owned(),
                            palette,
                        ),
                        palette,
                    )
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.tabs.pair(current, id);
                        view.activate(id, window, cx);
                    }))
                }),
        )
}

pub(in crate::chrome::popup) fn reading_list(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let active = browser.tabs.active().filter(|tab| {
        !browser.kind.is_private()
            && tab.address != NEW_TAB
            && browser_core::web_address(&tab.address).is_some()
    });
    panel("Reading List", palette, cx)
        .when_some(active, |panel, tab| {
            let id = tab.id;
            let saved = browser
                .profile
                .reading_list
                .iter()
                .any(|page| page.url == tab.address);
            panel.child(
                menu_row(
                    "reading-list-save",
                    "plus",
                    if saved {
                        "Page already saved"
                    } else {
                        "Add This Page"
                    },
                    palette,
                )
                .when(saved, |row| row.opacity(0.48))
                .when(!saved, |row| {
                    actionable(row, palette).on_click(cx.listener(move |view, _, window, cx| {
                        view.add_to_reading_list(id, window, cx);
                        view.toggle_popup(Popup::ReadingList, window, cx);
                    }))
                }),
            )
        })
        .when(browser.profile.reading_list.is_empty(), |panel| {
            panel.child(
                div()
                    .p(px(9.))
                    .text_color(rgb(palette.muted))
                    .child("No saved pages."),
            )
        })
        .children(
            browser
                .profile
                .reading_list
                .iter()
                .enumerate()
                .map(|(index, page)| {
                    let address = page.url.clone();
                    let removed = address.clone();
                    div()
                        .flex()
                        .items_center()
                        .child(
                            actionable(
                                menu_row(
                                    ("open-reading-item", index),
                                    "reading-list",
                                    if page.title.is_empty() {
                                        page.url.clone()
                                    } else {
                                        page.title.clone()
                                    },
                                    palette,
                                )
                                .flex_1()
                                .min_w_0(),
                                palette,
                            )
                            .on_click(cx.listener(
                                move |view, _, window, cx| {
                                    view.open_url(address.clone(), true, window, cx)
                                },
                            )),
                        )
                        .child(
                            round_button("remove-reading-item", 26., palette, true)
                                .id(("remove-reading-item", index))
                                .child(icon("close", 12., palette.muted))
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.profile.remove_from_reading_list(&removed);
                                    view.save_profile();
                                    cx.notify();
                                })),
                        )
                }),
        )
}
