//! The MCP servers added by their address, under Connected Apps: each to turn on or off, refresh,
//! remove on a second press, and run a tool of (in a sheet), and adding one by its address or as
//! a program on this computer (in a sheet). Its rows, words and changes are the page's
//! (`pages/settings/connections.rs`).

use design_ui::Labeled;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::super::{
    Look,
    forms::{primary_button, sheet as sheet_over},
    parts::{button, card, group, plain, row},
    wire::{
        button_row, close_sheet, disclosure, form_field, open_sheet, pick_menu_of, send, send_form,
    },
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    private_data::{RecordKind, Summary},
    window::{BrowserWindow, SettingsForm},
};

/// The sheets: a server added (`http` or `stdio` after this), and a tool of the server named after
/// this run.
const ADD: &str = "service-mcp-add:";
const RUN: &str = "service-mcp-call:";
/// The server whose Remove waits for its second press.
const REMOVE: &str = "service-mcp-remove";

pub(super) fn render(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let tk = look.tk;
    let mut rows: Vec<AnyElement> = snap
        .private_rows
        .iter()
        .filter(|row| row.kind == RecordKind::Mcp)
        .filter(|row| {
            row.endpoint
                .as_deref()
                .and_then(sid_harness::connect::catalog::for_address)
                .is_none()
        })
        .map(|server| server_row(server, look, cx))
        .collect();
    rows.push(button_row(
        look,
        "service-mcp-add-http",
        (
            "Add an HTTP server",
            Some(t("Use a Streamable HTTP endpoint.").into()),
        ),
        "Add",
        open_sheet(cx, format!("{ADD}http")),
    ));
    rows.push(button_row(
        look,
        "service-mcp-add-stdio",
        (
            "Add a local program",
            Some(t("Sid launches the selected program on this computer when you connect and run tools.").into()),
        ),
        "Add",
        open_sheet(cx, format!("{ADD}stdio")),
    ));
    group(
        tk,
        t("Your servers"),
        t("MCP servers you added by their address. A server that asks for a sign-in opens it in a tab."),
        card(tk, rows),
    )
    .into_any_element()
}

/// A server: its name, where it is and how many tools it has, and what can be done with it.
fn server_row(server: &Summary, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let id = || vec![("id", SharedString::from(server.id.clone()))];
    let mut toggle = id();
    toggle.push(("value", if server.enabled { "off" } else { "on" }.into()));
    let mut controls = vec![
        button(
            tk,
            medium,
            SharedString::from(format!("service-mcp-enable-{}", server.id)),
            t(if server.enabled { "Disable" } else { "Enable" }),
            send(cx, "service-mcp-enable", toggle),
        )
        .into_any_element(),
        button(
            tk,
            medium,
            SharedString::from(format!("service-mcp-refresh-{}", server.id)),
            t("Refresh tools"),
            send(cx, "service-mcp-refresh", id()),
        )
        .into_any_element(),
    ];
    controls.extend(disclosure(
        look,
        cx,
        (REMOVE, &server.id),
        ("Remove", "Remove server"),
        send(cx, "service-mcp-remove", id()),
    ));
    if server.enabled && !server.tools.is_empty() {
        controls.push(
            button(
                tk,
                medium,
                SharedString::from(format!("service-mcp-call-{}", server.id)),
                t("Run a tool"),
                open_sheet(cx, format!("{RUN}{}", server.id)),
            )
            .into_any_element(),
        );
    }
    let detail = phrase("{} · {} tools", &[&server.detail, &server.tools.len()]);
    row(
        tk,
        medium,
        server.title.clone(),
        Some(detail.into()),
        controls,
    )
}

/// The sheet open over Connected Apps, if it is one of its servers'.
pub(in super::super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.clone()?;
    if let Some(transport) = open.strip_prefix(ADD) {
        return Some(add_sheet(open.clone(), transport == "stdio", look, cx));
    }
    let id = open.strip_prefix(RUN)?;
    let server = snap
        .private_rows
        .iter()
        .find(|row| row.kind == RecordKind::Mcp && row.id == id)?;
    let (tk, medium) = (look.tk, look.medium);
    let tools: Vec<(SharedString, SharedString)> = server
        .tools
        .iter()
        .map(|name| {
            (
                SharedString::from(name.clone()),
                SharedString::from(name.clone()),
            )
        })
        .collect();
    // The tools can change while the sheet is open: one gone leaves none to run.
    let tool = match look.browser.settings_fields.pick(&open, "tool") {
        Some(tool) => tool.to_string(),
        None => server.tools.first()?.clone(),
    };
    let form = SettingsForm {
        id: open.clone(),
        key: "service-mcp-call",
        fixed: vec![("id", id.to_owned().into()), ("tool", tool.clone().into())],
        fields: vec![("arguments", SharedString::default())],
    };
    let menu = pick_menu_of(
        look,
        cx,
        (
            open.clone(),
            "tool",
            SharedString::from(format!("{open}-tool")),
        ),
        &tools,
        &tool,
    );
    let body = vec![
        Labeled::new(plain(tk), t("Tool"), menu).into_any_element(),
        Labeled::new(
            plain(tk),
            t("JSON arguments"),
            form_field(look, cx, &form, ("arguments", "{}", px(384.))),
        )
        .into_any_element(),
    ];
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(
            tk,
            medium,
            "sheet-save",
            t("Continue"),
            send_form(cx, &form),
        )
        .into_any_element(),
    ];
    Some(
        sheet_over(
            tk,
            (t("Run a tool").into(), Some(server.title.clone().into())),
            body,
            actions,
        )
        .into_any_element(),
    )
}

/// Adding a server: by the address it is reached at, or as a program on this computer.
fn add_sheet(
    open: SharedString,
    local: bool,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let (last, last_label, last_hint) = if local {
        ("arguments", "Arguments", r#"["--flag"]"#)
    } else {
        ("token", "Bearer token", t("Bearer token (optional)"))
    };
    let form = SettingsForm {
        id: open,
        key: "service-mcp-add",
        fixed: vec![("transport", if local { "stdio" } else { "http" }.into())],
        fields: vec![
            ("name", SharedString::default()),
            ("target", SharedString::default()),
            (last, SharedString::default()),
        ],
    };
    let (target_label, target_hint) = if local {
        ("Absolute executable path", "/path/to/program")
    } else {
        ("Server URL", "https://example.com/mcp")
    };
    let body = vec![
        Labeled::new(
            plain(tk),
            t("Server name"),
            form_field(look, cx, &form, ("name", t("Name"), px(384.))),
        )
        .into_any_element(),
        Labeled::new(
            plain(tk),
            t(target_label),
            form_field(look, cx, &form, ("target", target_hint, px(384.))),
        )
        .into_any_element(),
        Labeled::new(
            plain(tk),
            t(last_label),
            form_field(look, cx, &form, (last, last_hint, px(384.))),
        )
        .into_any_element(),
    ];
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(
            tk,
            medium,
            "sheet-save",
            t(if local {
                "Launch and connect"
            } else {
                "Connect"
            }),
            send_form(cx, &form),
        )
        .into_any_element(),
    ];
    let title = if local {
        "Add a local program"
    } else {
        "Add an HTTP server"
    };
    sheet_over(tk, (t(title).into(), None), body, actions).into_any_element()
}
