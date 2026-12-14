//! The web search asked while the run gets ready (`sid_harness::lookup`), as the reference runner
//! asks it: through OpenRouter, on the run's own key, for a request the router lets it see. For a
//! fact it drafts the answer, which is shown at once as unconfirmed and checked on the page.

use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use sid_harness::{
    lookup::{self, Online},
    openrouter::OpenRouter,
};

// Where a run starts and which pages are its task's live in the harness now (docs/agent-core.md H2.2).
pub(super) use sid_harness::sites::{is_home, on_task_site, result_line, same_page, search_start};

use super::{DraftNote, Event, Told, decisions::Decisions};

/// How long a run waits for the search before it starts, when what it found is needed to start.
pub(super) const SEARCH_WAIT: Duration = Duration::from_secs(8);
/// How long the first look waits for a draft that is still being written.
pub(super) const DRAFT_WAIT: Duration = Duration::from_secs(8);
/// The least time between two showings of the answer as it is written.
const STREAM_EVERY: Duration = Duration::from_millis(100);

/// Asks the search on a thread of its own, and shows the person the draft as it is written.
/// `writer` writes again an answer that leaves out some of what its lines say.
pub(super) fn start(
    sonar: OpenRouter,
    writer: OpenRouter,
    judge: Decisions,
    goal: String,
    drafts: bool,
    events: Sender<Event>,
) -> Receiver<Online> {
    let (sent, got) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("sid-web-search".into())
        .spawn(move || {
            let mut shown_at = None::<Instant>;
            let mut streamed = false;
            let mut show = |answer: &str| {
                if drafts && shown_at.is_none_or(|at| at.elapsed() >= STREAM_EVERY) {
                    shown_at = Some(Instant::now());
                    streamed = true;
                    let _ = events.send(Event::Told(Told::Draft(DraftNote::Writing { answer: answer.into() })));
                }
            };
            let online = match lookup::draft_online(&sonar, &goal, &mut show) {
                Ok(mut online) => {
                    if !drafts {
                        online.draft = None;
                    }
                    if let Some(draft) = online.draft.as_mut()
                        && !lookup::is_complete(Some(&judge), &goal, draft)
                    {
                        match lookup::write_answer(&writer, Some(&judge), &goal, draft) {
                            Ok(Some(answer)) => draft.answer = answer,
                            Ok(None) => eprintln!(
                                "Sid: the answer written for the person held a figure its lines do not; the search's answer stays."
                            ),
                            Err(error) => eprintln!("Sid: could not write the answer: {error}"),
                        }
                    }
                    online
                }
                Err(error) => {
                    eprintln!("Sid: the web search failed: {error}");
                    Online::default()
                }
            };
            let pages = online
                .hits
                .iter()
                .map(|hit| (hit.title.clone(), hit.url.clone()))
                .collect();
            let _ = events.send(Event::Told(searched(pages)));
            match &online.draft {
                Some(draft) => {
                    let _ = events.send(Event::Told(Told::Draft(DraftNote::Checking {
                        answer: draft.answer.clone(),
                        url: draft.url.clone(),
                        title: draft.title.clone(),
                    })));
                }
                // Shown as it was written, and not kept: taken back.
                None if streamed => {
                    let _ = events.send(Event::Told(Told::Draft(DraftNote::Withdrawn)));
                }
                None => {}
            }
            let _ = sent.send(online);
        });
    if let Err(error) = spawned {
        eprintln!("Sid: could not search the web: {error}");
    }
    got
}

/// The search as the chat tells it, with the first pages it found.
fn searched(pages: Vec<(String, String)>) -> Told {
    let text = if pages.is_empty() {
        crate::locale::t("Searched the web: nothing found").into()
    } else {
        crate::locale::phrase("Searched the web: {} pages", &[&pages.len()])
    };
    let detail = pages
        .iter()
        .take(3)
        .map(|(title, url)| match title.trim() {
            "" => format!("• {url}"),
            title => format!("• {title}: {url}"),
        })
        .collect::<Vec<_>>()
        .join("\n");
    Told::Note { text, detail }
}
