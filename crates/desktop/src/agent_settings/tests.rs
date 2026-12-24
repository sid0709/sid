use super::*;

#[test]
fn changes_are_counted_and_reach_the_disk() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let before = hub.revision();
    hub.change(|settings| settings.quick = String::new());
    assert_eq!(hub.revision(), before);
    hub.change(|settings| settings.quick = "a/quick".into());
    assert_eq!(hub.revision(), before + 1);
    hub.flush();
    let kept = AgentSettings::load(&temp.path().join("agent.json"))
        .unwrap()
        .unwrap();
    assert_eq!(kept.quick, "a/quick");
}

#[test]
fn a_chosen_plan_carries_the_agent_unless_a_server_of_their_own_is_set() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let carried_by = |hub: &AgentHub| hub.provider().ok().and_then(|found| found.subscription());
    assert_eq!(carried_by(&hub), None, "no plan is chosen");
    hub.change(|settings| settings.subscription = "claude".into());
    assert_eq!(carried_by(&hub), Some(Subscription::Claude));
    hub.change(|settings| settings.subscription = "grok".into());
    assert_eq!(carried_by(&hub), None, "a plan Sid does not know is none");
    hub.change(|settings| {
        settings.subscription = "chatgpt".into();
        settings.local_server = "http://localhost:11434/v1".into();
    });
    assert_eq!(carried_by(&hub), None, "their own server takes every call");
    hub.change(|settings| settings.local_server = String::new());
    model_key::keep(
        Some("sk-test-key-1234"),
        KeyProvider::OpenAi,
        &hub.env_file(),
    )
    .unwrap();
    assert_eq!(
        carried_by(&hub),
        Some(Subscription::ChatGpt),
        "a plan comes before a key"
    );
    hub.change(|settings| settings.subscription = String::new());
    assert_eq!(carried_by(&hub), None);
    assert!(hub.provider().is_ok(), "the key carries it again");
}

#[test]
fn openais_key_alone_drives_with_openais_model_unless_the_person_chose_one() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let keep = |provider, key| model_key::keep(Some(key), provider, &hub.env_file()).unwrap();
    keep(KeyProvider::OpenAi, "sk-test-key-1234");
    hub.suit_key();
    assert_eq!(hub.settings().driving, OPENAI_AGENT_MODEL);
    hub.change(|settings| settings.driving = "openai/gpt-x".into());
    hub.suit_key();
    assert_eq!(hub.settings().driving, "openai/gpt-x");
    // OpenRouter's key comes before OpenAI's, and runs the default.
    hub.change(|settings| settings.driving = DEFAULT_AGENT_MODEL.into());
    keep(KeyProvider::OpenRouter, "sk-or-v1-abcdefbeef");
    hub.suit_key();
    assert_eq!(hub.settings().driving, DEFAULT_AGENT_MODEL);
}

#[test]
fn a_plan_that_carries_the_agent_has_the_key_kept_beside_it_for_the_checks() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    assert_eq!(hub.plan(), None);
    hub.change(|settings| settings.subscription = "claude".into());
    assert_eq!(hub.plan(), Some(Subscription::Claude));
    model_key::keep(
        Some("sk-or-v1-abcdefbeef"),
        KeyProvider::OpenRouter,
        &hub.env_file(),
    )
    .unwrap();
    let provider = hub.provider().unwrap();
    assert_eq!(
        provider.subscription(),
        Some(Subscription::Claude),
        "the plan still runs the models"
    );
    assert_eq!(
        provider.keyed().map(|keyed| keyed.provider),
        Some(KeyProvider::OpenRouter),
        "the key is there for the checks of the screen"
    );
    // A server of their own takes every call: neither a plan nor a key beside it.
    hub.change(|settings| settings.local_server = "http://localhost:11434/v1".into());
    assert_eq!(hub.plan(), None);
    assert!(hub.provider().unwrap().keyed().is_none());
    hub.change(|settings| settings.local_server = String::new());
    // Stopped, the key carries the agent and no plan is left.
    hub.change(|settings| settings.subscription = String::new());
    assert_eq!(hub.plan(), None);
    let provider = hub.provider().unwrap();
    assert_eq!(provider.subscription(), None);
    assert!(provider.keyed().is_none());
}

#[test]
fn the_plans_are_not_known_until_their_programs_have_been_asked() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let plans = hub.plans();
    assert_eq!(plans.len(), Subscription::ALL.len());
    assert!(
        plans
            .iter()
            .all(|(_, status)| *status == PlanStatus::Checking)
    );
}

#[test]
fn removing_a_key_tells_the_page_that_asked() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    model_key::keep(
        Some("sk-test-key-1234"),
        KeyProvider::OpenAi,
        &hub.env_file(),
    )
    .unwrap();
    assert_eq!(hub.keys().in_use(), Some(KeyProvider::OpenAi));
    hub.remove_key(KeyProvider::OpenAi, "r1".into());
    let result = hub.key_result().unwrap();
    assert!(result.ok);
    assert_eq!(result.request, "r1");
    assert_eq!(
        result.message,
        "The OpenAI key was removed from this computer."
    );
    assert_eq!(hub.keys().in_use(), None);
}

#[test]
fn keys_lent_by_another_sid_are_read_and_never_written() {
    let temp = tempfile::tempdir().unwrap();
    let theirs = temp.path().join("theirs");
    let file = theirs.join(".env");
    model_key::keep(Some("sk-theirs-1234"), KeyProvider::OpenRouter, &file).unwrap();
    let own = temp.path().join("bench");
    std::fs::create_dir_all(&own).unwrap();
    let hub = AgentHub::start(&own, AgentSettings::default()).unwrap();
    assert_eq!(hub.keys().in_use(), None, "it has no key of its own");
    hub.lend_keys(&theirs);
    assert_eq!(hub.keys().in_use(), Some(KeyProvider::OpenRouter));
    let before = std::fs::read_to_string(&file).unwrap();
    model_key::keep(Some("sk-own-5678"), KeyProvider::OpenAi, &hub.env_file()).unwrap();
    assert_eq!(
        hub.keys().in_use(),
        Some(KeyProvider::OpenAi),
        "one saved here comes first"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn opening_moves_an_earlier_sids_keys_into_the_credential_store() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("agent.json"), "{}").unwrap();
    model_key::keep(
        Some("sk-or-v1-abcdefbeef"),
        KeyProvider::OpenRouter,
        &temp.path().join(".env"),
    )
    .unwrap();
    let hub = AgentHub::open(temp.path(), 0).unwrap();
    assert_eq!(std::fs::read_to_string(hub.env_file()).unwrap(), "");
    assert_eq!(
        hub.keys().get(KeyProvider::OpenRouter),
        Some("sk-or-v1-abcdefbeef")
    );
    // The person's own Sid lends a benchmark's what it keeps in the store, not only in a file.
    let bench = tempfile::tempdir().unwrap();
    let other = AgentHub::start(bench.path(), AgentSettings::default()).unwrap();
    other.lend_keys(temp.path());
    assert_eq!(other.keys().in_use(), Some(KeyProvider::OpenRouter));
}
