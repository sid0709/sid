//! Settings > Accessibility > Keyboard shortcuts in GPUI: each command's keys as keycaps with a
//! Change button, Reset all behind a question, and the recorder's sheet
//! (`window/shortcut_recorder.rs`). Its rows, words and changes are the page's
//! (`pages/settings/shortcuts.rs`).

use design_tokens::{Tokens, radius, text};
use gpui::{AnyElement, ClickEvent, Context, Div, div, prelude::*, px};

use super::{
    Look,
    forms::{primary_button, sheet},
    parts::{button, card, group as titled, row},
    wire::{button_row, confirm_sheet, open_sheet},
};
use crate::{
    locale::{phrase, t},
    pages::settings_shared::{canonical, chord_parts, chord_text},
    window::{BrowserWindow, Heard, ShortcutRecorder},
};

/// The question before every shortcut goes back to its default.
pub(super) const RESET: &str = "shortcuts-reset";

/// The keys of a chord as keycaps, one a key: small in a row, large in the recorder.
fn keycaps(tk: Tokens, keys: &str, large: bool) -> Div {
    let (size, gap, text_size) = if large {
        (px(44.), px(8.), px(20.))
    } else {
        (px(24.), px(4.), px(12.))
    };
    div()
        .flex()
        .items_center()
        .gap(gap)
        .children(chord_parts(keys).into_iter().map(|part| {
            div()
                .min_w(size)
                .h(size)
                .px(if large { px(12.) } else { px(6.) })
                .flex()
                .items_center()
                .justify_center()
                .rounded(if large { radius::ROW } else { px(6.) })
                .bg(tk.card)
                .border_1()
                .border_color(tk.hairline_control)
                .text_size(text_size)
                .font_weight(text::SEMIBOLD)
                .child(part)
        }))
}

/// The group of the commands' keys.
pub(super) fn group(look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let chosen = crate::shortcuts::current();
    let mac = cfg!(target_os = "macos");
    let mut rows: Vec<AnyElement> = browser_core::REMAPPABLE
        .iter()
        .enumerate()
        .map(|(index, command)| {
            let default = canonical(&command.default_keys(mac));
            let own = chosen.get(command.name);
            // Keys written before in another order read as the same chord.
            let now = own.map_or_else(|| default.clone(), |keys| canonical(keys));
            let detail = own.map(|_| phrase("Changed from {}", &[&chord_text(&default)]).into());
            let change = {
                let (name, label) = (command.name, command.label);
                let (now, default) = (now.clone(), default.clone());
                cx.listener(move |view, _: &ClickEvent, window, cx| {
                    let keys = (now.clone(), default.clone());
                    view.open_shortcut_recorder((name, label), keys, window, cx);
                })
            };
            let controls = vec![
                keycaps(tk, &now, false).into_any_element(),
                button(tk, medium, ("shortcut-change", index), t("Change…"), change)
                    .into_any_element(),
            ];
            row(tk, medium, t(command.label), detail, controls)
        })
        .collect();
    rows.push(button_row(
        look,
        "shortcuts-reset",
        ("Reset all shortcuts", None),
        "Reset",
        open_sheet(cx, RESET),
    ));
    titled(
        tk,
        t("Keyboard shortcuts"),
        t("Press Change, then the keys you want. A new shortcut works at once, in pages too."),
        card(tk, rows),
    )
    .into_any_element()
}

/// The question before every shortcut goes back to its default.
pub(super) fn reset_sheet(look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    confirm_sheet(
        look,
        cx,
        ("shortcuts-reset", "confirm"),
        ("Reset", "Reset every keyboard shortcut?"),
    )
}

/// The recorder's sheet: the keys heard, what is said of them, the command's default, and Use
/// default, Cancel and Save.
pub(super) fn recorder_sheet(
    look: &Look,
    cx: &Context<BrowserWindow>,
    recorder: &ShortcutRecorder,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let listening = recorder.heard == Heard::Listening;
    let refused = matches!(
        recorder.heard,
        Heard::Unknown | Heard::Need | Heard::Taken(_)
    );
    let shown = recorder.keys.as_deref().unwrap_or(&recorder.current);
    let stage = div()
        .min_h(px(108.))
        .p(px(18.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .rounded(radius::CARD)
        .bg(tk.fill_chip)
        .border_1()
        .border_color(if refused {
            tk.error
        } else if matches!(recorder.heard, Heard::Ready | Heard::Default) {
            tk.ink
        } else {
            tk.hairline_control
        })
        .child(keycaps(tk, shown, true).when(listening, |caps| caps.opacity(0.45)))
        .when(listening, |stage| {
            stage.child(
                div()
                    .text_size(text::CAPTION.size)
                    .text_color(tk.ink_secondary)
                    .child(t("Listening for keys…")),
            )
        });
    let said = match recorder.heard {
        Heard::Listening => String::new(),
        Heard::Unknown => t("Sid cannot use this key.").to_owned(),
        Heard::Need => {
            t("Hold Command, Control or Option with a key, or use a function key.").to_owned()
        }
        Heard::Current => t("This is the shortcut now.").to_owned(),
        Heard::Taken(owner) => phrase("Already used by {}.", &[&t(owner)]),
        Heard::Default => t("This is the default.").to_owned(),
        Heard::Ready => t("Press Save to use these keys.").to_owned(),
    };
    let status = div()
        .min_h(px(19.))
        .flex()
        .justify_center()
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .font_weight(text::SEMIBOLD)
        .text_color(if refused {
            tk.error
        } else if recorder.heard == Heard::Current {
            tk.ink_secondary
        } else {
            tk.ink
        })
        .child(said);
    let default = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .text_size(text::CAPTION.size)
        .text_color(tk.ink_secondary)
        .child(t("Default shortcut"))
        .child(keycaps(tk, &recorder.default, false));
    let footnote = div()
        .flex()
        .justify_center()
        .text_size(text::CAPTION.size)
        .text_color(tk.ink_tertiary)
        .child(t("Keys the system keeps for itself never reach Sid."));
    let mut actions = Vec::new();
    if recorder.current != recorder.default {
        let reset = cx.listener(|view, _: &ClickEvent, window, cx| {
            view.save_shortcut(String::new(), window, cx);
        });
        actions.push(
            button(tk, medium, "shortcut-use-default", t("Use default"), reset).into_any_element(),
        );
    }
    let cancel = cx.listener(|view, _: &ClickEvent, _, cx| view.close_shortcut_recorder(cx));
    actions.push(button(tk, medium, "shortcut-cancel", t("Cancel"), cancel).into_any_element());
    let save = match recorder.save.clone() {
        Some(keys) => {
            let press = cx.listener(move |view, _: &ClickEvent, window, cx| {
                view.save_shortcut(keys.clone(), window, cx);
            });
            primary_button(tk, medium, "shortcut-save", t("Save"), press).into_any_element()
        }
        // Save waits for keys that may be saved.
        None => primary_button(tk, medium, "shortcut-save", t("Save"), |_, _, _| {})
            .opacity(0.45)
            .cursor_default()
            .into_any_element(),
    };
    actions.push(save);
    let title = phrase("Shortcut for {}", &[&t(recorder.label)]);
    sheet(
        tk,
        (
            title.into(),
            Some(t("Press the keys you want. Sid holds them here, so they do nothing else while this is open.").into()),
        ),
        vec![
            stage.into_any_element(),
            status.into_any_element(),
            default.into_any_element(),
            footnote.into_any_element(),
        ],
        actions,
    )
    .into_any_element()
}
