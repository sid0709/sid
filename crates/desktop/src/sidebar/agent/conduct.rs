//! One request from the chat, carried out as the reference runner carries it out
//! (`runner/src/main.rs`): its folder under the runs, what the chat is told, the request read into
//! its sheet while the decision model routes it, a web search for a public fact, then an answer in
//! words (from a model, or a run that may use the connected apps), a picture, or the browser, and
//! how it ended, kept in the chat's thread for the next run.

mod browser_run;
mod ending;
mod history;
mod steps;
mod unattended;

pub(super) use browser_run::{DraftPage, Journey};
pub(super) use unattended::{conduct_unattended, prepare_folder};

use browser_run::{Drafting, Leg, browse};
use history::{COMPACT_WAIT, Outcome, conversation_for_browser, run_folder, summarize};
use steps::{check, in_view, note, read, tell, wait_for};

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use browser_core::{AnswerDepth, model_id};
use sid_harness::{
    grants,
    intake::{self, Sheet},
    recipes,
    resource::{MemoryUse, ResourceKind},
    route::{self, Route},
    task::{Irreversible, Mode, Task},
    thread::{Carried, Via},
    tools::Tool,
};

use super::{
    Chat, DraftNote, Event, Picked, RunCommand, Told,
    browser::Gate,
    chat::Ending,
    event::teller,
    execution::run,
    options::RunOptions,
    pictures,
    search::{self, SEARCH_WAIT},
    talk,
    tools::{Tools, has_connected},
};
use crate::{
    agent_settings::AgentHub,
    locale::{phrase, t},
    vault::Kit,
};

/// What the router is told of the tools of the servers the person added: how many, and how much of
/// each one's description.
const MAX_OFFERED: usize = 12;
const OFFERED_DESCRIPTION_CHARS: usize = 120;

/// What a run is begun with.
pub(super) struct Job {
    pub goal: String,
    pub chat: Chat,
    pub options: RunOptions,
    pub tools: Tools,
    pub catalog: Vec<Tool>,
    /// The folder the folders of the runs are in.
    pub runs: PathBuf,
    /// Where what the person allowed on a site is kept, when this window keeps it.
    pub grants: Option<PathBuf>,
    /// What the run was handed of the profile's memory vault.
    pub kit: Kit,
    /// What holds a scheduled run's browser to its sites, and asks the owner first.
    pub gate: Option<Gate>,
}

/// The run's lines to and from the window.
pub(super) struct Window {
    pub events: Sender<Event>,
    pub commands: Receiver<RunCommand>,
    pub cancelled: Arc<AtomicBool>,
}

/// Carries out one request, and says what to tell the person at its end.
pub(super) fn conduct(job: Job, window: &Window) -> Result<String, String> {
    let started = Instant::now();
    let (folder, run_id) = run_folder(&job.runs, &job.goal)?;
    let ending = ending::Ending::begin(&folder);
    let result = conduct_in(job, window, started, &folder, run_id);
    ending.end(&result, window.cancelled.load(Ordering::Acquire));
    result
}

