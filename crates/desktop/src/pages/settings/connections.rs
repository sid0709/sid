use crate::{
    locale::t,
    private_data::{RecordKind, Summary},
};

use super::{PageSnapshot, controls::*, esc};

pub(super) fn apps(snap: &PageSnapshot) -> String {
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
            "Choose the services Sid may read. Google asks you to approve each permission.",
            &form(
                "service-google",
                "connected-apps",
                &choices,
                "Connect Google",
            ),
        )
    };
    group(
        "Accounts",
        "Manage Google access for this profile.",
        &(connect + &existing),
    ) + &card(&row_link(
        "MCP servers",
        "Connect additional tools from Plugins & MCPs.",
        "sid://settings/plugins?tab=mcps",
    ))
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

pub(super) fn mcp(snap: &PageSnapshot) -> String {
    if snap.guest {
        return guest("MCP servers");
    }
    let rows: String = snap
        .private_rows
        .iter()
        .filter(|row| row.kind == RecordKind::Mcp)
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
                "plugins",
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
        "MCP servers",
        "Discover tools and run a selected tool with JSON arguments.",
        &(rows + &notion_connection() + &join(false) + &join(true)),
    )
}

fn notion_connection() -> String {
    let fields = hidden("transport", "notion")
        + &input("name", "Connection name", "Notion", "Notion")
        + &format!(
            r#"<input class="field" type="password" name="token" aria-label="{}" placeholder="{}" autocomplete="off" maxlength="1024" required>"#,
            esc(t("Notion integration token")),
            esc(t("Notion integration token")),
        );
    row(
        "Connect Notion",
        "Use an official integration token and share the pages you want Sid to access with that integration.",
        &form("service-mcp-add", "plugins", &fields, "Connect"),
    )
}

fn server(server: &Summary) -> String {
    let id = hidden("id", &server.id);
    let toggle = form(
        "service-mcp-enable",
        "plugins",
        &(id.clone() + &hidden("value", on(!server.enabled))),
        if server.enabled { "Disable" } else { "Enable" },
    );
    let refresh = form("service-mcp-refresh", "plugins", &id, "Refresh tools");
    let remove = disclosure(
        "Remove",
        &form("service-mcp-remove", "plugins", &id, "Remove server"),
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
            &form("service-mcp-call", "plugins", &fields, "Continue"),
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

fn disclosure(title: &'static str, content: &str) -> String {
    format!(
        r#"<details class="confirm"><summary class="button">{}</summary><div>{content}</div></details>"#,
        esc(t(title))
    )
}
