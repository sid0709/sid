//! Settings > Connected Apps: the apps Sid's agent can use through the browser's own sign-in, drawn
//! from the harness's page (`sid_harness::connect`, docs/connected-apps.md). Each app says whether
//! Sid is signed in and for whom; Sign in opens the site's own sign-in in a tab, and the switch lets
//! the agent use the app or not. What a row says and what its buttons do are the harness's; this
//! only draws them.

use browser_core::InternalUrl;
use sid_harness::connect::{self, Row, Section, State};

use super::{PageSnapshot, controls::*, esc};
use crate::locale;

const BACK: &str = "connected-apps";

/// The chips above the apps: the harness's category each one shows, and its label.
const CHIPS: &[(&str, &str)] = &[
    ("google", "Google"),
    ("chat", "Chat and social"),
    ("work", "Work"),
    ("developer", "Developer"),
    ("design", "Design"),
];

pub(super) fn page(url: &InternalUrl, snap: &PageSnapshot) -> String {
    let page = connect::snapshot(
        &skills_on(snap),
        snap.connect_found.as_deref(),
        &servers(snap),
    );
    let show = shown(url);
    let count = if snap.connect_found.is_none() {
        Text::Words("Checking your sign-ins…")
    } else {
        phrase("{} connected", &[&page.connected])
    };
    let head = card(&row(
        count,
        "Sid's agent uses each app with the sign-in this browser already holds. Sign in once, and it is connected.",
        "",
    ));
    let label = esc(locale::t("Search apps"));
    let filter = format!(
        r#"<section class="section"><input class="field" type="search" placeholder="{label}" aria-label="{label}" data-library-filter>{}</section>"#,
        chips(&page, &show)
    );
    let sections: String = page
        .sections
        .iter()
        .map(|section| section_html(section, &show))
        .collect();
    let empty = format!(
        r#"<p class="row" data-library-empty hidden>{}</p>"#,
        esc(locale::t("No matching apps."))
    );
    head + &filter + &sections + &empty
}

/// The skills that are on, as the agent's switches show them.
fn skills_on(snap: &PageSnapshot) -> Vec<String> {
    let agent = &snap.preferences.agent;
    sid_harness::skillset::SKILLS
        .iter()
        .map(|skill| skill.name)
        .filter(|name| agent.skill_on(name, crate::sidebar::agent::on_by_default(name)))
        .map(str::to_owned)
        .collect()
}

/// The servers the profile keeps, as the harness's page needs them.
fn servers(snap: &PageSnapshot) -> Vec<connect::Server> {
    snap.private_rows
        .iter()
        .filter(|row| row.kind == crate::private_data::RecordKind::Mcp)
        .map(|row| connect::Server {
            record: row.id.clone(),
            address: row.endpoint.clone(),
            enabled: row.enabled,
        })
        .collect()
}

/// The category the address asks to show: none for every app.
fn shown(url: &InternalUrl) -> String {
    url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "show")
        .map(|(_, value)| value.into_owned())
        .filter(|value| CHIPS.iter().any(|(id, _)| id == value))
        .unwrap_or_default()
}

/// All, then a chip for each category the page has an app of.
fn chips(page: &connect::Snapshot, show: &str) -> String {
    let has = |id: &str| {
        page.sections
            .iter()
            .flat_map(|section| &section.apps)
            .any(|row| row.category == id)
    };
    let chip = |id: &str, label: &'static str| {
        let href = if id.is_empty() {
            format!("sid://settings/{BACK}")
        } else {
            format!("sid://settings/{BACK}?show={id}")
        };
        format!(
            r#"<a href="{}" aria-pressed="{}">{}</a>"#,
            esc(&href),
            show == id,
            esc(locale::t(label))
        )
    };
    let mut chips = chip("", "All");
    for (id, label) in CHIPS.iter().filter(|(id, _)| has(id)) {
        chips.push_str(&chip(id, label));
    }
    format!(
        r#"<nav class="segment app-chips" aria-label="{}">{chips}</nav>"#,
        esc(locale::t("Show"))
    )
}

