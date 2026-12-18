//! What the parts of Settings in GPUI do in a window, and the rows the sections are made of. A
//! press is one of the window's: a change as the page's form sends it, another page of Settings, or
//! a menu opened or closed.

use gpui::{AnyElement, ClickEvent, Context, Div, MouseDownEvent, SharedString, prelude::*};

use super::{
    Look,
    choices::{Choice, Open, chips, menu},
    parts::{Press, button, row, switch},
};
use crate::{locale::t, window::BrowserWindow};

/// The label of a row, in English (the row says it in the language of Sid's screens), and what
/// is said under it, as it is shown.
pub(super) type Words = (&'static str, Option<SharedString>);

/// A change of `key` to `value`, as the page's form sends it.
pub(super) fn set(
    cx: &Context<BrowserWindow>,
    key: &'static str,
    value: impl Into<SharedString>,
) -> Press {
    let value: SharedString = value.into();
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.change_setting(key, &value, window, cx);
    }))
}

/// A change of `key` with these fields, as the page's form with them sends it.
pub(super) fn send(
    cx: &Context<BrowserWindow>,
    key: &'static str,
    fields: Vec<(&'static str, SharedString)>,
) -> Press {
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        let fields: Vec<(&str, &str)> = fields
            .iter()
            .map(|(name, value)| (*name, value.as_ref()))
            .collect();
        view.change_setting_form(key, &fields, window, cx);
    }))
}

/// Another page of Settings, as the page's links lead there.
pub(super) fn go(cx: &Context<BrowserWindow>, address: &'static str) -> Press {
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.open_settings_section(address, window, cx);
    }))
}

/// What a switch sends: the other of what it is.
pub(super) fn turned(on: bool) -> &'static str {
    if on { "off" } else { "on" }
}

/// A row with a switch that sends `key`.
pub(super) fn switch_row(
    look: &Look,
    cx: &Context<BrowserWindow>,
    key: &'static str,
    (label, detail): Words,
    on: bool,
) -> AnyElement {
    let control = switch(look.tk, key, on, set(cx, key, turned(on)));
    row(
        look.tk,
        look.medium,
        t(label),
        detail,
        vec![control.into_any_element()],
    )
}

/// A row with a pill button.
pub(super) fn button_row(
    look: &Look,
    id: &'static str,
    (label, detail): Words,
    name: &'static str,
    press: Press,
) -> AnyElement {
    let control = button(look.tk, look.medium, id, t(name), press);
    row(
        look.tk,
        look.medium,
        t(label),
        detail,
        vec![control.into_any_element()],
    )
}

/// A row with chips for its choices (value, name): pressing one sends `key` with its value.
pub(super) fn chips_row(
    look: &Look,
    cx: &Context<BrowserWindow>,
    key: &'static str,
    (label, detail): Words,
    options: &[(&'static str, &'static str)],
    chosen: &str,
    disabled: bool,
) -> AnyElement {
    let choices = options
        .iter()
        .map(|&(value, name)| Choice {
            label: t(name).into(),
            chosen: value == chosen,
            press: set(cx, key, value),
        })
        .collect();
    let control = chips(look.tk, look.medium, key.into(), choices, disabled);
    row(
        look.tk,
        look.medium,
        t(label),
        detail,
        vec![control.into_any_element()],
    )
}

/// A menu of choices (value, name), `id` naming it among the menus that can be open: picking one
/// sends `key` with `fields` and its value.
pub(super) fn menu_for(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (id, key): (SharedString, &'static str),
    fields: Vec<(&'static str, SharedString)>,
    options: &[(&'static str, SharedString)],
    chosen: &str,
) -> Div {
    let open = (look.open_menu.as_ref() == Some(&id)).then(|| Open {
        window: look.window,
        close: Box::new(cx.listener(|view, _: &MouseDownEvent, _, cx| {
            view.close_settings_menu(cx);
        })),
    });
    let toggle: Press = {
        let id = id.clone();
        Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.toggle_settings_menu(id.clone(), cx);
        }))
    };
    let choices = options
        .iter()
        .map(|(value, name)| {
            let mut sent = fields.clone();
            sent.push(("value", (*value).into()));
            Choice {
                label: name.clone(),
                chosen: *value == chosen,
                press: send(cx, key, sent),
            }
        })
        .collect();
    menu(look.tk, look.medium, id, choices, open, toggle)
}
