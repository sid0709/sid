//! JetStream 3.0 in the current Sid window.
//!
//! The page loads its workloads, then `JetStream.start()` runs the default suite. The
//! score is the geometric mean of every workload, which is how JetStream combines them.

use std::time::Duration;

use serde_json::{Value, json};

use crate::{
    Context, Outcome,
    browser::{self, Session},
    report,
};

const URL: &str = "https://browserbench.org/JetStream3.0/index.html";

const READY: &str = r#"(() => {
  const js = globalThis.JetStream;
  if (!js) return { state: "loading", errors: [] };
  const errors = js.errors || [];
  if (errors.length) return { state: "error", errors };
  return { state: js.isReady ? "ready" : "loading", errors };
})()"#;

const RESULTS: &str = r#"(() => {
  const js = globalThis.JetStream;
  const benchmarks = (js.benchmarks || []).map((benchmark) => ({
    name: benchmark.name,
    done: !!benchmark.isDone,
    success: !!benchmark.isSuccess,
    score: benchmark.isDone && benchmark.isSuccess && typeof benchmark.score === "number" && isFinite(benchmark.score)
      ? benchmark.score
      : null
  }));
  return { state: js.isDone ? "done" : "running", errors: js.errors || [], benchmarks };
})()"#;

pub fn run(ctx: &Context) -> Outcome {
    match drive(ctx) {
        Ok(outcome) => outcome,
        Err(error) => Outcome::failed("jetstream", error.to_string(), json!({"url": URL})),
    }
}

fn drive(ctx: &Context) -> std::io::Result<Outcome> {
    eprintln!("sid-bench: jetstream — leave the Sid window in front");
    let profile = browser::ProfileDir::new("jetstream")?;
    let mut session = Session::launch(
        &ctx.binary,
        profile.path(),
        URL,
        &ctx.output.join("jetstream.log"),
    )?;
    session.wait_until_ready(Duration::from_secs(90))?;
    session.attach("JetStream3.0", Duration::from_secs(60))?;
    let ready = session.poll(READY, Duration::from_secs(10 * 60), |value| {
        matches!(
            value.get("state").and_then(Value::as_str),
            Some("ready" | "error")
        )
    })?;
    if ready.get("state").and_then(Value::as_str) == Some("error") {
        return Err(std::io::Error::other(format!(
            "JetStream failed while loading: {}",
            ready.get("errors").unwrap_or(&Value::Null)
        )));
    }
    // #region agent log
    crate::debug_log::log(
        "J1",
        "jetstream/mod.rs:start",
        "calling JetStream.start with awaitPromise",
        ready.clone(),
    );
    // #endregion
    let started = std::time::Instant::now();
    session.evaluate("(JetStream.start(), 'started')")?;
    // #region agent log
    crate::debug_log::log(
        "J1",
        "jetstream/mod.rs:started",
        "JetStream.start call returned without waiting for the suite",
        serde_json::json!({ "elapsedMs": started.elapsed().as_millis() }),
    );
    // #endregion
    let results = session.poll(RESULTS, Duration::from_secs(90 * 60), |value| {
        value.get("state").and_then(Value::as_str) == Some("done")
    })?;
    let score = combine(&results)?;
    let summary = format!("{score:.3}");
    eprintln!("sid-bench: jetstream {summary}");
    Ok(Outcome::passed(
        "jetstream",
        summary,
        report::with_refresh(
            ctx.refresh_hz,
            json!({
                "suite": "JetStream 3.0",
                "url": URL,
                "score": score,
                "workloads": results.get("benchmarks").cloned().unwrap_or(Value::Null),
            }),
        ),
    ))
}

fn combine(results: &Value) -> std::io::Result<f64> {
    let errors = results.get("errors").and_then(Value::as_array);
    if errors.is_some_and(|errors| !errors.is_empty()) {
        return Err(std::io::Error::other(format!(
            "JetStream reported errors: {}",
            results.get("errors").unwrap_or(&Value::Null)
        )));
    }
    let benchmarks = results
        .get("benchmarks")
        .and_then(Value::as_array)
        .ok_or_else(|| std::io::Error::other("JetStream returned no workloads"))?;
    if benchmarks.is_empty() {
        return Err(std::io::Error::other("JetStream returned no workloads"));
    }
    if benchmarks
        .iter()
        .any(|benchmark| benchmark.get("success") != Some(&Value::Bool(true)))
    {
        return Err(std::io::Error::other(
            "JetStream finished with a workload that did not succeed",
        ));
    }
    let scores = benchmarks
        .iter()
        .filter_map(|benchmark| benchmark.get("score").and_then(Value::as_f64))
        .collect::<Vec<_>>();
    geomean(&scores).ok_or_else(|| std::io::Error::other("JetStream scores could not be combined"))
}

pub fn geomean(values: &[f64]) -> Option<f64> {
    if values.is_empty()
        || values
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
    {
        return None;
    }
    let sum = values.iter().map(|value| value.ln()).sum::<f64>();
    Some((sum / values.len() as f64).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_score_is_the_geometric_mean() {
        let results = json!({
            "errors": [],
            "benchmarks": [
                {"name": "a", "success": true, "score": 4.0},
                {"name": "b", "success": true, "score": 9.0}
            ]
        });
        assert_eq!(combine(&results).unwrap(), 6.0);
    }

    #[test]
    fn a_failed_workload_is_not_a_score() {
        let results = json!({
            "errors": [],
            "benchmarks": [
                {"name": "a", "success": true, "score": 4.0},
                {"name": "b", "success": false, "score": null}
            ]
        });
        assert!(combine(&results).is_err());
    }
}
