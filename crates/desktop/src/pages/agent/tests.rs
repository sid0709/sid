use super::*;

fn fields<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> String + 'a {
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
            .unwrap_or_default()
    }
}

#[test]
fn the_page_changes_only_the_models_it_names() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let apply = |name: &str, pairs: &[(&str, &str)]| change(&hub, name, &fields(pairs));
    assert!(
        apply(
            "model",
            &[("role", "quick"), ("value", "openai/gpt-6-mini")]
        )
        .is_some()
    );
    assert!(
        apply(
            "model",
            &[("role", "captcha"), ("value", "google/gemini-4-neon")]
        )
        .is_some()
    );
    assert!(apply("model", &[("role", "deep"), ("value", "a b")]).is_none());
    assert!(apply("model", &[("role", "driving"), ("value", "")]).is_none());
    assert!(apply("model", &[("role", "other"), ("value", "x/y")]).is_none());
    assert!(
        apply(
            "text",
            &[("field", "decider"), ("value", "~typesafe/jev-latest")]
        )
        .is_some()
    );
    assert!(apply("text", &[("field", "search"), ("value", "line\nbreak")]).is_none());
    assert!(apply("theme", &[]).is_none());
    let settings = hub.settings();
    assert_eq!(settings.quick, "openai/gpt-6-mini");
    assert_eq!(settings.captcha, "google/gemini-4-neon");
    assert_eq!(settings.decider, "~typesafe/jev-latest");
    assert_eq!(settings.deep, "");
    assert!(apply("model", &[("role", "quick"), ("value", "")]).is_some());
    assert_eq!(hub.settings().quick, "");
}

#[test]
fn the_driving_models_thinking_is_off_until_it_is_turned_on() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let apply = |value: &str| change(&hub, "thinking", &fields(&[("value", value)]));
    assert!(!hub.settings().thinking);
    assert!(apply("on").is_some());
    assert!(hub.settings().thinking);
    assert!(apply("yes").is_none());
    assert!(hub.settings().thinking, "an unknown word changes nothing");
    assert!(apply("off").is_some());
    assert!(!hub.settings().thinking);
}

#[test]
fn the_page_chooses_a_plan_only_among_those_it_knows() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let apply = |value: &str| change(&hub, "subscription", &fields(&[("value", value)]));
    assert!(apply("claude").is_some());
    assert_eq!(hub.settings().subscription, "claude");
    assert!(apply("grok").is_none());
    assert_eq!(
        hub.settings().subscription,
        "claude",
        "an unknown plan changes nothing"
    );
    assert!(apply(" chatgpt ").is_some());
    assert_eq!(hub.settings().subscription, "chatgpt");
    assert!(apply("").is_some());
    assert_eq!(hub.settings().subscription, "");
}

#[test]
fn the_page_tells_what_each_plan_said_and_which_one_carries_the_agent() {
    let view = AgentView {
        subscription: Some(Subscription::Claude),
        plans: vec![
            (
                Subscription::Claude,
                PlanStatus::Ready(Login::Plan(Some("Max".into()))),
            ),
            (Subscription::ChatGpt, PlanStatus::SignedOut),
        ],
        ..AgentView::default()
    };
    let plans = view.json()["plans"].clone();
    assert_eq!(plans["chosen"], "claude");
    assert_eq!(plans["server"], false);
    assert_eq!(plans["items"][0]["key"], "claude");
    assert_eq!(plans["items"][0]["status"], "ready");
    assert_eq!(plans["items"][0]["detail"], "Signed in with Claude Max.");
    assert_eq!(plans["items"][1]["status"], "signedOut");
    assert!(
        plans["items"][1]["detail"]
            .as_str()
            .unwrap()
            .contains("codex login")
    );
    assert_eq!(
        view.key_status(),
        "The agent runs on your Claude plan. A key is used when you stop using the plan."
    );
    let served = AgentView {
        server: true,
        ..view
    };
    assert_eq!(
        served.json()["plans"]["chosen"],
        Value::Null,
        "a server of their own takes every call, so no plan carries the agent"
    );
    assert!(!served.key_status().contains("plan"));
}

#[test]
fn the_page_keeps_an_effort_only_when_the_plan_takes_it() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let apply = |value: &str| change(&hub, "effort", &fields(&[("value", value)]));
    // With no plan there is no effort to choose.
    assert!(apply("high").is_none());
    hub.change(|settings| settings.subscription = "claude".into());
    assert!(apply("xhigh").is_some());
    assert_eq!(hub.settings().effort, "xhigh");
    assert!(apply(" max ").is_some());
    assert_eq!(hub.settings().effort, "max");
    // An effort the program does not take changes nothing.
    assert!(apply("ludicrous").is_none());
    assert!(apply("none").is_none());
    assert_eq!(hub.settings().effort, "max");
    // A model server of their own takes every call: no plan carries the agent, so there is no effort to choose.
    hub.change(|settings| settings.local_server = "http://localhost:11434/v1".into());
    assert!(apply("low").is_none());
}