/// [`conduct`], once the run has its folder.
fn conduct_in(
    mut job: Job,
    window: &Window,
    started: Instant,
    folder: &Path,
    run_id: String,
) -> Result<String, String> {
    let (events, cancelled) = (&window.events, &*window.cancelled);
    let chat = job.chat.clone();
    let mut told = chat.render();
    let compacting = chat
        .compaction()
        .map(|plan| summarize(&job.options, &chat, &run_id, plan));

    // The computer's clock is a tool of every run: the date and the time of day are read from it,
    // not guessed.
    let clock = job.tools.with_clock();
    job.catalog.push(clock);
    // The site of the page in view, through its own requests, whatever the site (`tools::site`).
    job.catalog.extend(job.tools.with_site(events.clone()));
    // The person's history and bookmarks, from the window (`tools::browser_data`).
    job.catalog.extend(job.tools.with_browser(events.clone()));
    let mut task = job
        .options
        .task(&job.goal, std::mem::take(&mut job.catalog));
    // What the person allowed on earlier runs: asking first, a kind of action they said yes to
    // on a site is not asked about again there.
    if let Some(path) = &job.grants {
        task.grants = grants::load(path);
    }
    // The page the person has open as they ask is where the sheet starts, as it is, when the request
    // is about it or its site. A scheduled run has no person at its tab.
    let reading = intake::needed(&task).then(|| {
        let page = job
            .options
            .unattended
            .is_none()
            .then(|| in_view(events))
            .flatten();
        read(
            &job.options,
            &task,
            &told.intake,
            told.carried.as_ref(),
            page,
        )
    });

    let router = job.options.router();
    let routing = match route::classify_asking(
        router.as_ref(),
        &job.goal,
        &offer(&task.tools),
        &told.brief,
        job.options.asks_depth(),
        // A picture to make is always a route: with no model to draw it, the person is told where
        // to choose one, rather than the browser looking for a way.
        true,
    ) {
        Ok(mut routing) => {
            routing.follow(told.prior.as_ref());
            Some(routing)
        }
        Err(error) => {
            note(
                events,
                t("Choosing how to do this took too long, so I am opening the page."),
                error.to_string(),
            );
            None
        }
    };
    check(cancelled)?;
    let looking = routing
        .as_ref()
        .filter(|routing| routing.may_search())
        .and_then(|routing| {
            let sonar = job.options.search()?;
            Some(search::start(
                sonar,
                job.options.keyed(job.options.reader()),
                job.options.decisions(),
                job.goal.clone(),
                routing.drafts(),
                teller(events),
            ))
        });
    // What the person said is the first thing the thread holds of this run, once the route is
    // known: a run stopped after that leaves the question without an answer.
    chat.said(&run_id, Via::Chat, &job.goal);

    let route = routing.as_ref().map(|routing| routing.route);
    let told_the_conversation = matches!(route, Some(Route::Talk | Route::Apps))
        || !conversation_for_browser(routing.as_ref(), &told.browser).is_empty();
    if let Some(summary) = compacting.filter(|_| told_the_conversation)
        && let Some(Some(covered)) = wait_for(&summary, COMPACT_WAIT, cancelled)?
    {
        told = chat.render();
        let detail = if covered > 0 {
            phrase("{} earlier turns", &[&covered])
        } else {
            String::new()
        };
        note(
            events,
            t("Summarized the earlier conversation so I keep track of it"),
            detail,
        );
    }

    let outcome = Outcome {
        chat: &chat,
        run: &run_id,
        route,
        started,
    };
    // Conversation with the agent, and a request about the person's connected apps, need no page.
    if matches!(route, Some(Route::Talk | Route::Apps)) {
        let answering = job.options.answering(routing.as_ref()).map(str::to_owned);
        if has_connected(&task.tools) {
            let mut task = task;
            task.mode = Mode::Dom;
            task.conversation = told.full.clone();
            // The run goes by the tools, and takes no steps from the request's sheet; what the request asks for is still read for it, as for a
            // run on pages, so that the end of the run is checked against it and the person is asked once, at the start, for the writes it
            // asks for. The run does not wait for it: a model that thinks reads it in 15 to 35 seconds, and the run has the tools to begin
            // with. It is told to the run when it is read (`Journey::apply_sheet`).
            let mut journey = Journey::default();
            if route == Some(Route::Apps) {
                journey.sheet = reading;
            }
            let leg = Leg {
                task,
                model: answering.unwrap_or_else(|| job.options.driving().to_owned()),
                journey,
                by: "apps",
                carried: None,
            };
            return browse(&job, leg, folder, &outcome, window);
        }
        if route == Some(Route::Talk) {
            let _ = events.send(Event::Told(Told::Progress(t("Writing a reply").into())));
            let writer = answering
                .or_else(|| job.options.planning().map(str::to_owned))
                .unwrap_or_else(|| job.options.driving().to_owned());
            let reply = talk::reply(
                job.options.client(&writer).as_ref(),
                &job.goal,
                &job.options.profile.vault,
                &job.kit.run.resources,
                &told.full,
                &job.options.language,
            )
            .map_err(|why| phrase("The answer could not be written: {}", &[&why]));
            check(cancelled)?;
            let answer = reply.map(|reply| {
                let activity = MemoryUse::events(
                    reply.memory_uses,
                    &job.options.profile.vault,
                    |_| true,
                    |_| None,
                    &run_id,
                    0,
                    0,
                );
                if !activity.is_empty() {
                    let _ = events.send(Event::Told(Told::Resources(activity)));
                }
                reply.answer
            });
            return outcome.words("talk", answer);
        }
    }
    // A picture to make: the image model draws it, and no page is opened.
    if route == Some(Route::Image)
        && let Some(model) = job.options.image()
    {
        let _ = events.send(Event::Told(Told::Progress(t("Drawing the picture").into())));
        let drawing = job
            .options
            .download_folder
            .as_deref()
            .ok_or_else(|| t("Sid could not locate the Downloads folder.").to_owned())
            .and_then(|downloads| {
                let drawer = job.options.clients.drawer()?;
                pictures::draw(&drawer, model, &job.goal, downloads, cancelled)
            })
            .map_err(|why| phrase("The picture could not be made: {}", &[&why]));
        check(cancelled)?;
        let answer = drawing.map(|drawing| {
            if let Some(picture) = drawing.picture {
                let path = picture.path.clone();
                let _ = events.send(Event::Shown(picture));
                let _ = events.send(Event::Told(Told::Picture(path)));
            }
            drawing.answer
        });
        return outcome.words("image", answer);
    }
    if route == Some(Route::Image) {
        return outcome.words(
            "image",
            Ok(t("No picture was drawn: no model for pictures is chosen. Choose one in Settings > Agent > Pictures. On a Claude or ChatGPT plan, pictures are drawn with an OpenRouter or OpenAI key kept beside it.").into()),
        );
    }

    // The browser: the request read into the sheet the run works from.
    let mut understood = String::new();
    let mut stays = false;
    if let Some(reading) = reading {
        let sheet = wait_for(&reading, Duration::MAX, cancelled)?
            .ok_or_else(|| t("The request could not be understood: the reading stopped").to_owned())
            .and_then(|sheet| sheet);
        let sheet = match sheet {
            Ok(sheet) => sheet,
            Err(error) => return outcome.broke(error),
        };
        understood = sheet.summary.clone();
        stays = sheet.stays;
        intake::apply(&sheet, &mut task);
        tell(events, &understood, &task);
    }
    let announced = task.start_url.clone();
    let carried = intake::carried(&task, &understood);
    // The conversation goes to the browser only when the message belongs to it.
    task.conversation = conversation_for_browser(routing.as_ref(), &told.browser);
    let gathering = route == Some(Route::Gather);
    // A run that starts on the page the person has open stays there: no page of a web search takes
    // its place.
    let homeless = !stays && task.start_url.as_deref().is_none_or(search::is_home);
    // The run waits a while for the search only when it needs it to start: to choose where a fact
    // starts, or to tell the model of the pages a gathering is to compare.
    let mut looking = looking;
    let mut found = None;
    if let Some(waiting) = &looking
        && (homeless || gathering)
    {
        found = wait_for(waiting, SEARCH_WAIT, cancelled)?;
    }
    if found.is_some() {
        looking = None;
    }
    if let Some(online) = &found {
        task.web_results = online.hits.iter().map(search::result_line).collect();
        // A fact starts on the page its draft came from, when that page is on the site the request
        // is about (or the sheet named none), else on the search's first page there.
        if homeless && let Some(draft) = &online.draft {
            let site = task
                .start_url
                .as_deref()
                .map(recipes::site_of)
                .unwrap_or_default();
            let page = if site.is_empty() || recipes::site_of(&draft.url) == site {
                Some(draft.url.clone())
            } else {
                search::search_start(task.start_url.as_deref(), &online.hits)
            };
            if page.is_some() {
                task.start_url = page;
            }
        }
    }
    if let (Some(announced), Some(start)) = (&announced, &task.start_url)
        && announced != start
    {
        note(
            events,
            t("Opening the page the web search found"),
            start.clone(),
        );
    }
    let drafting = match (found, looking) {
        (Some(online), _) => online.draft.map(Drafting::Ready),
        (None, Some(waiting)) => Some(Drafting::Coming(waiting)),
        (None, None) => None,
    };
    let mut journey = Journey::with_draft(drafting);
    journey.stays = stays;
    let leg = Leg {
        task,
        model: job.options.driving().to_owned(),
        journey,
        by: "browser",
        carried: Some(carried),
    };
    browse(&job, leg, folder, &outcome, window)
}

