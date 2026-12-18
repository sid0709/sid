//! Settings > Connected Apps in GPUI: how many apps Sid's agent can use, the apps narrowed by what
//! is typed and by their kind, each section's sign-in and its apps (connected, to sign in to or
//! connect, the agent let use them or not, disconnected on a second press), and the MCP servers
//! added by their address (`servers.rs`). Its rows, words and changes are the page's
//! (`pages/settings/connected_apps.rs`, `connections.rs`).

mod servers;

use design_ui::{Choice, Monogram, Value};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
use sid_harness::connect::{self, Row as App, Section as Apps, State};

use super::{
    Look,
    choices::chips,
    parts::{button, card, group, led_row, plain, row, switch},
    wire::{disclosure, form_field, go, send},
};
use crate::{
    locale::{message, phrase, t},
    pages::PageSnapshot,
    private_data::RecordKind,
    window::{BrowserWindow, SettingsForm},
};

pub(super) use servers::sheet;

/// The page's own name in addresses, as its chips lead to it.
const BACK: &str = "connected-apps";
/// The kinds of app the list can be narrowed to.
const KINDS: &[(&str, &str)] = &[
    ("google", "Google"),
    ("chat", "Chat and social"),
    ("work", "Work"),
    ("developer", "Developer"),
    ("design", "Design"),
];
/// What is typed to narrow the list, in a form of its own that is never sent.
const FILTER: &str = "connect-filter";
/// The app whose Disconnect waits for its second press.
const DISCONNECT: &str = "connect-disconnect";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.guest {
        return vec![
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t("Connected accounts"),
                    Some(t("Connections belong to a regular browser profile.").into()),
                    Vec::new(),
                )],
            )
            .into_any_element(),
        ];
    }
    let page = connect::snapshot(
        &crate::sidebar::agent::skills_on(&snap.preferences),
        snap.connect_found.as_deref(),
        &servers_of(snap),
    );
    let show = look
        .browser
        .settings_address()
        .map(shown)
        .unwrap_or_default();
    let count: SharedString = if snap.connect_found.is_none() {
        t("Checking your sign-ins…").into()
    } else {
        phrase("{} connected", &[&page.connected]).into()
    };
    let typed = look
        .browser
        .settings_fields
        .field(FILTER, "q")
        .map(|field| field.read(cx).text().trim().to_lowercase())
        .unwrap_or_default();
    let words: Vec<&str> = typed.split_whitespace().collect();
    let filter = SettingsForm {
        id: FILTER.into(),
        key: FILTER,
        fixed: Vec::new(),
        fields: vec![("q", SharedString::default())],
    };
    let mut cards = vec![
        card(
            tk,
            vec![row(
                tk,
                medium,
                count,
                Some(t("Sid's agent uses each app with the sign-in this browser already holds. Sign in once, and it is connected.").into()),
                Vec::new(),
            )],
        )
        .into_any_element(),
        div()
            .flex()
            .flex_col()
            .gap(design_tokens::row::GAP)
            .child(form_field(look, cx, &filter, ("q", t("Search apps"), px(320.))))
            .child(kinds(&page, &show, look, cx))
            .into_any_element(),
    ];
    let mut any = false;
    for (index, section) in page.sections.iter().enumerate() {
        if let Some(shown) = section_group(index, section, (&show, &words), look, cx) {
            any = true;
            cards.push(shown);
        }
    }
    if !any && !words.is_empty() {
        cards.push(
            card(
                tk,
                vec![row(tk, medium, t("No matching apps."), None, Vec::new())],
            )
            .into_any_element(),
        );
    }
    cards.push(servers::render(snap, look, cx));
    cards
}

/// The servers the profile keeps, as the harness reads them.
fn servers_of(snap: &PageSnapshot) -> Vec<connect::Server> {
    snap.private_rows
        .iter()
        .filter(|row| row.kind == RecordKind::Mcp)
        .map(|row| connect::Server {
            record: row.id.clone(),
            address: row.endpoint.clone(),
            enabled: row.enabled,
        })
        .collect()
}

/// The kind of app the address in front narrows the list to; none for every app.
fn shown(address: &str) -> String {
    let Some(browser_core::Route::Page(url)) = browser_core::route(address) else {
        return String::new();
    };
    url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "show")
        .map(|(_, value)| value.into_owned())
        .filter(|value| KINDS.iter().any(|(id, _)| id == value))
        .unwrap_or_default()
}

/// All, then each kind there is an app of, the one shown chosen; each leads to its address.
fn kinds(
    page: &connect::Snapshot,
    show: &str,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let has = |id: &str| {
        page.sections
            .iter()
            .flat_map(|section| &section.apps)
            .any(|app| app.category == id)
    };
    let choices = std::iter::once(("", "All"))
        .chain(KINDS.iter().copied().filter(|(id, _)| has(id)))
        .map(|(id, label)| {
            let address = if id.is_empty() {
                format!("sid://settings/{BACK}")
            } else {
                format!("sid://settings/{BACK}?show={id}")
            };
            Choice {
                label: t(label).into(),
                chosen: show == id,
                press: go(cx, address),
            }
        })
        .collect();
    chips(look.tk, look.medium, "connect-kinds".into(), choices, false).into_any_element()
}

