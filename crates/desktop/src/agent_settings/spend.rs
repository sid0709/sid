//! What the OpenRouter key has spent and what money is left for it, in US dollars, as OpenRouter
//! itself counts them: the key's spending and limit (`GET /api/v1/key`) and the account's credit
//! (`GET /api/v1/credits`, which an organization answers only for its management keys). Only the
//! key is sent; nothing else is asked or kept.

use std::{
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;
use zeroize::Zeroizing;

use super::{AgentHub, KeyProvider, lock};

const KEY_URL: &str = "https://openrouter.ai/api/v1/key";
const CREDITS_URL: &str = "https://openrouter.ai/api/v1/credits";
/// OpenRouter's page of what each call cost, for the person to see more.
pub(crate) const ACTIVITY: &str = "https://openrouter.ai/activity";
/// Where credit is bought.
pub(crate) const CREDITS: &str = "https://openrouter.ai/settings/credits";

/// How long what OpenRouter said is shown before it is asked again, while nothing ends.
const FRESH: Duration = Duration::from_secs(120);

/// The key's spending, in dollars.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spend {
    pub today: f64,
    pub week: f64,
    pub month: f64,
    pub total: f64,
    /// What is left of the key's limit; none when the key has no limit.
    pub left: Option<f64>,
    /// The account's credit not yet used; none when OpenRouter does not tell this key.
    pub balance: Option<f64>,
}

impl Spend {
    /// What can still be spent with the key: the account's credit or what is left of the key's
    /// limit, whichever is less; none when OpenRouter tells neither.
    pub(crate) fn remaining(&self) -> Option<f64> {
        match (self.balance, self.left) {
            (Some(balance), Some(left)) => Some(balance.min(left).max(0.)),
            (balance, left) => balance.or(left).map(|amount| amount.max(0.)),
        }
    }
}

/// Why OpenRouter did not say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// It does not take the key.
    Refused,
    /// It could not be reached, or what it answered made no sense.
    Unreachable(String),
}

/// Whether the key can be used, and the money left for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Credit {
    /// Not answered yet.
    #[default]
    Checking,
    /// The key works; the money left, when OpenRouter tells it.
    Available(Option<f64>),
    /// No money is left.
    Empty,
    /// OpenRouter does not take the key.
    Refused,
    Unreachable,
}

/// What OpenRouter last said about the key, when it was asked, and whether it is being asked.
#[derive(Default)]
pub(super) struct Spending {
    /// The key all this is about: another one starts over.
    key: Option<Zeroizing<String>>,
    latest: Option<Spend>,
    failure: Option<Failure>,
    asked: Option<Instant>,
    asking: bool,
}

impl Spending {
    fn credit(&self) -> Credit {
        match (&self.failure, self.latest) {
            (Some(Failure::Refused), _) => Credit::Refused,
            (_, Some(spend)) => match spend.remaining() {
                Some(left) if left <= 0. => Credit::Empty,
                left => Credit::Available(left),
            },
            (Some(Failure::Unreachable(_)), None) => Credit::Unreachable,
            (None, None) => Credit::Checking,
        }
    }

    fn answered(&mut self, answer: Result<Spend, Failure>) {
        match answer {
            Ok(spend) => {
                self.latest = Some(spend);
                self.failure = None;
            }
            Err(failure) => {
                if failure == Failure::Refused {
                    self.latest = None;
                }
                self.failure = Some(failure);
            }
        }
    }
}

impl AgentHub {
    /// What the OpenRouter key has spent, as OpenRouter last said; none without a key or before
    /// it answered.
    pub(crate) fn spend(&self) -> Option<Spend> {
        lock(&self.0.spend).latest
    }

    /// Whether the OpenRouter key can be used, and what is left for it.
    pub(crate) fn credit(&self) -> Credit {
        lock(&self.0.spend).credit()
    }

