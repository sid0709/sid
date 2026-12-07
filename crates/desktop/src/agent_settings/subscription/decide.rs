//! The decision model of the harness (`sid_harness::ports::Decider`) on the plan: the router's
//! questions and the checks of the screen, put to a quick model of the plan in words, and its
//! answer read as the probabilities the harness expects.
//!
//! The Decisions API of OpenRouter and OpenAI gives probabilities from the model's own scores.
//! A plan has none to give, so these are what the model says it is sure of.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use serde_json::Value;
use sid_harness::{
    model::parse_json,
    ports::{
        Answer, Decider, Decision, Error, ErrorKind, Message, Model, ModelRequest, Part, Question,
        QuestionKind, Role, Verdicts,
    },
};

use super::{Subscription, model::CliModel};

/// How long the router may take. A program has to start for each call, so this is longer than
/// the few seconds the router has on a key, and the run waits for it before it starts.
const ROUTE_LIMIT: Duration = Duration::from_secs(25);
/// How long a check of the screen may take.
const CHECK_LIMIT: Duration = Duration::from_secs(60);

const INSTRUCTIONS: &str = "You are a decision model. You are shown a state (text and pictures) and some questions about it. \
You write no prose. Reply with only a JSON object, and nothing before or after it:\n\
{\"answers\": {\"<question key>\": <answer>, ...}}\n\
For a yes/no question the answer is {\"probability\": p}, where p is a number from 0 to 1: how likely the answer is yes.\n\
For a choice question the answer is {\"choice\": \"<option key>\", \"probabilities\": {\"<option key>\": p, ...}}, \
one probability for each option, adding up to 1, and the choice is the likeliest option.\n\
Answer every question, and use the keys exactly as they are written.";

pub(crate) struct CliDecider {
    model: CliModel,
}

impl CliDecider {
    /// A decision model of the plan: `id` is the settings' model for the checks, and the plan's
    /// quick model when it is blank.
    pub(crate) fn new(subscription: Subscription, id: &str) -> Self {
        Self::within(subscription, id, CHECK_LIMIT)
    }

    /// The same for the router, which is given less time.
    pub(crate) fn routing(subscription: Subscription, id: &str) -> Self {
        Self {
            model: CliModel::quick(subscription, id, "none", ROUTE_LIMIT).once_only(),
        }
    }

    fn within(subscription: Subscription, id: &str, limit: Duration) -> Self {
        Self {
            model: CliModel::quick(subscription, id, "none", limit),
        }
    }

    #[cfg(test)]
    fn with_model(model: CliModel) -> Self {
        Self { model }
    }
}

impl Decider for CliDecider {
    fn name(&self) -> &str {
        self.model.name()
    }

    fn decide(&self, decision: Decision) -> Result<Verdicts, Error> {
        let started = Instant::now();
        let response = self.model.complete(request(&decision))?;
        Ok(Verdicts {
            model: response.model,
            answers: read(&decision.questions, &response.content)?,
            usage: response.usage,
            latency: started.elapsed(),
            attempts: response.attempts,
        })
    }
}

/// The state and the questions as one message.
fn request(decision: &Decision) -> ModelRequest {
    let mut text = String::from("State:\n");
    let mut images = Vec::new();
    for part in &decision.state {
        match part {
            Part::Text(part) => {
                text.push_str(part);
                text.push('\n');
            }
            Part::Image(url) => {
                images.push(url.clone());
                text.push_str(&format!("[picture {}]\n", images.len()));
            }
        }
    }
    text.push_str("\nQuestions:\n");
    for (key, question) in &decision.questions {
        text.push_str(&describe(key, question));
    }
    ModelRequest {
        messages: vec![
            Message {
                role: Role::System,
                text: INSTRUCTIONS.into(),
                cache: true,
                ..Message::default()
            },
            Message {
                role: Role::User,
                text,
                images,
                ..Message::default()
            },
        ],
        ..ModelRequest::default()
    }
}

fn describe(key: &str, question: &Question) -> String {
    let mut line = match question.kind {
        QuestionKind::YesNo => format!("- {key} (yes/no): {}\n", question.instructions),
        QuestionKind::Choice => format!("- {key} (choice): {}\n", question.instructions),
    };
    for (option, meaning) in &question.options {
        line.push_str(&format!("    option {option}: {meaning}\n"));
    }
    line
}

