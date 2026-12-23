//! The run's browser on Chromium: the harness's (`sid_harness::browse::Tab`, docs/agent-core.md
//! H3.4) on the run's tab as the window answers for it on CEF (`cef_page.rs`), held to a scheduled
//! task's gate (`unattended.rs`).

mod cef_page;
mod site_page;
#[cfg(test)]
mod tests;
mod unattended;

pub(super) use cef_page::downloads;
pub(crate) use unattended::{Gate, Request};

use std::sync::{Arc, atomic::AtomicBool, mpsc::Sender};

use cef_page::CefPage;
use sid_harness::browse::{Hand, Judge, Pace, Preview, Previews, Tab};

use super::{Event, event};

/// The run's browser on its tab: stopped by `cancelled`, held to `gate` when a scheduled task's
/// run has one, and held while the person has its tab (`hand`). What the run was handed of the
/// vault is given to it after (`Tab::with_vault`).
pub(super) fn tab_browser(
    events: Sender<Event>,
    cancelled: Arc<AtomicBool>,
    gate: Option<Gate>,
    hand: Option<Hand>,
) -> Tab {
    let pace = Pace::new(cancelled)
        .with_pause(gate.as_ref().map(|gate| gate.paused.clone()))
        .with_hand(hand);
    let judge = gate.map(|gate| {
        Box::new(unattended::Gated::new(
            gate,
            CefPage::new(events.clone(), pace.clone()),
        )) as Box<dyn Judge>
    });
    Tab::new(
        Box::new(CefPage::new(events.clone(), pace.clone())),
        pace,
        event::teller(&events),
    )
    .with_judge(judge)
    .with_previews(Some(previews(events)))
}

/// Where the previews of the run's tab go: made small on the run's thread, then to the window.
fn previews(events: Sender<Event>) -> Previews {
    Arc::new(move |preview: Preview| {
        // A look's picture is the page's size in CSS pixels (`browse::Look`).
        if let Some(image) = super::pictures::preview(&preview.picture, 1.) {
            let _ = events.send(Event::Preview(image));
        }
    })
}