    /// Asks OpenRouter about the key, after `wait` (OpenRouter counts a call a moment after it
    /// ends): when `force`, when the key changed, or when the last answer is older than two
    /// minutes. Nothing is asked without an OpenRouter key, and what was shown goes with the key.
    pub(crate) fn refresh_spend(&self, force: bool, wait: Duration) {
        let Some(key) = self
            .keys()
            .get(KeyProvider::OpenRouter)
            .map(|key| Zeroizing::new(key.to_owned()))
        else {
            let had = {
                let mut spending = lock(&self.0.spend);
                let had = spending.latest.is_some() || spending.failure.is_some();
                *spending = Spending::default();
                had
            };
            if had {
                self.touch();
            }
            return;
        };
        {
            let mut spending = lock(&self.0.spend);
            if spending.key.as_deref() != Some(&*key) {
                *spending = Spending {
                    key: Some(key.clone()),
                    ..Spending::default()
                };
            }
            let fresh = spending.asked.is_some_and(|asked| asked.elapsed() < FRESH);
            if spending.asking || (!force && fresh) {
                return;
            }
            spending.asking = true;
            spending.asked = Some(Instant::now());
        }
        let hub = self.clone();
        let spawned = thread::Builder::new()
            .name("sid-openrouter-spend".into())
            .spawn(move || {
                thread::sleep(wait);
                let answer = fetch(&key);
                if let Err(Failure::Unreachable(error)) = &answer {
                    eprintln!("Sid: what the OpenRouter key spent: {error}");
                }
                let mut spending = lock(&hub.0.spend);
                // An answer about a key that was changed meanwhile is of no use.
                if spending.key.as_deref() != Some(&*key) {
                    return;
                }
                spending.asking = false;
                spending.answered(answer);
                drop(spending);
                hub.touch();
            });
        if spawned.is_err() {
            lock(&self.0.spend).asking = false;
        }
    }
}

/// Asks OpenRouter what `key` has spent, and the account's credit.
fn fetch(key: &str) -> Result<Spend, Failure> {
    let http: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let authorization = Zeroizing::new(format!("Bearer {key}"));
    let get = |url: &str| -> Result<String, Failure> {
        let mut response = http
            .get(url)
            .header("Authorization", authorization.as_str())
            .header("Cache-Control", "no-cache")
            .call()
            .map_err(|error| {
                Failure::Unreachable(format!("OpenRouter could not be reached ({error})."))
            })?;
        match response.status().as_u16() {
            200..=299 => response.body_mut().read_to_string().map_err(|error| {
                Failure::Unreachable(format!("OpenRouter's answer could not be read ({error})."))
            }),
            401 => Err(Failure::Refused),
            status => Err(Failure::Unreachable(format!(
                "OpenRouter answered {status}."
            ))),
        }
    };
    let mut spend = parse(&get(KEY_URL)?).ok_or_else(|| {
        Failure::Unreachable("OpenRouter's answer had no spending in it.".to_owned())
    })?;
    // Without it, what is left of the key's limit is all that is known.
    spend.balance = get(CREDITS_URL).ok().and_then(|body| parse_balance(&body));
    Ok(spend)
}

/// The account's unused credit: `{"data": {"total_credits": …, "total_usage": …}}`, with what is
/// left of credit that was granted, when there is any.
fn parse_balance(body: &str) -> Option<f64> {
    let root: Value = serde_json::from_str(body).ok()?;
    let data = root.get("data")?;
    let amount = |name: &str| data.get(name).and_then(Value::as_f64);
    let bought = amount("total_credits")? - amount("total_usage")?;
    let granted = amount("grant_credits").unwrap_or(0.) - amount("grant_usage").unwrap_or(0.);
    Some(bought + granted.max(0.))
}

/// The spending in OpenRouter's answer: `{"data": {"usage": …, "usage_daily": …, …}}`.
fn parse(body: &str) -> Option<Spend> {
    let root: Value = serde_json::from_str(body).ok()?;
    let data = root.get("data")?;
    let amount = |name: &str| data.get(name).and_then(Value::as_f64);
    let total = amount("usage")?;
    Some(Spend {
        today: amount("usage_daily").unwrap_or(0.),
        week: amount("usage_weekly").unwrap_or(0.),
        month: amount("usage_monthly").unwrap_or(0.),
        total,
        left: amount("limit_remaining"),
        balance: None,
    })
}