fn allowed_phrase(kind: Irreversible) -> &'static str {
    match kind {
        Irreversible::Send => t("Sending or submitting"),
        Irreversible::Post => t("Posting"),
        Irreversible::CreateAccount => t("Creating an account"),
        Irreversible::Attest => t("Agreeing, certifying or signing for you"),
        // Never kept: each is its own.
        Irreversible::Pay => t("Paying"),
        Irreversible::Delete => t("Deleting"),
    }
}

/// Answers a question about something picked on a page, in one call and with no page opened,
/// and keeps it in the chat, as the reference runner does (`content.rs`). Words are answered by
/// the model that answers in words (the quick one, or the deep one when the person chose it), a
/// picture by the driving model, which reads pictures.
pub(super) fn ask_picked(
    hub: &AgentHub,
    chat: &Chat,
    picked: &Picked,
    prompt: &str,
    language: &str,
) -> Result<String, String> {
    let started = Instant::now();
    let provider = hub.provider()?;
    let settings = hub.settings();
    let words = match settings.depth {
        AnswerDepth::Deep => model_id(&settings.deep),
        AnswerDepth::Quick | AnswerDepth::Auto => model_id(&settings.quick),
    };
    let model = match words {
        Some(model) if picked.image.is_none() => model,
        _ => settings.driving_model(),
    };
    let (_, run) = run_folder(&hub.runs_folder(), prompt)?;
    let told = chat.render();
    chat.said(&run, Via::Chat, prompt);
    let (args, digest) = picked.record();
    chat.tool(&run, "page.selection", args, digest);
    let answer = picked
        .answer(&provider.model(model), prompt, &told.full, language)
        .map_err(|why| phrase("The answer could not be written: {}", &[&why]));
    chat.ended(
        &run,
        Ending {
            route: Some("content".into()),
            by: "content",
            status: if answer.is_ok() { "done" } else { "failed" },
            text: answer.clone().unwrap_or_else(|why| why),
            seconds: started.elapsed().as_secs_f64(),
            ..Ending::default()
        },
    );
    answer
}

/// What the tools let the agent do, a line each, for the router to offer the apps' route with.
/// Every call of one waits for the person's yes.
pub(super) fn offer(tools: &[Tool]) -> Vec<String> {
    let mut lines = Vec::new();
    let has = |prefix: &str| tools.iter().any(|tool| tool.id.starts_with(prefix));
    if has("gmail-") {
        lines.push(route::OFFER_MAIL.to_owned());
    }
    if has("calendar-") {
        lines.push(route::OFFER_CALENDAR.to_owned());
    }
    let others: Vec<_> = tools
        .iter()
        .filter(|tool| tool.kind == ResourceKind::Mcp)
        .collect();
    for tool in others.iter().take(MAX_OFFERED) {
        let description: String = tool
            .description
            .chars()
            .take(OFFERED_DESCRIPTION_CHARS)
            .collect();
        lines.push(format!(
            "{} ({}) {}",
            tool.title,
            description.trim(),
            route::ASKS_FIRST
        ));
    }
    if others.len() > MAX_OFFERED {
        lines.push(format!("and {} more tools", others.len() - MAX_OFFERED));
    }
    lines
}

#[cfg(test)]
mod tests;
