//! MotionMark 1.3.1 in the current Sid window.
//!
//! The suite samples the animation rate of the window and runs at that target. The
//! operating system's refresh rate is recorded separately.

use std::time::Duration;

use serde_json::{Value, json};

use crate::{
    Context, Outcome,
    browser::{self, Session},
    report,
};

const URL: &str = "https://browserbench.org/MotionMark1.3.1/";

const READY: &str = r#"(() => {
  const button = document.getElementById("start-button");
  const params = (typeof benchmarkController !== "undefined" && benchmarkController.benchmarkDefaultParameters) || null;
  return {
    state: button && !button.disabled ? "ready" : "detecting",
    frameRate: params ? params["frame-rate"] : null,
    systemFrameRate: params ? params["system-frame-rate"] : null,
    controller: typeof benchmarkController,
    readyState: document.readyState,
    href: location.href,
    buttonDisabled: button ? button.disabled : null
  };
})()"#;

const RESULTS: &str = r##"(() => {
  const section = document.getElementById("results");
  const shown = !!(section && section.classList.contains("selected"));
  const text = document.querySelector("#results .score")?.textContent ?? "";
  if (!shown) return { state: "running", score: null, lower: null, upper: null, targetFrameRate: null, text };
  const dashboard = (typeof benchmarkRunnerClient !== "undefined" && benchmarkRunnerClient.results) || null;
  const value = dashboard ? dashboard.score : null;
  const score = typeof value === "number" && isFinite(value) ? value : null;
  return {
    state: score ? "done" : "running",
    score,
    lower: dashboard ? dashboard.scoreLowerBound : null,
    upper: dashboard ? dashboard.scoreUpperBound : null,
    targetFrameRate: dashboard ? dashboard._targetFrameRate : null,
    text
  };
})()"##;

pub fn run(ctx: &Context) -> Outcome {
    match drive(ctx) {
        Ok(outcome) => outcome,
        Err(error) => Outcome::failed("motionmark", error.to_string(), json!({"url": URL})),
    }
}

fn drive(ctx: &Context) -> std::io::Result<Outcome> {
    eprintln!("sid-bench: motionmark — leave the Sid window in front");
    let profile = browser::ProfileDir::new("motionmark")?;
    let mut session = Session::launch(
        &ctx.binary,
        profile.path(),
        URL,
        &ctx.output.join("motionmark.log"),
    )?;
    session.wait_until_ready(Duration::from_secs(90))?;
    session.attach("MotionMark1.3.1", Duration::from_secs(60))?;
    let ready = session.poll(READY, Duration::from_secs(120), |value| {
        value.get("controller").and_then(Value::as_str) == Some("object")
            && value.get("readyState").and_then(Value::as_str) == Some("complete")
            && value.get("buttonDisabled") == Some(&Value::Bool(false))
    })?;
    // #region agent log
    crate::debug_log::log(
        "M1",
        "motionmark/mod.rs:ready",
        "motionmark reported ready",
        ready.clone(),
    );
    // #endregion
    session.evaluate("benchmarkController.startBenchmark()")?;
    let results = session.poll(RESULTS, Duration::from_secs(45 * 60), |value| {
        value.get("state").and_then(Value::as_str) == Some("done")
    })?;
    let score = results
        .get("score")
        .and_then(Value::as_f64)
        .filter(|score| score.is_finite() && *score > 0.0)
        .ok_or_else(|| std::io::Error::other("MotionMark finished without a score"))?;
    let summary = format!("{score:.2}");
    eprintln!("sid-bench: motionmark {summary}");
    Ok(Outcome::passed(
        "motionmark",
        summary,
        report::with_refresh(
            ctx.refresh_hz,
            json!({
                "suite": "MotionMark 1.3.1",
                "url": URL,
                "score": score,
                "score_lower": results.get("lower").and_then(Value::as_f64),
                "score_upper": results.get("upper").and_then(Value::as_f64),
                "score_text": results.get("text").and_then(Value::as_str),
                "suite_frame_rate": results.get("targetFrameRate").and_then(Value::as_f64)
                    .or_else(|| ready.get("frameRate").and_then(Value::as_f64)),
                "suite_system_frame_rate": ready.get("systemFrameRate").and_then(Value::as_f64),
            }),
        ),
    ))
}
