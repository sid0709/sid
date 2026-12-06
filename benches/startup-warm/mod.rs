//! Warm startup of the current Sid app.

use crate::{Context, Outcome, startup};

pub fn run(ctx: &Context) -> Outcome {
    startup::measure(ctx, startup::Temperature::Warm)
}
