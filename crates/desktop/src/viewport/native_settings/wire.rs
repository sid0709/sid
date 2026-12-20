//! What the parts of Settings in GPUI do in a window, and the rows the sections are made of. A
//! press is one of the window's: a change as the page's form sends it, another page of Settings, or
//! a menu opened or closed.

use gpui::{
    AnyElement, ClickEvent, Context, Focusable as _, MouseDownEvent, Pixels, SharedString,
    prelude::*,
};

use super::{
    Look,
    choices::{Choice, PressDown, chips, menu},
    forms::{field, primary_button, sheet},
    parts::{Press, button, row, switch},
};
use crate::{
    locale::t,
    window::{BrowserWindow, SettingsForm},
};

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
pub(super) fn go(cx: &Context<BrowserWindow>, address: impl Into<SharedString>) -> Press {
    let address: SharedString = address.into();
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.open_settings_section(&address, window, cx);
    }))
}

/// A page of the web in a tab of its own, as the page's links with a target of their own lead
/// there.
pub(super) fn open_tab(cx: &Context<BrowserWindow>, address: impl Into<SharedString>) -> Press {
    let address: SharedString = address.into();
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.open_url(address.to_string(), true, window, cx);
    }))
}

/// A menu whose choice is only picked in the window, for `name` of the form `form`, until the
/// form is sent with it; `id` names it among the menus that can be open.
pub(super) fn pick_menu(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (form, name, id): (SharedString, &'static str, SharedString),
    options: &[(&'static str, &'static str)],
    chosen: &str,
) -> design_ui::Menu {
    let options: Vec<(SharedString, SharedString)> = options
        .iter()
        .map(|&(value, label)| (value.into(), t(label).into()))
        .collect();
    pick_menu_of(look, cx, (form, name, id), &options, chosen)
}

/// The same, over choices that are not words of Sid's own, such as the tools of a server: each
/// value with what it is called.
pub(super) fn pick_menu_of(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (form, name, id): (SharedString, &'static str, SharedString),
    options: &[(SharedString, SharedString)],
    chosen: &str,
) -> design_ui::Menu {
    let choices = options
        .iter()
        .map(|(value, label)| {
            let (form, value) = (form.clone(), value.clone());
            Choice {
                label: label.clone(),
                chosen: value.as_ref() == chosen,
                press: Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
                    view.pick_settings_value(form.clone(), name, value.clone(), cx);
                })),
            }
        })
        .collect();
    let close = (look.browser.settings_menu.as_ref() == Some(&id)).then(|| -> PressDown {
        Box::new(cx.listener(|view, _: &MouseDownEvent, _, cx| {
            view.close_settings_menu(cx);
        }))
    });
    let toggle: Press = {
        let id = id.clone();
        Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.toggle_settings_menu(id.clone(), cx);
        }))
    };
    menu(look.tk, look.medium, id, choices, close, toggle)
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
pub(super) fn menu_for<V: AsRef<str>>(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (id, key): (SharedString, &'static str),
    fields: Vec<(&'static str, SharedString)>,
    options: &[(V, SharedString)],
    chosen: &str,
) -> design_ui::Menu {
    let close = (look.browser.settings_menu.as_ref() == Some(&id)).then(|| -> PressDown {
        Box::new(cx.listener(|view, _: &MouseDownEvent, _, cx| {
            view.close_settings_menu(cx);
        }))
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
            let value = value.as_ref();
            let mut sent = fields.clone();
            sent.push(("value", SharedString::from(value.to_owned())));
            Choice {
                label: name.clone(),
                chosen: value == chosen,
                press: send(cx, key, sent),
            }
        })
        .collect();
    menu(look.tk, look.medium, id, choices, close, toggle)
}

/// A field of `form`: its name, what it shows while it is empty (words already said in the
/// language of Sid's screens), and its width. It shows what it holds until it is pressed, and is
/// then a field to type in.
pub(super) type FieldOf = (&'static str, &'static str, Pixels);

/// The field `name` of `form`, as `FieldOf` describes it.
pub(super) fn form_field(
    look: &Look,
    cx: &Context<BrowserWindow>,
    form: &SettingsForm,
    (name, placeholder, width): FieldOf,
) -> AnyElement {
    let held = form
        .fields
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let typing = look
        .browser
        .settings_fields
        .field(&form.id, name)
        .map(|editor| {
            let focused = editor.read(cx).focus_handle(cx).is_focused(look.window);
            (editor.clone().into_any_element(), focused)
        });
    let press = {
        let form = form.clone();
        cx.listener(move |view, _: &ClickEvent, window, cx| {
            view.edit_settings_field(form.clone(), name, placeholder, window, cx);
        })
    };
    let id = SharedString::from(format!("{}-{name}", form.id));
    field(look.tk, id, (held, placeholder), width, typing, press).into_any_element()
}

/// What sends `form` as the page's form is sent.
pub(super) fn send_form(cx: &Context<BrowserWindow>, form: &SettingsForm) -> Press {
    let form = form.clone();
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.send_settings_form(&form, window, cx);
    }))
}

