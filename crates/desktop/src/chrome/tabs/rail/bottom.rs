//! The foot of the expanded sidebar, as the canvas draws it: the agent's button, the card of what
//! plays, and the row with the history, the bookmarks and the spaces.

use design_tokens::{Fills, Tokens, rail, shadow};

use super::*;
use crate::{
    app::media::MediaCommand,
    chrome::{space_glyph, space_ink},
    hint::hint,
    sidebar::Pulse,
};

/// The agent's button: its mark, what it is for and, as it works, what it does. A press opens the
/// agent's panel, or sends what is typed in the address to the agent.
pub(super) fn agent(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<Stateful<Div>> {
    if !(browser.uses_ai() && browser.profile.preferences.toolbar.agent) {
        return None;
    }
    let (tokens, fills) = (Tokens::of(palette.dark), Fills::of(palette.dark));
    let open = browser.sidebar.open;
    let (name, line) = match browser.sidebar.pulse() {
        Pulse::Idle => (
            t("Ask the agent").to_owned(),
            t("About this tab, or a task with steps").to_owned(),
        ),
        Pulse::Working => (
            t("Working").to_owned(),
            browser
                .sidebar
                .pulse_detail()
                .unwrap_or_else(|| t("Asks before changing your things").to_owned()),
        ),
        Pulse::NeedsYou => (
            t("Needs you").to_owned(),
            t("Waiting for your answer").to_owned(),
        ),
    };
    Some(
        div()
            .id("agent-card")
            .h(rail::CARD_HEIGHT)
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(10.))
            .pr(px(12.))
            .rounded(rail::CARD_RADIUS)
            .when(open, |card| {
                card.bg(tokens.card).shadow(shadow(tokens.row_edge))
            })
            .when(!open, |card| {
                card.bg(fills.tab_wash)
                    .hover(move |style| style.bg(fills.tile_hover))
            })
            .cursor_pointer()
            .child(design_ui::agent_mark(px(24.), 0.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(rgb(palette.muted))
                            .child(line),
                    ),
            )
            .when(browser.popup.is_none(), |card| {
                card.tooltip(hint(
                    t(if open {
                        "Hide the agent"
                    } else {
                        "Open the agent"
                    }),
                    browser.viewport.overlay_cell(),
                    palette.dark,
                ))
            })
            .on_click(cx.listener(|view, _, window, cx| view.ask_from_toolbar(window, cx))),
    )
}

/// What plays, when a page has media: the one that sounds now, else the first that is paused. The
/// button plays or pauses it, and the rest of the card goes to its tab.
pub(super) fn playing(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<Div> {
    let fills = Fills::of(palette.dark);
    let mut found = None;
    for tab in browser.tabs.iter() {
        let Some((sounding, title)) = browser.media_tabs.get(&tab.id) else {
            continue;
        };
        if *sounding {
            found = Some((tab, true, title));
            break;
        }
        found.get_or_insert((tab, false, title));
    }
    let (tab, sounding, title) = found?;
    let id = tab.id;
    let name = SharedString::from(if title.is_empty() {
        tab.label().to_owned()
    } else {
        title.clone()
    });
    let host = url::Url::parse(&tab.address)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_default();
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .p(px(6.))
            .rounded(rail::CARD_RADIUS)
            .bg(fills.tab_wash)
            .child(
                div()
                    .id("playing-tab")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_none()
                            .size(px(36.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(fills.ghost)
                            .child(tab_icon(tab, browser, 20., palette.muted, palette, false)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(rgb(palette.muted))
                                    .child(SharedString::from(host)),
                            ),
                    )
                    .on_click(
                        cx.listener(move |view, _, window, cx| view.activate(id, window, cx)),
                    ),
            )
            .child(
                round_button("media-toggle", 32., palette, true)
                    .rounded_full()
                    .child(icon(
                        if sounding {
                            "media-pause"
                        } else {
                            "media-play"
                        },
                        16.,
                        palette.ink,
                    ))
                    .when(browser.popup.is_none(), |button| {
                        button.tooltip(hint(
                            t(if sounding { "Pause" } else { "Play" }),
                            browser.viewport.overlay_cell(),
                            palette.dark,
                        ))
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        let command = if sounding {
                            MediaCommand::Pause
                        } else {
                            MediaCommand::Play
                        };
                        view.engine.run_page_script(id, command.script());
                        cx.notify();
                    })),
            ),
    )
}

