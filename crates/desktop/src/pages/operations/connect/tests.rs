use super::*;

/// What the page's form of `action` with these fields leads to.
fn effect_of(action: &str, pairs: &[(&str, &str)]) -> Option<Effect> {
    let owned: Vec<(String, String)> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    let field = |name: &str| {
        owned
            .iter()
            .find(|(key, _)| key == name)
            .map_or("", |(_, value)| value.as_str())
    };
    effect(action, &field)
}

#[test]
fn sign_in_opens_the_address_the_harness_gives_the_app() {
    let gmail = sid_harness::skillset::by_name("gmail").unwrap();
    let Some(Effect::SignIn { address, away_from }) =
        effect_of("connect-sign-in", &[("app", "gmail")])
    else {
        panic!("a sign-in");
    };
    assert_eq!(address, gmail.sign_in);
    assert!(address.starts_with(&away_from));
    assert_eq!(
        effect_of("connect-sign-in", &[("app", "nothing")]),
        None,
        "an app the harness does not know"
    );
}

#[test]
fn the_agents_switch_turns_the_apps_skill_off_and_on_as_plugins_does() {
    let mut agent = browser_core::AgentPreferences::default();
    let on_by_default = crate::sidebar::agent::on_by_default("slack");
    assert!(
        agent.skill_on("slack", on_by_default),
        "a skill of a site is on until turned off"
    );
    let Some(Effect::SetSkill { skill, on }) =
        effect_of("connect-agent", &[("app", "slack"), ("value", "off")])
    else {
        panic!("a switch");
    };
    set_skill(&mut agent, &skill, on);
    assert!(!agent.skill_on("slack", on_by_default));
    set_skill(&mut agent, "slack", true);
    assert!(agent.skill_on("slack", on_by_default));
    assert!(
        agent.skills_off.is_empty() && agent.skills.is_empty(),
        "nothing kept for a skill on by default"
    );
}

#[test]
fn a_form_the_page_does_not_send_changes_nothing() {
    assert_eq!(
        effect_of("connect-agent", &[("app", "captcha"), ("value", "off")]),
        None,
        "not an app of the page"
    );
    assert_eq!(
        effect_of("connect-agent", &[("app", "gmail"), ("value", "maybe")]),
        None
    );
    assert_eq!(effect_of("connect-other", &[("app", "gmail")]), None);
}

#[test]
fn a_catalog_app_is_added_as_its_server_and_a_server_is_switched_or_taken_away() {
    let Some(Effect::Connect { title, server, .. }) =
        effect_of("connect-app", &[("app", "linear")])
    else {
        panic!("a connection");
    };
    let Some(Action::SaveMcp(added)) = service(Effect::Connect {
        title,
        server,
        client: None,
    }) else {
        panic!("a server added");
    };
    assert_eq!(added.endpoint(), Some("https://mcp.linear.app/mcp"));
    assert!(added.has_no_token(), "it signs in the way the server asks");
    let switched = effect_of(
        "connect-server",
        &[("record", "AAAAAAAAAAAAAAAAAAAAAA"), ("value", "off")],
    )
    .and_then(service);
    assert!(matches!(
        switched,
        Some(Action::SetMcpEnabled { enabled: false, .. })
    ));
    let removed =
        effect_of("connect-remove", &[("record", "AAAAAAAAAAAAAAAAAAAAAA")]).and_then(service);
    assert!(matches!(removed, Some(Action::RemoveMcp(id)) if id == "AAAAAAAAAAAAAAAAAAAAAA"));
    assert_eq!(
        effect_of("connect-app", &[("app", "notion")]),
        None,
        "Notion is a skill's"
    );
}