/// Reads the answers out of what the model wrote. A question it left out has no answer, which
/// the harness takes as not decided.
fn read(
    questions: &BTreeMap<String, Question>,
    content: &str,
) -> Result<BTreeMap<String, Answer>, Error> {
    let value: Value = parse_json(content).map_err(|why| {
        Error::new(
            ErrorKind::Server,
            format!("the decision answer could not be read: {why}"),
        )
    })?;
    let Some(given) = value["answers"].as_object() else {
        return Err(Error::new(
            ErrorKind::Server,
            "the decision answer has no answers",
        ));
    };
    let chance = |value: &Value| value.as_f64().map(|p| p.clamp(0.0, 1.0));
    let mut answers = BTreeMap::new();
    for (key, question) in questions {
        let Some(given) = given.get(key) else {
            continue;
        };
        let answer = match question.kind {
            QuestionKind::YesNo => Answer {
                probability: chance(&given["probability"]).or_else(|| chance(given)),
                ..Answer::default()
            },
            QuestionKind::Choice => {
                let weights: BTreeMap<String, f64> = given["probabilities"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(option, _)| question.options.contains_key(*option))
                    .filter_map(|(option, weight)| Some((option.clone(), chance(weight)?)))
                    .collect();
                let named = given["choice"]
                    .as_str()
                    .filter(|choice| question.options.contains_key(*choice))
                    .map(str::to_owned);
                let likeliest = weights
                    .iter()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .map(|(option, _)| option.clone());
                Answer {
                    choice: named.or(likeliest),
                    probabilities: weights,
                    ..Answer::default()
                }
            }
        };
        answers.insert(key.clone(), answer);
    }
    Ok(answers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn questions() -> BTreeMap<String, Question> {
        BTreeMap::from([
            (
                "complete".into(),
                Question::yes_no("Is the answer complete?"),
            ),
            (
                "route".into(),
                Question::choice(
                    "Where does this go?",
                    BTreeMap::from([
                        ("talk".into(), "answer in words".into()),
                        ("browse".into(), "open a page".into()),
                    ]),
                ),
            ),
        ])
    }

    #[test]
    fn the_questions_and_the_state_are_one_message_with_the_pictures_beside_it() {
        let decision = Decision {
            state: vec![
                Part::Text("The page shows a form.".into()),
                Part::Image("data:image/png;base64,AAAA".into()),
            ],
            questions: questions(),
            rule: "review",
        };
        let asked = request(&decision);
        assert_eq!(asked.messages[0].role, Role::System);
        let user = &asked.messages[1];
        assert_eq!(user.images, ["data:image/png;base64,AAAA"]);
        assert!(user.text.contains("The page shows a form.\n[picture 1]"));
        assert!(
            user.text
                .contains("- complete (yes/no): Is the answer complete?")
        );
        assert!(user.text.contains("- route (choice): Where does this go?"));
        assert!(user.text.contains("    option browse: open a page"));
    }

    #[test]
    fn the_answers_are_read_as_chances_and_choices() {
        let said = r#"Sure.
```json
{"answers": {"complete": {"probability": 0.8}, "route": {"choice": "talk", "probabilities": {"talk": 0.7, "browse": 0.3, "other": 1}}}}
```"#;
        let answers = read(&questions(), said).unwrap();
        assert_eq!(answers["complete"].probability, Some(0.8));
        assert_eq!(answers["route"].choice.as_deref(), Some("talk"));
        assert_eq!(
            answers["route"].probabilities.len(),
            2,
            "an option nobody asked about is dropped"
        );
        assert_eq!(answers["route"].probabilities["browse"], 0.3);
    }

    #[test]
    fn a_choice_that_names_no_option_falls_to_the_likeliest_and_a_chance_is_kept_in_range() {
        let said = r#"{"answers": {"complete": 7, "route": {"choice": "elsewhere", "probabilities": {"talk": 0.2, "browse": 0.8}}}}"#;
        let answers = read(&questions(), said).unwrap();
        assert_eq!(answers["complete"].probability, Some(1.0));
        assert_eq!(answers["route"].choice.as_deref(), Some("browse"));
    }

    #[test]
    fn a_question_left_out_has_no_answer_and_a_reply_without_answers_is_an_error() {
        let answers = read(
            &questions(),
            r#"{"answers": {"complete": {"probability": 0.1}}}"#,
        )
        .unwrap();
        assert!(answers.contains_key("complete") && !answers.contains_key("route"));
        assert!(read(&questions(), "I cannot say.").is_err());
        let error = read(&questions(), r#"{"nothing": 1}"#).err().unwrap();
        assert!(error.message.contains("no answers"));
    }

    #[cfg(unix)]
    #[test]
    fn a_decision_goes_through_the_program_and_comes_back_as_verdicts() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("claude");
        fs::write(
            &program,
            "#!/bin/sh\ncat > /dev/null\nprintf '%s\\n' '{\"type\":\"result\",\"is_error\":false,\"result\":\"{\\\"answers\\\":{\\\"complete\\\":{\\\"probability\\\":0.9}}}\",\"usage\":{\"input_tokens\":3,\"output_tokens\":4}}'\n",
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let model = CliModel::quick(Subscription::Claude, "", "none", Duration::from_secs(30))
            .with_program(&program);
        let decider = CliDecider::with_model(model);
        assert_eq!(decider.name(), "haiku");
        let verdicts = decider
            .decide(Decision {
                state: vec![Part::Text("State".into())],
                questions: BTreeMap::from([("complete".into(), Question::yes_no("Complete?"))]),
                rule: "answer_complete",
            })
            .unwrap();
        assert_eq!(verdicts.yes("complete"), Some(0.9));
        assert_eq!(verdicts.usage.output_tokens, 4);
    }
}
