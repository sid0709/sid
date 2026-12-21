//! Settings > Command Line in GPUI: the sid command and installing it, what it does, and the other
//! programs that may use Sid (letting them, those using it now, those allowed for good, and the MCP
//! entry to copy).

use design_ui::Value;
use gpui::{AnyElement, Context, prelude::*};

use super::{
    Look,
    parts::{button, card, group, plain, row},
    wire::{button_row, set, switch_row},
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::BrowserWindow,
};

/// A command shown as it is typed, under what it does.
fn example(look: &Look, title: &'static str, command: &str) -> AnyElement {
    row(
        look.tk,
        look.medium,
        t(title),
        None,
        vec![Value::new(plain(look.tk), command.to_owned()).into_any_element()],
    )
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let path = std::env::current_exe()
        .ok()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let install = button(
        tk,
        medium,
        "cli-install",
        t("Install command…"),
        set(cx, "cli-install", "install"),
    );
    let mut cards = vec![
        card(
            tk,
            vec![
                row(
                    tk,
                    medium,
                    t("Sid command"),
                    Some(path.into()),
                    vec![install.into_any_element()],
                ),
                example(look, "Open websites", "sid https://example.com"),
                example(look, "Open Settings", "sid sid://settings"),
                example(
                    look,
                    "Print usage or the installed version",
                    "sid --help · sid --version",
                ),
            ],
        )
        .into_any_element(),
    ];
    let control = &snap.control;
    if !control.available || snap.guest {
        return cards;
    }
    let mut rows = vec![switch_row(
        look,
        cx,
        "control-enabled",
        (
            "Let other programs use Sid",
            Some(t("The sid command and AI apps through MCP can then see the tabs of Sid's regular windows and open, read and use their pages, as you could. Sid asks you before each new program; private windows stay out of reach. While this is off, every command is refused (exit code 6), and so is every other program.").into()),
        ),
        control.enabled,
    )];
    if control.enabled {
        rows.push(switch_row(
            look,
            cx,
            "control-agent",
            (
                "Debug mode: let these programs run the agent",
                Some(t("A program you allowed may then start the agent in the panel of Sid's front window with a request of its own, as if you typed it, read how the run stands, answer its questions, stop it and save its logs (sid agent). It is for finding out why a task fails; the chat says when a run came this way. Leave it off otherwise.").into()),
            ),
            control.agent,
        ));
    }
    if let Some(failure) = &control.failure {
        rows.push(row(
            tk,
            medium,
            t("Sid could not listen for programs"),
            Some(failure.clone().into()),
            Vec::new(),
        ));
    }
    if !control.connected.is_empty() {
        let stop = button(
            tk,
            medium,
            "control-stop",
            t("Stop"),
            set(cx, "control-stop", "stop"),
        );
        rows.push(row(
            tk,
            medium,
            phrase("Using Sid now: {}", &[&control.connected.join(", ")]),
            Some(
                t("Stop ends their connections; a program allowed until Sid quits is asked again.")
                    .into(),
            ),
            vec![stop.into_any_element()],
        ));
    }
    for (index, (name, path, since)) in control.programs.iter().enumerate() {
        let remove = button(
            tk,
            medium,
            ("control-revoke", index),
            t("Remove"),
            set(cx, "control-revoke", path.clone()),
        );
        rows.push(row(
            tk,
            medium,
            phrase("{} may always use Sid", &[name]),
            Some(phrase("{} · since {}", &[path, since]).into()),
            vec![remove.into_any_element()],
        ));
    }
    rows.push(button_row(
        look,
        "control-copy-mcp",
        (
            "The MCP entry for an assistant or an editor",
            Some(
                t("Add it to the app's MCP servers; Sid asks you the first time the app uses it.")
                    .into(),
            ),
        ),
        "Copy",
        set(cx, "control-copy-mcp", "copy"),
    ));
    rows.push(example(
        look,
        "Open a page and list its controls",
        "sid open example.com · sid map",
    ));
    rows.push(example(
        look,
        "Use a control",
        "sid click 3 · sid fill Email you@example.com --submit",
    ));
    cards.push(group(tk, t("Other programs using Sid"), "", card(tk, rows)).into_any_element());
    cards
}
