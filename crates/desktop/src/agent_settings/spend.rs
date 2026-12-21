//! What the OpenRouter key has spent, in US dollars, as OpenRouter itself counts it
//! (`GET /api/v1/key`): today, this week and this month (UTC), all told, and what is left of the
//! key's limit when it has one. Only the key is sent; nothing else is asked or kept.

use std::time::Duration;

use serde_json::Value;
use zeroize::Zeroizing;

const URL: &str = "https://openrouter.ai/api/v1/key";
/// OpenRouter's page of what each call cost, for the person to see more.
pub(crate) const ACTIVITY: &str = "https://openrouter.ai/activity";

/// The key's spending, in dollars.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spend {
    pub today: f64,
    pub week: f64,
    pub month: f64,
    pub total: f64,
    /// What is left of the key's limit; none when the key has no limit.
    pub left: Option<f64>,
}

/// Asks OpenRouter what `key` has spent.
pub(crate) fn fetch(key: &str) -> Result<Spend, String> {
    let http: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let authorization = Zeroizing::new(format!("Bearer {key}"));
    let mut response = http
        .get(URL)
        .header("Authorization", authorization.as_str())
        .header("Cache-Control", "no-cache")
        .call()
        .map_err(|error| format!("OpenRouter could not be reached ({error})."))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("OpenRouter answered {status}."));
    }
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("OpenRouter's answer could not be read ({error})."))?;
    parse(&body).ok_or_else(|| "OpenRouter's answer had no spending in it.".to_owned())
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
