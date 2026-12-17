use browser_core::InternalUrl;

use crate::{
    locale::t,
    private_data::{RecordKind, Summary},
};

use super::{PageSnapshot, controls::*, esc};

/// The apps signed in with the browser (`connected_apps.rs`), then Google's API access and the
/// servers of Plugins & MCPs.
pub(super) fn apps(url: &InternalUrl, snap: &PageSnapshot) -> String {
    if snap.guest {
        return guest("Connected accounts");
    }
    let existing: String = snap
        .private_rows
        .iter()
        .filter(|row| row.kind == RecordKind::Google)
        .map(google_account)
        .collect();
    let choices = [
        r#"<label><input type="checkbox" name="gmail"> Gmail</label>"#,
        r#"<label><input type="checkbox" name="calendar"> Google Calendar</label>"#,
        r#"<label><input type="checkbox" name="sheets"> Google Sheets</label>"#,
    ]
    .concat();
    let connect = if snap.google_pending {
        row(
            "Waiting for Google",
            "Finish signing in in the browser window that opened.",
            &submit(
                "service-google-cancel",
                "cancel",
                "connected-apps",
                "Cancel sign-in",
            ),
        )
    } else {
        row(
            "Google",
            "Choose which permissions to grant. Gmail and Calendar are read-only. Sheets can create and update files used with Sid.",
            &form(
                "service-google",
                "connected-apps",
                &choices,
                "Connect Google",
            ),
        )
    };
    super::connected_apps::page(url, snap)
        + &servers(snap)
        + &group(
            "Google API access",
            "Manage Google access for this profile.",
            &(connect + &existing),
        )
}

fn google_account(account: &Summary) -> String {
    let id = hidden("id", &account.id);
    let mut actions = String::new();
    for (scope, key, text) in [
        ("Gmail", "gmail", "Recent email"),
        ("Calendar", "calendar", "Upcoming events"),
    ] {
        if account.detail.contains(scope) {
            actions.push_str(&form(
                "service-google-data",
                "connected-apps",
                &(id.clone() + &hidden("value", key)),
                text,
            ));
        }
    }
    actions.push_str(&disclosure(
        "Disconnect",
        &form(
            "service-google-remove",
            "connected-apps",
            &id,
            "Revoke access",
        ),
    ));
    row(
        &account.title,
        &account.detail,
        &format!(r#"<div class="form-controls">{actions}</div>"#),
    )
}

/// The servers the person added by their address, beside the apps of the catalog (whose servers
/// the apps' own rows stand for), and the forms that add one.
fn servers(snap: &PageSnapshot) -> String {
    let rows: String = snap
        .private_rows
        .iter()
        .filter(|row| row.kind == RecordKind::Mcp)
        .filter(|row| {
            row.endpoint
                .as_deref()
                .and_then(sid_harness::connect::catalog::for_address)
                .is_none()
        })
        .map(server)
        .collect();
    let join = |local| {
        let title = if local {
            "Add a local program"
        } else {
            "Add an HTTP server"
        };
        let target = if local {
            "/path/to/program"
        } else {
            "https://example.com/mcp"
        };
        let mut fields = hidden("transport", if local { "stdio" } else { "http" })
            + &input("name", "Server name", "", "Name")
            + &input(
                "target",
                if local {
                    "Absolute executable path"
                } else {
                    "Server URL"
                },
                "",
                target,
            );
        if local {
            fields.push_str(&input("arguments", "Arguments", "", r#"["--flag"]"#));
        } else {
            fields.push_str(&format!(
                r#"<input class="field" type="password" name="token" aria-label="{}" placeholder="{}" autocomplete="off" maxlength="1024">"#,
                esc(t("Bearer token")),
                esc(t("Bearer token (optional)")),
            ));
        }
        row(
            title,
            if local {
                "Sid launches the selected program on this computer when you connect and run tools."
            } else {
                "Use a Streamable HTTP endpoint."
            },
            &form(
                "service-mcp-add",
                "connected-apps",
                &fields,
                if local {
                    "Launch and connect"
                } else {
                    "Connect"
                },
            ),
        )
    };
    group(
        "Your servers",
        "MCP servers you added by their address. A server that asks for a sign-in opens it in a tab.",
        &(rows + &join(false) + &join(true)),
    )
}

fn server(server: &Summary) -> String {
    let id = hidden("id", &server.id);
    let toggle = form(
        "service-mcp-enable",
        "connected-apps",
        &(id.clone() + &hidden("value", on(!server.enabled))),
        if server.enabled { "Disable" } else { "Enable" },
    );
    let refresh = form(
        "service-mcp-refresh",
        "connected-apps",
        &id,
        "Refresh tools",
    );
    let remove = disclosure(
        "Remove",
        &form("service-mcp-remove", "connected-apps", &id, "Remove server"),
    );
    let call = if server.enabled && !server.tools.is_empty() {
        let choices: Vec<_> = server
            .tools
            .iter()
            .map(|name| (name.as_str(), data(name)))
            .collect();
        let fields = id
            + &select("tool", "Tool", &choices, "")
            + &format!(
                r#"<textarea class="field" name="arguments" aria-label="{}" maxlength="4096" placeholder="{{}}"></textarea>"#,
                esc(t("JSON arguments"))
            );
        disclosure(
            "Run a tool",
            &form("service-mcp-call", "connected-apps", &fields, "Continue"),
        )
    } else {
        String::new()
    };
    let detail = phrase("{} · {} tools", &[&server.detail, &server.tools.len()]);
    row(
        &server.title,
        detail,
        &format!(r#"<div class="form-controls">{toggle}{refresh}{remove}{call}</div>"#),
    )
}

fn guest(label: &'static str) -> String {
    card(&row(
        label,
        "Connections belong to a regular browser profile.",
        "",
    ))
}

pub(super) fn disclosure(title: &'static str, content: &str) -> String {
    format!(
        r#"<details class="confirm"><summary class="button">{}</summary><div>{content}</div></details>"#,
        esc(t(title))
    )
}
