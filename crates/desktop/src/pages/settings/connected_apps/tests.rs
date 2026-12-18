use std::sync::Arc;

use browser_core::{InternalUrl, Profile};
use sid_harness::connect::{Accounts, CookieNames, Found};

use super::*;
use crate::locale::testing::drawn_in;

fn url(query: &str) -> InternalUrl {
    InternalUrl {
        host: "settings".into(),
        path: "connected-apps".into(),
        query: query.into(),
        fragment: String::new(),
    }
}

fn fresh() -> PageSnapshot {
    crate::pages::snapshot::snapshot(&Profile::default(), false, "", "", false, true)
}

/// Signed in to Google (one account) and to Slack; not to X, Notion or YouTube.
fn signed_in() -> PageSnapshot {
    let mut snap = fresh();
    let mut cookies = CookieNames::new();
    cookies.insert(
        "https://accounts.google.com/".into(),
        vec!["SAPISID".into()],
    );
    cookies.insert("https://app.slack.com/".into(), vec!["d".into()]);
    let mut accounts = Accounts::new();
    accounts.insert("google-accounts".into(), Ok(vec!["you@example.com".into()]));
    snap.connect_found = Some(Arc::new(Found { cookies, accounts }));
    snap
}

/// The part of the page from the app's row to the end of its controls.
fn row_of<'a>(html: &'a str, app: &str) -> &'a str {
    row_with(html, "app", app)
}

/// The part of the page from the row whose form carries `name` = `value` to the end of its controls.
fn row_with<'a>(html: &'a str, name: &str, value: &str) -> &'a str {
    let app = value;
    let input = format!(r#"<input type="hidden" name="{name}" value="{value}">"#);
    let at = html
        .find(&input)
        .unwrap_or_else(|| panic!("no row of {app}"));
    let start = html[..at].rfind("data-library-entry").expect("a row");
    let end = html[at..]
        .find("</div></div>")
        .map_or(html.len(), |end| at + end);
    &html[start..end]
}