/// An amount of dollars as a person reads it: `$12.34`, `$0.42`, and below a cent the first
/// digits that are not nought (`$0.0042`), so that a small run does not read as nothing.
pub(crate) fn dollars(amount: f64) -> String {
    let amount = amount.max(0.);
    if amount == 0. || amount >= 0.01 {
        return format!("${amount:.2}");
    }
    let text = format!("{amount:.4}");
    let text = text.trim_end_matches('0');
    if text == "0." {
        "<$0.0001".to_owned()
    } else {
        format!("${text}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_with_or_without_a_limit() {
        let body = r#"{"data":{"label":"sk-or-v1-abc","usage":25.5,"usage_daily":0.42,"usage_weekly":3.1,"usage_monthly":12.75,"limit":50,"limit_remaining":24.5}}"#;
        assert_eq!(
            parse(body),
            Some(Spend {
                today: 0.42,
                week: 3.1,
                month: 12.75,
                total: 25.5,
                left: Some(24.5),
                balance: None,
            })
        );
        let unlimited =
            r#"{"data":{"usage":1.0,"usage_daily":0,"limit":null,"limit_remaining":null}}"#;
        let spend = parse(unlimited).unwrap();
        assert_eq!((spend.total, spend.left, spend.week), (1.0, None, 0.));
        assert_eq!(parse(r#"{"error":{"code":401}}"#), None);
        assert_eq!(parse("not json"), None);
    }

    #[test]
    fn the_money_left_is_the_credit_or_the_keys_limit_whichever_is_less() {
        let credits = r#"{"data":{"total_credits":100.5,"total_usage":25.75}}"#;
        assert_eq!(parse_balance(credits), Some(74.75));
        let granted =
            r#"{"data":{"total_credits":0,"total_usage":0,"grant_credits":250,"grant_usage":100}}"#;
        assert_eq!(parse_balance(granted), Some(150.));
        assert_eq!(parse_balance(r#"{"error":{"code":403}}"#), None);
        let spend = |balance, left| Spend {
            balance,
            left,
            ..Spend::default()
        };
        assert_eq!(spend(Some(74.75), Some(24.5)).remaining(), Some(24.5));
        assert_eq!(spend(Some(3.), None).remaining(), Some(3.));
        assert_eq!(spend(None, Some(2.)).remaining(), Some(2.));
        assert_eq!(spend(Some(-0.2), None).remaining(), Some(0.));
        assert_eq!(spend(None, None).remaining(), None);
    }

    #[test]
    fn what_openrouter_said_tells_whether_the_key_can_be_used() {
        let mut spending = Spending::default();
        assert_eq!(spending.credit(), Credit::Checking);
        spending.answered(Err(Failure::Unreachable("offline".into())));
        assert_eq!(spending.credit(), Credit::Unreachable);
        spending.answered(Ok(Spend {
            balance: Some(5.),
            ..Spend::default()
        }));
        assert_eq!(spending.credit(), Credit::Available(Some(5.)));
        // A later answer that did not come leaves the last one standing.
        spending.answered(Err(Failure::Unreachable("offline".into())));
        assert_eq!(spending.credit(), Credit::Available(Some(5.)));
        spending.answered(Ok(Spend {
            balance: Some(0.),
            ..Spend::default()
        }));
        assert_eq!(spending.credit(), Credit::Empty);
        spending.answered(Ok(Spend::default()));
        assert_eq!(spending.credit(), Credit::Available(None));
        spending.answered(Err(Failure::Refused));
        assert_eq!(spending.credit(), Credit::Refused);
    }

    #[test]
    fn dollars_read_as_a_person_reads_them() {
        assert_eq!(dollars(12.345), "$12.35");
        assert_eq!(dollars(0.42), "$0.42");
        assert_eq!(dollars(0.), "$0.00");
        assert_eq!(dollars(0.0042), "$0.0042");
        assert_eq!(dollars(0.00403), "$0.004");
        assert_eq!(dollars(0.00001), "<$0.0001");
        assert_eq!(dollars(-1.), "$0.00");
    }
}
