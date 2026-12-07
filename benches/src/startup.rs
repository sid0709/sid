//! Cold and warm start of the packaged Sid.
//!
//! Cold is the first launch of a fresh profile. Warm is the next launch of that same
//! profile, after one throwaway launch has brought the app into the file cache.
//! Neither is a start immediately after reboot.

use std::{fs, io, thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    Context, Outcome,
    browser::{self, LocalPage, Session},
    report,
};

#[derive(Clone, Copy)]
pub enum Temperature {
    Cold,
    Warm,
}

impl Temperature {
    fn name(self) -> &'static str {
        match self {
            Self::Cold => "startup-cold",
            Self::Warm => "startup-warm",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Cold => "cold",
            Self::Warm => "warm",
        }
    }
}

const PAINT: &str = r#"(() => {
  const paints = performance.getEntriesByType("paint");
  const at = (name) => {
    const entry = paints.find((paint) => paint.name === name);
    return entry ? performance.timeOrigin + entry.startTime : null;
  };
  return { firstPaint: at("first-paint"), firstContentfulPaint: at("first-contentful-paint") };
})()"#;

pub fn measure(ctx: &Context, temperature: Temperature) -> Outcome {
    match run(ctx, temperature) {
        Ok(outcome) => outcome,
        Err(error) => Outcome::failed(temperature.name(), error.to_string(), json!({})),
    }
}

fn run(ctx: &Context, temperature: Temperature) -> io::Result<Outcome> {
    let name = temperature.name();
    eprintln!("sid-bench: {name}");
    let profile = browser::ProfileDir::new(name)?;
    let page = LocalPage::start()?;
    let log = ctx.output.join(format!("{name}.log"));
    if matches!(temperature, Temperature::Warm) {
        let mut warmup = Session::launch(&ctx.binary, profile.path(), &page.url(), &log)?;
        warmup.wait_until_ready(Duration::from_secs(60))?;
        warmup.stop();
        // The measured launch should open only the page named on its command line.
        fs::write(
            profile.path().join("browser.json"),
            "{\"restore_session\":false}\n",
        )?;
        thread::sleep(Duration::from_millis(300));
    }
    let mut session = Session::launch(&ctx.binary, profile.path(), &page.url(), &log)?;
    let ready = session.wait_until_ready(Duration::from_secs(60))?;
    session.attach("127.0.0.1", Duration::from_secs(30))?;
    let paints = session.poll(PAINT, Duration::from_secs(30), |value| {
        value
            .get("firstContentfulPaint")
            .and_then(Value::as_f64)
            .is_some()
    })?;
    let first_paint = paints
        .get("firstPaint")
        .and_then(Value::as_f64)
        .and_then(|stamp| browser::elapsed_ms(session.started_at(), stamp));
    let first_contentful = paints
        .get("firstContentfulPaint")
        .and_then(Value::as_f64)
        .and_then(|stamp| browser::elapsed_ms(session.started_at(), stamp))
        .ok_or_else(|| io::Error::other("the startup page did not report a contentful paint"))?;
    session.stop();
    let summary = format!("first contentful paint {:.0} ms", first_contentful);
    eprintln!("sid-bench: {name} {summary}");
    Ok(Outcome::passed(
        name,
        summary,
        report::with_refresh(
            ctx.refresh_hz,
            json!({
                "temperature": temperature.label(),
                "definition": definition(temperature),
                "page": page.url(),
                "devtools_ready_ms": ready.as_secs_f64() * 1000.0,
                "first_paint_ms": first_paint,
                "first_contentful_paint_ms": first_contentful,
            }),
        ),
    ))
}

fn definition(temperature: Temperature) -> &'static str {
    match temperature {
        Temperature::Cold => {
            "First launch of a fresh profile. Time from process spawn to the first contentful paint of a page served on this machine. Not a start right after reboot."
        }
        Temperature::Warm => {
            "A throwaway launch warms the file cache, then the same profile is launched again. Time from that second spawn to the first contentful paint of a page served on this machine."
        }
    }
}