fn section_html(section: &Section, show: &str) -> String {
    let rows: String = section
        .apps
        .iter()
        .filter(|row| show.is_empty() || row.category == show)
        .map(app_row)
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    // A section whose apps share one login says who is signed in, and signs in to all of them at once,
    // once the first check says.
    let checking = section.apps.iter().all(|row| row.state == State::Checking);
    let account = match &section.sign_in_with {
        Some(app) if !checking => {
            let (title, label): (&'static str, &'static str) = if section.accounts.is_empty() {
                ("Not signed in", "Sign in")
            } else {
                ("Signed in", "Add an account")
            };
            row(
                title,
                section.accounts.join(" · "),
                &form("connect-sign-in", BACK, &hidden("app", app), label),
            )
        }
        _ => String::new(),
    };
    format!(
        r#"<section class="section" data-library-group><div class="section-head"><h2>{}</h2></div><div class="card">{account}{rows}</div></section>"#,
        esc(&locale::message(section.title.clone()))
    )
}

fn app_row(row: &Row) -> String {
    let (state, label) = match &row.state {
        State::Checking => ("checking", locale::t("Checking…").to_owned()),
        State::Connected { accounts } if accounts.is_empty() => {
            ("connected", locale::t("Connected").to_owned())
        }
        State::Connected { accounts } => (
            "connected",
            locale::phrase("Connected · {}", &[&accounts.join(", ")]),
        ),
        State::SignedOut { .. } => ("signed-out", locale::t("Not signed in").to_owned()),
        State::NotConnected => ("signed-out", locale::t("Not connected").to_owned()),
    };
    let control = match (&row.state, &row.record) {
        (State::Connected { .. }, Some(record)) => {
            server_switch(row, record)
                + &super::connections::disclosure(
                    "Disconnect",
                    &form(
                        "connect-remove",
                        BACK,
                        &hidden("record", record),
                        "Disconnect",
                    ),
                )
        }
        (State::Connected { .. }, None) => agent_switch(row),
        (State::SignedOut { .. }, _) => {
            form("connect-sign-in", BACK, &hidden("app", &row.id), "Sign in")
        }
        (State::NotConnected, _) => form("connect-app", BACK, &hidden("app", &row.id), "Connect"),
        (State::Checking, _) => String::new(),
    };
    format!(
        r#"<div class="row" data-library-entry><span class="app-tile" style="--tile-hue: {}">{}</span>{}<span class="app-state" data-state="{state}">{}</span><div class="form-controls">{control}</div></div>"#,
        hue(&row.id),
        esc(&row
            .title
            .chars()
            .next()
            .map(|first| first.to_uppercase().to_string())
            .unwrap_or_default()),
        description(data(&row.title), locale::message(row.summary.clone())),
        esc(&label),
    )
}

/// The switch that lets Sid's agent use the app, or not.
fn agent_switch(row: &Row) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token-->{}<button class="switch" role="switch" type="submit" name="value" value="{}" aria-label="{}" aria-checked="{}"></button></form>"#,
        esc(&action("connect-agent", BACK)),
        hidden("app", &row.id),
        on(!row.agent),
        esc(&locale::phrase("Let Sid's agent use {}", &[&row.title])),
        row.agent,
    )
}

/// The switch that lets runs use a connected app's server, or not.
fn server_switch(row: &Row, record: &str) -> String {
    format!(
        r#"<form class="inline-form" method="post" action="{}"><!--sid-form-token-->{}<button class="switch" role="switch" type="submit" name="value" value="{}" aria-label="{}" aria-checked="{}"></button></form>"#,
        esc(&action("connect-server", BACK)),
        hidden("record", record),
        on(!row.agent),
        esc(&locale::phrase("Let Sid's agent use {}", &[&row.title])),
        row.agent,
    )
}

/// A hue for the app's tile, the same for an app every time: no artwork of the site is shown.
fn hue(id: &str) -> u32 {
    id.bytes().fold(7_u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u32::from(byte))
    }) % 360
}

#[cfg(test)]
mod tests;