#[test]
fn the_page_tells_what_runs_while_a_plan_carries_the_agent() {
    let plan_view = |driving: &str, effort: &str| AgentView {
        subscription: Some(Subscription::Claude),
        settings: AgentSettings {
            driving: driving.into(),
            effort: effort.into(),
            ..AgentSettings::default()
        },
        ..AgentView::default()
    };
    // The model the settings name is another company's: the plan runs its standard, and says so.
    let plan = plan_view("openai/gpt-6-luna", "high").json()["plan"].clone();
    assert_eq!(plan["vendor"], "anthropic/");
    assert_eq!(plan["driving"], "Sonnet");
    assert!(plan["note"].as_str().unwrap().contains("Sonnet"));
    assert_eq!(plan["reasoning"], "low, medium, high, xhigh, max");
    assert_eq!(plan["effort"]["current"], "high");
    let keys: Vec<_> = plan["effort"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["low", "medium", "high", "xhigh", "max"]);
    assert_eq!(plan["effort"]["items"][3]["label"], "Extra high");
    assert!(
        plan["price"]
            .as_str()
            .unwrap()
            .contains("no price per token")
    );
    // A model of the plan's own company is shown as it is, with nothing to say of it.
    let own = plan_view("anthropic/claude-opus-5.5", "").json()["plan"].clone();
    assert_eq!(own["driving"], "anthropic/claude-opus-5.5");
    assert_eq!(own["note"], "");
    assert_eq!(own["effort"]["current"], "low", "none kept is the least");
    // An effort the program does not take is shown as the least, which is what it is asked for.
    assert_eq!(
        plan_view("openai/gpt-6-luna", "ludicrous").json()["plan"]["effort"]["current"],
        "low"
    );
    // With no plan, or with a server of their own that takes every call, the page shows none of this.
    assert_eq!(AgentView::default().json()["plan"], Value::Null);
    let served = AgentView {
        server: true,
        ..plan_view("openai/gpt-6-luna", "high")
    };
    assert_eq!(served.json()["plan"], Value::Null);
}

#[test]
fn a_key_kept_beside_a_plan_is_said_to_check_the_screen() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    hub.change(|settings| settings.subscription = "claude".into());
    let said = || AgentView::read(&hub, false, true, false).key_status();
    // No key kept: the plan alone, as it was.
    assert_eq!(
        said(),
        "The agent runs on your Claude plan. A key is used when you stop using the plan."
    );
    model_key::keep(
        Some("sk-or-v1-abcdefbeef"),
        KeyProvider::OpenRouter,
        &hub.env_file(),
    )
    .unwrap();
    let said = said();
    assert!(
        said.starts_with("The agent's models run on your Claude plan."),
        "{said}"
    );
    assert!(
        said.contains("OpenRouter key") && said.contains("checks the screen"),
        "{said}"
    );
}

#[test]
fn what_a_plan_is_signed_in_with_is_said_plainly() {
    let said = |status: PlanStatus| plan_detail(Subscription::ChatGpt, &status);
    assert_eq!(said(PlanStatus::Checking), "Looking for Codex…");
    assert!(said(PlanStatus::Missing).contains("Codex was not found"));
    assert_eq!(
        said(PlanStatus::Ready(Login::Plan(None))),
        "Signed in with your ChatGPT plan."
    );
    assert!(said(PlanStatus::Ready(Login::Key)).contains("billed to that key"));
    assert_eq!(
        said(PlanStatus::Failed("it hung".into())),
        "Codex could not be checked: it hung"
    );
}

#[test]
fn the_status_names_the_key_in_use_and_the_one_beside_it() {
    let temp = tempfile::tempdir().unwrap();
    let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
    let view = || AgentView::read(&hub, false, true, false);
    assert_eq!(
        view().key_status(),
        "Not set. The agent runs on your own OpenRouter key, or an OpenAI key: paste one below."
    );
    model_key::keep(
        Some("sk-openai-abcdef1234"),
        KeyProvider::OpenAi,
        &hub.env_file(),
    )
    .unwrap();
    assert_eq!(
        view().key_status(),
        "The agent runs on your OpenAI key, sk-ope…1234."
    );
    model_key::keep(
        Some("sk-or-v1-abcdefbeef"),
        KeyProvider::OpenRouter,
        &hub.env_file(),
    )
    .unwrap();
    let shown = view();
    assert_eq!(
        shown.key_status(),
        "The agent runs on your OpenRouter key, sk-or-…beef. Your OpenAI key, sk-ope…1234, is kept too, and is used if OpenRouter's is removed."
    );
    let json = shown.json().to_string();
    assert!(!json.contains("abcdef"), "a key reached the page: {json}");
    assert_eq!(shown.json()["key"]["inUse"], "openrouter");
    assert_eq!(
        shown.json()["key"]["kept"],
        serde_json::json!(["openrouter", "openai"])
    );
}