/// A section of apps, with its sign-in, when any of its apps is shown.
fn section_group(
    index: usize,
    section: &Apps,
    (show, words): (&str, &[&str]),
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let apps: Vec<AnyElement> = section
        .apps
        .iter()
        .filter(|app| show.is_empty() || app.category == show)
        .filter(|app| {
            let said = format!("{} {}", app.title, message(app.summary.clone())).to_lowercase();
            words.iter().all(|word| said.contains(word))
        })
        .map(|app| app_row(app, look, cx))
        .collect();
    if apps.is_empty() {
        return None;
    }
    let checking = section.apps.iter().all(|app| app.state == State::Checking);
    let mut rows = Vec::new();
    if let (Some(app), false) = (&section.sign_in_with, checking) {
        let (title, label) = if section.accounts.is_empty() {
            ("Not signed in", "Sign in")
        } else {
            ("Signed in", "Add an account")
        };
        let sign_in = send(cx, "connect-sign-in", vec![("app", app.clone().into())]);
        rows.push(row(
            tk,
            medium,
            t(title),
            Some(section.accounts.join(" · ").into())
                .filter(|accounts: &SharedString| !accounts.is_empty()),
            vec![
                button(tk, medium, ("connect-sign-in", index), t(label), sign_in)
                    .into_any_element(),
            ],
        ));
    }
    rows.extend(apps);
    Some(
        group(
            tk,
            SharedString::from(message(section.title.clone())),
            "",
            card(tk, rows),
        )
        .into_any_element(),
    )
}

/// An app: its tile, name and what it does, its state, and what can be done with it.
fn app_row(app: &App, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let said = match &app.state {
        State::Checking => Value::new(plain(tk), t("Checking…")),
        State::Connected { accounts } if accounts.is_empty() => {
            Value::new(plain(tk), t("Connected")).good()
        }
        State::Connected { accounts } => {
            Value::new(plain(tk), phrase("Connected · {}", &[&accounts.join(", ")])).good()
        }
        State::SignedOut { .. } => Value::new(plain(tk), t("Not signed in")),
        State::NotConnected => Value::new(plain(tk), t("Not connected")),
    };
    let mut controls = vec![said.into_any_element()];
    let app_field = || vec![("app", SharedString::from(app.id.clone()))];
    let id = SharedString::from(format!("connect-{}", app.id));
    match (&app.state, &app.record) {
        (State::Connected { .. }, Some(record)) => {
            let fields = vec![
                ("record", SharedString::from(record.clone())),
                ("value", if app.agent { "off" } else { "on" }.into()),
            ];
            controls.push(
                switch(tk, id, app.agent, send(cx, "connect-server", fields)).into_any_element(),
            );
            let remove = send(
                cx,
                "connect-remove",
                vec![("record", record.clone().into())],
            );
            controls.extend(disclosure(
                look,
                cx,
                (DISCONNECT, record),
                ("Disconnect", "Disconnect"),
                remove,
            ));
        }
        (State::Connected { .. }, None) => {
            let mut fields = app_field();
            fields.push(("value", if app.agent { "off" } else { "on" }.into()));
            controls.push(
                switch(tk, id, app.agent, send(cx, "connect-agent", fields)).into_any_element(),
            );
        }
        (State::SignedOut { .. }, _) => {
            controls.push(
                button(
                    tk,
                    medium,
                    id,
                    t("Sign in"),
                    send(cx, "connect-sign-in", app_field()),
                )
                .into_any_element(),
            );
        }
        (State::NotConnected, _) => {
            controls.push(
                button(
                    tk,
                    medium,
                    id,
                    t("Connect"),
                    send(cx, "connect-app", app_field()),
                )
                .into_any_element(),
            );
        }
        (State::Checking, _) => {}
    }
    led_row(
        tk,
        medium,
        Monogram::new(&app.title, hue(&app.id) as f32),
        app.title.clone(),
        Some(message(app.summary.clone()).into()),
        controls,
    )
}

/// The colour of an app's tile, the same for the same app (degrees).
fn hue(id: &str) -> u32 {
    id.bytes().fold(7_u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u32::from(byte))
    }) % 360
}

#[cfg(test)]
mod tests {
    use super::{hue, shown};

    #[test]
    fn the_kind_shown_and_the_tile_colour_are_the_pages() {
        assert_eq!(shown("sid://settings/connected-apps?show=google"), "google");
        assert_eq!(shown("sid://settings/connected-apps?show=nothing"), "");
        assert_eq!(shown("sid://settings/apps"), "");
        assert_eq!(hue("gmail"), hue("gmail"));
        assert!(hue("slack") < 360);
    }
}