/// A button of the foot: 32 px, with its corners a little rounder than a third of it.
fn foot_button(
    id: &'static str,
    glyph: &'static str,
    size: f32,
    help: &'static str,
    browser: &BrowserWindow,
    palette: Palette,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id(id)
        .flex_none()
        .size(rail::FOOT_BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(rail::FOOT_RADIUS)
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(icon(glyph, size, palette.icon))
        .when(browser.popup.is_none(), |button| {
            button.tooltip(hint(t(help), browser.viewport.overlay_cell(), palette.dark))
        })
}

/// The row at the foot: the history and the bookmarks at its start, the spaces in its middle, and
/// the button that makes another space at its end.
pub(super) fn foot(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let (tokens, fills) = (Tokens::of(palette.dark), Fills::of(palette.dark));
    let workspace = browser.tabs.workspace();
    div()
        .h(rail::FOOT_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(2.))
        .child(
            foot_button(
                "history-footer",
                "history",
                18.,
                "History",
                browser,
                palette,
            )
            .on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::History, window, cx)),
            ),
        )
        .child(
            foot_button(
                "bookmark-footer",
                "bookmark",
                17.,
                "Bookmarks",
                browser,
                palette,
            )
            .on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Bookmarks, window, cx)),
            ),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("workspace-footer")
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(2.))
                .overflow_x_scroll()
                .children(browser.workspace_names().enumerate().map(|(index, name)| {
                    let ink = space_ink(index, palette.dark);
                    let front = index == workspace;
                    let glyph = match space_glyph(index) {
                        Some(glyph) => icon(glyph, 16., if front { ink } else { palette.icon })
                            .into_any_element(),
                        None => div()
                            .size(px(11.))
                            .rounded_full()
                            .bg(rgb(ink))
                            .into_any_element(),
                    };
                    let name = SharedString::from(name.to_owned());
                    div()
                        .id(("workspace-footer-button", index))
                        .flex_none()
                        .size(rail::FOOT_BUTTON)
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(rail::FOOT_RADIUS)
                        .cursor_pointer()
                        .when(front, |button| {
                            button.bg(tokens.card).shadow(shadow(tokens.row_edge))
                        })
                        .when(!front, |button| {
                            button.hover(move |style| style.bg(fills.ghost))
                        })
                        .drag_over::<DraggedTab>(move |style, _, _, _| {
                            style.border_1().border_color(rgb(ink))
                        })
                        .child(glyph)
                        .when(browser.popup.is_none(), |button| {
                            button.tooltip(hint(
                                name.clone(),
                                browser.viewport.overlay_cell(),
                                palette.dark,
                            ))
                        })
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.switch_workspace(index, window, cx)
                        }))
                        .on_drop(cx.listener(move |view, dragged: &DraggedTab, window, cx| {
                            // The tabs dragged are this one, or the picked ones when it is one of them.
                            view.tab_drop_taken();
                            let mut moved = false;
                            for id in view.tabs.targets(dragged.0) {
                                moved |= view.tabs.move_to_workspace(id, index);
                            }
                            if moved {
                                view.selection_changed(window, cx);
                            }
                        }))
                })),
        )
        .child(div().flex_1())
        .child(
            foot_button("add-workspace", "plus", 17., "New space", browser, palette)
                .child(browser.popup_openers.mark(Popup::AddWorkspace))
                .on_click(cx.listener(|view, _, window, cx| {
                    view.begin_input(Popup::AddWorkspace, "", window, cx)
                })),
        )
}
