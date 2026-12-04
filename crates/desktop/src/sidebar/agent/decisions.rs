use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sid_harness::{
    change,
    openrouter::{Transport, UreqTransport},
    ports::{Answer, Decider, Decision, Error, ErrorKind, Part, QuestionKind, Usage, Verdicts},
};

use crate::sidebar::settings::{Provider, ProviderConfig};

pub(super) struct Decisions<'a> {
    provider: &'a ProviderConfig,
    model: &'a str,
    timeout: Duration,
}

pub(super) struct Checks {
    provider: ProviderConfig,
    model: String,
}

impl Checks {
    pub(super) fn new(provider: ProviderConfig, model: String) -> Self {
        Self { provider, model }
    }
}

impl Decider for Checks {
    fn name(&self) -> &str {
        &self.model
    }

    fn decide(&self, decision: Decision) -> Result<Verdicts, Error> {
        Decisions::new(&self.provider, &self.model, 16).decide(decision)
    }
}

impl<'a> Decisions<'a> {
    pub(super) fn new(provider: &'a ProviderConfig, model: &'a str, timeout: u64) -> Self {
        let model = if model.is_empty() {
            match provider.provider {
                Provider::OpenRouter => "~typesafe/jev-latest",
                Provider::OpenAi => "gpt-6-luna",
            }
        } else {
            model
        };
        Self {
            provider,
            model,
            timeout: Duration::from_secs(timeout),
        }
    }
}

impl Decider for Decisions<'_> {
    fn name(&self) -> &str {
        self.model
    }

    fn decide(&self, decision: Decision) -> Result<Verdicts, Error> {
        let openrouter = self.provider.provider == Provider::OpenRouter;
        let url = if openrouter {
            "https://openrouter.ai/api/alpha/decisions"
        } else {
            "https://api.openai.com/v1/decisions"
        };
        let payload = body(&decision, self.model, openrouter);
        let started = Instant::now();
        let answer = UreqTransport::with_timeout(self.timeout).post(
            url,
            &self.provider.bearer(),
            payload.to_string().as_bytes(),
        )?;
        if !(200..300).contains(&answer.status) {
            let kind = match answer.status {
                429 => ErrorKind::RateLimited,
                500..=599 => ErrorKind::Server,
                _ => ErrorKind::BadRequest,
            };
            return Err(Error::new(
                kind,
                format!("Decision provider returned HTTP {}.", answer.status),
            ));
        }
        let value: Value = serde_json::from_str(&answer.body).map_err(|_| {
            Error::new(
                ErrorKind::Server,
                "The decision model returned invalid JSON.",
            )
        })?;
        let mut answers = decode(&value["answers"], openrouter)?;
        answers.retain(|key, answer| {
            decision
                .questions
                .get(key)
                .is_some_and(|question| match question.kind {
                    QuestionKind::YesNo => answer.probability.is_some(),
                    QuestionKind::Choice => answer
                        .choice
                        .as_ref()
                        .is_some_and(|choice| question.options.contains_key(choice)),
                })
        });
        let usage = &value["usage"];
        Ok(Verdicts {
            answers,
            model: value["model"].as_str().unwrap_or(self.model).into(),
            usage: Usage {
                input_tokens: usage["input_tokens"].as_u64().unwrap_or(0),
                output_tokens: usage["output_tokens"].as_u64().unwrap_or(0),
                cached_tokens: usage["input_tokens_details"]["cached_tokens"]
                    .as_u64()
                    .unwrap_or(0),
                cost: usage["cost"].as_f64().unwrap_or(0.0),
                ..Usage::default()
            },
            latency: started.elapsed(),
            attempts: 1,
        })
    }
}

fn body(decision: &Decision, model: &str, openrouter: bool) -> Value {
    let state: Vec<Value> = decision
        .state
        .iter()
        .map(|part| match (part, openrouter) {
            (Part::Text(text), true) => json!({"type": "text", "text": text}),
            (Part::Text(text), false) => json!({"type": "input_text", "text": text}),
            (Part::Image(url), true) => {
                json!({"type": "image_url", "image_url": {"url": change::fitted(url, 1200)}})
            }
            (Part::Image(url), false) => {
                json!({"type": "input_image", "image_url": change::fitted(url, 1200)})
            }
        })
        .collect();
    if openrouter {
        let questions: serde_json::Map<_, _> = decision.questions.iter().map(|(key, q)| {
            (key.to_string(), match q.kind {
                QuestionKind::YesNo => json!({"type":"noul","instructions":q.instructions,"criteria":{"true":"yes","false":"no"}}),
                QuestionKind::Choice => json!({"type":"choice","instructions":q.instructions,"criteria":q.options}),
            })
        }).collect();
        json!({"model":model,"state":state,"questions":questions})
    } else {
        let questions: Vec<_> = decision.questions.iter().map(|(key, q)| match q.kind {
            QuestionKind::YesNo => json!({"type":"predicate","name":key,"instructions":q.instructions}),
            QuestionKind::Choice => {
                let choices: Vec<_> = q.options.iter().map(|(value, description)| json!({"value":value,"description":description})).collect();
                json!({"type":"choice","name":key,"instructions":q.instructions,"choices":choices})
            }
        }).collect();
        json!({"model":model,"input":[{"role":"user","content":state}],"questions":questions})
    }
}

fn decode(
    value: &Value,
    openrouter: bool,
) -> Result<std::collections::BTreeMap<String, Answer>, Error> {
    let invalid = || Error::new(ErrorKind::Server, "The decision model returned no answers.");
    if openrouter {
        Ok(value
            .as_object()
            .ok_or_else(invalid)?
            .iter()
            .map(|(key, value)| (key.clone(), read_answer(value)))
            .collect())
    } else {
        Ok(value
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .filter_map(|value| {
                if value["type"] == "refusal" {
                    return None;
                }
                Some((value["name"].as_str()?.into(), read_answer(value)))
            })
            .collect())
    }
}

fn read_answer(value: &Value) -> Answer {
    let probabilities = &value["probabilities"];
    let valid = |value: &Value| value.as_f64().filter(|score| (0.0..=1.0).contains(score));
    let probabilities = if let Some(object) = probabilities.as_object() {
        object
            .iter()
            .filter_map(|(key, value)| Some((key.clone(), valid(value)?)))
            .collect()
    } else {
        probabilities
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                Some((
                    entry["value"].as_str()?.into(),
                    valid(&entry["probability"])?,
                ))
            })
            .collect()
    };
    Answer {
        probability: valid(&value["noul"]).or_else(|| valid(&value["probability"])),
        choice: value["choice"].as_str().map(str::to_owned),
        probabilities,
    }
}
