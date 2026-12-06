//! Speedometer 3.1 in the current Sid window.
//!
//! The published suite starts itself from `?startAutomatically` and scores the arithmetic
//! mean of its iterations. The default iteration count is left unchanged.

use std::time::Duration;

use serde_json::{Value, json};

use crate::{
    Context, Outcome,
    browser::{self, Session},
    report,
};

const URL: &str = "https://browserbench.org/Speedometer3.1/?startAutomatically";

const SCRIPT: &str = r#"(() => {
  const client = globalThis.benchmarkClient;
  if (!client) return { state: "loading" };
  const finished = client._hasResults === true || (typeof client.hasFinished === "function" && client.hasFinished());
  const running = client._isRunning === true || (typeof client.isRunning === "function" && client.isRunning());
  const scores = Array.isArray(client._measuredValuesList)
    ? client._measuredValuesList.map((item) => item && item.score).filter((score) => typeof score === "number")
    : [];
  return {
    state: finished ? "done" : running ? "running" : "waiting",
    scoreText: document.getElementById("result-number")?.textContent ?? "",
    confidenceText: document.getElementById("confidence-number")?.textContent ?? "",
    scores
  };
})()"#;

pub fn run(ctx: &Context) -> Outcome {
    match drive(ctx) {
        Ok(outcome) => outcome,
        Err(error) => Outcome::failed("speedometer", error.to_string(), json!({"url": URL})),
    }
}

fn drive(ctx: &Context) -> std::io::Result<Outcome> {
    eprintln!("sid-bench: speedometer — leave the Sid window in front");
    let profile = browser::ProfileDir::new("speedometer")?;
    let mut session = Session::launch(
        &ctx.binary,
        profile.path(),
        URL,
        &ctx.output.join("speedometer.log"),
    )?;
    session.wait_until_ready(Duration::from_secs(90))?;
    session.attach("Speedometer3.1", Duration::from_secs(60))?;
    let value = session.poll(SCRIPT, Duration::from_secs(40 * 60), |report| {
        report.get("state").and_then(Value::as_str) == Some("done")
    })?;
    let score = finish(&value)?;
    let summary = match &score.confidence {
        Some(confidence) => format!("{:.3} {confidence}", score.mean),
        None => format!("{:.3}", score.mean),
    };
    eprintln!("sid-bench: speedometer {summary}");
    Ok(Outcome::passed(
        "speedometer",
        summary,
        report::with_refresh(
            ctx.refresh_hz,
            json!({
                "suite": "Speedometer 3.1",
                "url": URL,
                "score": score.mean,
                "formatted": score.formatted,
                "confidence": score.confidence,
                "iterations": score.iterations,
            }),
        ),
    ))
}

struct Score {
    mean: f64,
    formatted: String,
    confidence: Option<String>,
    iterations: usize,
}

fn finish(value: &Value) -> std::io::Result<Score> {
    let formatted = value
        .get("scoreText")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    if formatted.eq_ignore_ascii_case("error") {
        return Err(std::io::Error::other(
            "Speedometer finished without a valid score",
        ));
    }
    let scores = numbers(value.get("scores"));
    let mean = arithmetic_mean(&scores)
        .or_else(|| formatted.parse().ok())
        .ok_or_else(|| {
            std::io::Error::other(format!("Speedometer did not report a score ({formatted})"))
        })?;
    let confidence = value
        .get("confidenceText")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned);
    Ok(Score {
        mean,
        formatted,
        confidence,
        iterations: scores.len(),
    })
}

fn numbers(value: Option<&Value>) -> Vec<f64> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default()
}

pub fn arithmetic_mean(values: &[f64]) -> Option<f64> {
    if values.is_empty()
        || values
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
    {
        return None;
    }
    Some(values.iter().sum::<f64>() / values.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_score_is_the_mean_of_the_iterations() {
        let value = json!({
            "state": "done",
            "scoreText": "42.7",
            "confidenceText": "± 1.2",
            "scores": [40.0, 44.0]
        });
        let score = finish(&value).unwrap();
        assert_eq!(score.mean, 42.0);
        assert_eq!(score.iterations, 2);
        assert_eq!(score.confidence.as_deref(), Some("± 1.2"));
    }
}
