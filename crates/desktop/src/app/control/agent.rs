//! The agent through the control socket, in debug mode (Settings > Command Line > Debug mode: let these programs run
//! the agent): a program the person allowed starts the agent in the panel of Sid's front window with a request of its
//! own, as if the person typed it, reads how the run stands, answers its questions, goes on or stops it, and saves its
//! logs (`sid agent`, docs/debug-relay.md). It is for running a task that failed again and reading why, instead of
//! guessing; the chat says when a run came this way, and private windows stay out of reach.

use std::path::PathBuf;

use gpui::App;
use serde_json::Value;
use sid_harness::mission::{AskAnswer, AskId, Intent};

use super::{ControlHub, requests::front_window};

type Reply = Box<dyn FnOnce(Result<Value, String>) + Send>;

/// What a program is told while debug mode is off.
pub(crate) const OFF: &str = "Debug mode is off: turn on Settings > Command Line > Debug mode: let these programs run the agent.";

/// Answers `agent.run`, `agent.state`, `agent.say`, `agent.answer`, `agent.skip`, `agent.continue`, `agent.stop` and
/// `agent.logs`.
pub(super) fn handle(method: &str, params: Value, reply: Reply, cx: &mut App) {
    if !cx.global::<ControlHub>().agent_enabled() {
        return reply(Err(OFF.into()));
    }
    let Some(handle) = front_window(cx, false) else {
        return reply(Err(
            "No regular Sid window is open: open one, then try again.".into(),
        ));
    };
    if method == "agent.logs" {
        let out = params["out"].as_str().map(PathBuf::from);
        let _ = handle.update(cx, move |browser, _, cx| browser.relay_logs(out, reply, cx));
        return;
    }
    let intent = match method {
        "agent.say" => words(&params, "text").map(|text| Intent::Type { text }),
        "agent.answer" => ask(&params).and_then(|ask| {
            words(&params, "text").map(|text| Intent::Answer {
                ask,
                answer: AskAnswer::Text { text },
            })
        }),
        "agent.skip" => ask(&params).map(|ask| Intent::Skip { ask }),
        "agent.continue" => Ok(Intent::Continue),
        "agent.stop" => Ok(Intent::Stop),
        _ => Err(String::new()),
    };
    let result = handle.update(cx, |browser, window, cx| match (method, intent) {
        ("agent.run", _) => words(&params, "text").and_then(|text| {
            let url = params["url"].as_str().map(str::to_owned);
            browser.relay_run(text, url, window, cx)
        }),
        ("agent.state", _) => Ok(browser.relay_state(cx)),
        (_, Ok(intent)) => browser.relay_intent(intent, cx),
        (_, Err(why)) if !why.is_empty() => Err(why),
        _ => Err(format!("Sid has no command {method}.")),
    });
    reply(
        result
            .map_err(|_| "The window closed.".to_owned())
            .and_then(|answer| answer),
    );
}

/// The words of `key`, not empty.
fn words(params: &Value, key: &str) -> Result<String, String> {
    params[key]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("Give the {key}."))
}

/// A question of the run, as `agent.state` names it: its leg and its id (`"2:q1"`, or `{"leg": 2, "id": "q1"}`).
fn ask(params: &Value) -> Result<AskId, String> {
    let named = &params["ask"];
    if let (Some(leg), Some(id)) = (named["leg"].as_u64(), named["id"].as_str()) {
        return Ok(AskId {
            leg: leg as u32,
            id: id.to_owned(),
        });
    }
    named
        .as_str()
        .and_then(|text| text.split_once(':'))
        .and_then(|(leg, id)| {
            Some(AskId {
                leg: leg.trim().parse().ok()?,
                id: id.trim().to_owned(),
            })
        })
        .filter(|ask| !ask.id.is_empty())
        .ok_or_else(|| "Name the question as agent state shows it: its leg and id, as 2:q1.".into())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::ask;

    #[test]
    fn a_question_is_named_by_its_leg_and_id_either_way() {
        let by_words = ask(&json!({"ask": "2:q1"})).unwrap();
        assert_eq!((by_words.leg, by_words.id.as_str()), (2, "q1"));
        let by_fields = ask(&json!({"ask": {"leg": 3, "id": "a"}})).unwrap();
        assert_eq!((by_fields.leg, by_fields.id.as_str()), (3, "a"));
        assert!(ask(&json!({"ask": "q1"})).is_err());
        assert!(ask(&json!({})).is_err());
    }
}