/// A row with a form in it: its fields, then the button `name` that sends it.
pub(super) fn form_row(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (label, detail): Words,
    form: &SettingsForm,
    fields: &[FieldOf],
    name: &'static str,
) -> AnyElement {
    let mut controls: Vec<AnyElement> = fields
        .iter()
        .map(|field| form_field(look, cx, form, *field))
        .collect();
    let id = SharedString::from(format!("{}-send", form.id));
    controls
        .push(button(look.tk, look.medium, id, t(name), send_form(cx, form)).into_any_element());
    row(look.tk, look.medium, t(label), detail, controls)
}

/// What opens the sheet `id` over the section.
pub(super) fn open_sheet(cx: &Context<BrowserWindow>, id: impl Into<SharedString>) -> Press {
    let id: SharedString = id.into();
    Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| {
        view.open_settings_sheet(id.clone(), cx);
    }))
}

/// What closes the sheet, and forgets what was typed in it.
pub(super) fn close_sheet(cx: &Context<BrowserWindow>) -> Press {
    Box::new(cx.listener(|view, _: &ClickEvent, window, cx| {
        view.close_settings_sheet(window, cx);
    }))
}

/// A change of `key` to `value` made in a sheet: when it is taken, the sheet closes.
pub(super) fn set_and_close(
    cx: &Context<BrowserWindow>,
    key: &'static str,
    value: impl Into<SharedString>,
) -> Press {
    let value: SharedString = value.into();
    Box::new(cx.listener(move |view, _: &ClickEvent, window, cx| {
        if view.change_setting_form(key, &[("value", &value)], window, cx) {
            view.close_settings_sheet(window, cx);
        }
    }))
}

/// Choices (value, name) for a menu, each name said in the language of Sid's screens.
pub(super) fn named(choices: &[(&'static str, &'static str)]) -> Vec<(&'static str, SharedString)> {
    choices
        .iter()
        .map(|&(value, name)| (value, t(name).into()))
        .collect()
}

/// The sheet that asks before a change that cannot be taken back, as the page's does: titled
/// with what the button says, then the question, Cancel, and the button that sends `key` with
/// `value`.
pub(super) fn confirm_sheet(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (key, value): (&'static str, impl Into<SharedString>),
    (label, question): (&'static str, &'static str),
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(
            tk,
            medium,
            "sheet-confirm",
            t(label),
            set_and_close(cx, key, value),
        )
        .into_any_element(),
    ];
    sheet(
        tk,
        (t(label).into(), Some(t(question).into())),
        Vec::new(),
        actions,
    )
    .into_any_element()
}

/// A button that shows, beside it, the press it holds back, as the page's `<details>` does: the
/// button it shows does it, and the first, pressed again, hides it. `which` names this one among
/// those of `group`, of which one shows at a time.
pub(super) fn disclosure(
    look: &Look,
    cx: &Context<BrowserWindow>,
    (group, which): (&'static str, &str),
    (label, held): (&'static str, &'static str),
    press: Press,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let open = look
        .browser
        .settings_fields
        .pick(group, "open")
        .is_some_and(|shown| shown.as_ref() == which);
    let toggle = {
        let which: SharedString = if open {
            "".into()
        } else {
            which.to_owned().into()
        };
        cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.pick_settings_value(group.into(), "open", which.clone(), cx);
        })
    };
    let mut buttons = vec![
        button(
            tk,
            medium,
            SharedString::from(format!("{group}-{which}")),
            t(label),
            toggle,
        )
        .into_any_element(),
    ];
    if open {
        buttons.push(
            button(
                tk,
                medium,
                SharedString::from(format!("{group}-{which}-held")),
                t(held),
                press,
            )
            .into_any_element(),
        );
    }
    buttons
}
