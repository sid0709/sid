//! The model list and the settings changes a posted form asks for.

use super::*;

/// The list, with the models only when the page has an older version of it.
pub(super) fn catalog_json(hub: &AgentHub, known: &str) -> Value {
    let catalog = hub.catalog();
    let mut answer = json!({
        "version": catalog.version,
        "loading": catalog.loading,
        "failure": catalog.failure,
        "count": catalog.models.len(),
    });
    if known.parse::<u64>().ok() != Some(catalog.version) {
        answer["models"] = json!(catalog.models.as_ref());
    }
    answer
}

/// A model id as chosen from the list or typed: no spaces, and only the marks ids use.
fn valid_model(value: &str) -> bool {
    value.len() <= MAX_TEXT
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_./:@~+".contains(&byte))
}

/// What a switch is turned to.
fn turned(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// The settings change a posted form asks for. `None` when it asks for something else.
pub(super) fn change(hub: &AgentHub, name: &str, field: &dyn Fn(&str) -> String) -> Option<()> {
    match name {
        "state" => {}
        "model" => {
            let value = field("value");
            if !valid_model(&value) {
                return None;
            }
            let role = field("role");
            if role == "driving" && value.is_empty() {
                return None;
            }
            let slot: fn(&mut AgentSettings) -> &mut String = match role.as_str() {
                "driving" => |settings| &mut settings.driving,
                "captcha" => |settings| &mut settings.captcha,
                "planning" => |settings| &mut settings.planning,
                "quick" => |settings| &mut settings.quick,
                "deep" => |settings| &mut settings.deep,
                "image" => |settings| &mut settings.image,
                "summary" => |settings| &mut settings.summary,
                _ => return None,
            };
            hub.change(|settings| *slot(settings) = value);
        }
        "effort" => {
            // Only an effort the plan's program takes is kept; with no plan there is none to choose.
            let plan = hub.plan()?;
            let value = field("value");
            let effort = plan
                .efforts()
                .iter()
                .copied()
                .find(|effort| *effort == value.trim())?;
            hub.change(|settings| settings.effort = effort.to_owned());
        }
        "thinking" => {
            let on = turned(&field("value"))?;
            hub.change(|settings| settings.thinking = on);
        }
        "balance" => {
            let show = turned(&field("value"))?;
            hub.change(|settings| settings.show_balance = show);
        }
        "balance-check" => hub.refresh_spend(true, std::time::Duration::ZERO),
        "subscription" => {
            let value = field("value");
            let plan = match value.trim() {
                "" => String::new(),
                chosen => Subscription::from_key(chosen)?.key().to_owned(),
            };
            hub.change(|settings| settings.subscription = plan);
        }
        "text" => {
            let value = field("value");
            if value.len() > MAX_TEXT || value.chars().any(char::is_control) {
                return None;
            }
            match field("field").as_str() {
                "decider" => hub.change(|settings| settings.decider = value),
                "search" => hub.change(|settings| settings.search = value),
                "local_server" => {
                    let value = value.trim().to_owned();
                    if !value.is_empty()
                        && !url::Url::parse(&value)
                            .is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
                    {
                        return None;
                    }
                    hub.change(|settings| settings.local_server = value)
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    Some(())
}