#[test]
fn each_app_says_whether_sid_is_signed_in_and_what_its_button_does() {
    let (html, _) = drawn_in(false, || page(&url(""), &signed_in()));
    assert!(html.contains("8 connected"), "seven Google apps and Slack");
    let gmail = row_of(&html, "gmail");
    assert!(gmail.contains("Connected · you@example.com"));
    assert!(gmail.contains("sid://settings/apply/connect-agent?back=connected-apps"));
    assert!(gmail.contains(r#"aria-checked="true""#));
    let x = row_of(&html, "x-twitter");
    assert!(x.contains("Not signed in"));
    assert!(x.contains("sid://settings/apply/connect-sign-in?back=connected-apps"));
    assert!(row_of(&html, "slack").contains(">Connected<"));
    // Google's part says who is signed in, and adds another account.
    assert!(html.contains("you@example.com</span>"));
    assert!(html.contains(r#"value="google-accounts""#));
    assert!(html.contains("Add an account"));
    // No artwork of a site: a tile with the app's first letter.
    assert!(html.contains(r#"<span class="app-tile""#));
    assert!(!html.contains("<img"));
}

#[test]
fn before_the_first_check_the_page_says_it_is_checking_and_offers_no_button() {
    let (html, _) = drawn_in(false, || page(&url(""), &fresh()));
    assert!(html.contains("Checking your sign-ins…"));
    assert!(html.contains("Checking…"));
    assert!(!html.contains("connect-agent") && !html.contains("connect-sign-in"));
}

#[test]
fn a_chip_shows_its_category_only() {
    let (html, _) = drawn_in(false, || page(&url("show=chat"), &signed_in()));
    assert!(html.contains(r#"value="slack""#));
    assert!(!html.contains(r#"value="gmail""#));
    assert!(html.contains(r#"href="sid://settings/connected-apps?show=chat" aria-pressed="true""#));
    assert!(html.contains(r#"href="sid://settings/connected-apps" aria-pressed="false""#));
    let (html, _) = drawn_in(false, || page(&url("show=nothing"), &signed_in()));
    assert!(
        html.contains(r#"value="gmail""#),
        "a category the page does not know shows every app"
    );
}

#[test]
fn a_skill_turned_off_shows_its_switch_off() {
    let mut snap = signed_in();
    snap.preferences.agent.skills_off.insert("gmail".into());
    let (html, _) = drawn_in(false, || page(&url(""), &snap));
    let gmail = row_of(&html, "gmail");
    assert!(gmail.contains(r#"value="on""#) && gmail.contains(r#"aria-checked="false""#));
    assert!(row_of(&html, "google-docs").contains(r#"aria-checked="true""#));
}

#[test]
fn the_page_is_drawn_in_korean_with_a_korean_for_every_word() {
    let (html, missing) = drawn_in(true, || page(&url(""), &signed_in()));
    assert!(missing.is_empty(), "Missing translations: {missing:?}");
    assert!(
        html.contains("메일을 검색하고 읽습니다."),
        "the harness's line, in Korean"
    );
    assert!(html.contains("Sid에서 로그인됨"));
    assert!(html.contains("연결됨 · you@example.com"));
    assert!(html.contains("8개 연결됨"));
}

/// Signed in to nothing, with a server at Linear's address that runs may not use, and one added by
/// its own address.
fn with_servers() -> PageSnapshot {
    let mut snap = signed_in();
    let server =
        |id: &str, title: &str, endpoint: &str, enabled: bool| crate::private_data::Summary {
            id: id.into(),
            kind: crate::private_data::RecordKind::Mcp,
            title: title.into(),
            detail: "HTTP · Signed in · Enabled".into(),
            tools: vec!["list_issues".into()],
            tool_details: Default::default(),
            enabled,
            address: None,
            warning: None,
            older_sync_version: false,
            code: false,
            endpoint: Some(endpoint.into()),
        };
    snap.private_rows = vec![
        server(
            "AAAAAAAAAAAAAAAAAAAAAA",
            "Linear",
            "https://mcp.linear.app/mcp",
            false,
        ),
        server(
            "BBBBBBBBBBBBBBBBBBBBBB",
            "Team tools",
            "https://tools.example/mcp",
            true,
        ),
    ];
    snap
}

#[test]
fn a_catalog_app_connects_and_a_connected_one_is_switched_and_disconnected() {
    let (html, _) = drawn_in(false, || page(&url("show=developer"), &with_servers()));
    let sentry = row_of(&html, "sentry");
    assert!(sentry.contains("Not connected"));
    assert!(sentry.contains("sid://settings/apply/connect-app?back=connected-apps"));
    let (html, _) = drawn_in(false, || page(&url("show=work"), &with_servers()));
    let linear = row_with(&html, "record", "AAAAAAAAAAAAAAAAAAAAAA");
    assert!(linear.contains(">Connected<"));
    assert!(linear.contains("sid://settings/apply/connect-server?back=connected-apps"));
    assert!(
        linear.contains(r#"aria-checked="false""#),
        "the server is turned off"
    );
    assert!(html.contains("sid://settings/apply/connect-remove?back=connected-apps"));
}

#[test]
fn the_servers_added_by_address_are_listed_apart_from_the_catalogs() {
    let snap = with_servers();
    let (html, _) = drawn_in(false, || super::super::connections::apps(&url(""), &snap));
    assert!(html.contains("Your servers"));
    assert!(html.contains("<strong>Team tools</strong>"));
    assert!(
        !html.contains("<strong>Linear</strong><span class=\"detail\">HTTP"),
        "Linear's server is its app's row"
    );
    let (korean, missing) = drawn_in(true, || super::super::connections::apps(&url(""), &snap));
    assert!(missing.is_empty(), "Missing translations: {missing:?}");
    assert!(korean.contains("이슈, 프로젝트, 사이클을 다룹니다."));
}
