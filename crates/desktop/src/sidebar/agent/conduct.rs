//! One request from the chat, carried out as the reference runner carries it out
//! (`runner/src/main.rs`): its folder under the runs, what the chat is told, the request read into
//! its sheet while the decision model routes it, a web search for a public fact, then an answer in
//! words (from a model, or a run that may use the connected apps), a picture, or the browser, and
//! how it ended, kept in the chat's thread for the next run.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use browser_core::{AnswerDepth, model_id};
use sid_harness::{
    compact, grants,
    intake::{self, Sheet},
    kept,
    lookup::{Draft, Online},
    milestones::Milestones,
    observe::without_fragment,
    openrouter::{OpenRouter, UreqTransport},
    recipes,
    resource::ResourceKind,
    route::{self, Route, Routing},
    run::{Agent, Config, Step},
    task::{Irreversible, Mode, Task},
    thread::{Carried, Via},
    tools::Tool,
    trace,
};

use super::{
    Chat, Command, DraftNote, Event, Note, Picked,
    browser::TabBrowser,
    chat::Ending,
    options::RunOptions,
    pictures, run,
    search::{self, DRAFT_WAIT, SEARCH_WAIT},
    talk,
    tools::Tools,
};
use crate::{agent_settings::AgentHub, vault::Kit};

/// How long a run waits for the summary of a long conversation, when it needs it.
const COMPACT_WAIT: Duration = Duration::from_secs(12);
/// How long the call that writes the summary is given before it is dropped.
const COMPACT_TIMEOUT: Duration = Duration::from_secs(25);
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
}

/// The draft of a fact's answer: in hand, or on its way from the search.
pub(super) enum Drafting {
    Ready(Draft),
    Coming(Receiver<Online>),
}

/// What a browser run is told besides its task, and what it leaves for the chat when it ends.
#[derive(Default)]
pub(super) struct Journey {
    /// The chat and the run's name in it, for what the person says while the run goes on.
    chat: Option<(Chat, String)>,
    drafting: Option<Drafting>,
    /// Where the run started, which a draft's page must be on to be opened.
    start_url: Option<String>,
    looks: u32,
    /// The last page looked at: its address and title.
    pub page: (String, String),
    /// Whether the run ended on the search's draft, confirmed on the page.
    pub checked_draft: bool,
    /// The step the run ended with, when it ended by itself.
    pub last: Option<Step>,
    /// What the run waits for the person to do, while it does.
    pub waiting: Option<String>,
    /// Where a yes the person gives is kept, and the request it is given for.
    keeping: Option<(PathBuf, String)>,
}

impl Journey {
    /// Keeps each yes the person gave to a question that asked leave, for the next run on its
    /// site, and says what is allowed from now on.
    pub(super) fn keep_grants(&self, agent: &Agent, run: &str) -> Vec<String> {
        let given = agent.take_grants(run);
        let Some((path, goal)) = &self.keeping else {
            return Vec::new();
        };
        let today: String = trace::rfc3339(SystemTime::now()).chars().take(10).collect();
        let mut said = Vec::new();
        for (url, from, kind) in given {
            // Read again under the lock, so that a yes another run kept meanwhile stays.
            let _held = kept::lock(path).ok();
            let mut held = grants::load(path);
            if let Some(given) = held.remember(&url, &from, kind, &today, goal) {
                match grants::save(path, &held) {
                    Ok(()) => said.push(format!(
                        "Remembered: {} on {} is allowed from now on.",
                        allowed_phrase(kind),
                        given.site
                    )),
                    Err(why) => eprintln!("Sid: the permission could not be kept: {why}"),
                }
            }
        }
        said
    }

    /// The person wrote while the run went on.
    pub(super) fn said(&self, text: &str) {
        if let Some((chat, run)) = &self.chat {
            chat.said(run, Via::Say, text);
        }
    }

    /// The draft to check on this look, when there is one, and whether this look is the first. The
    /// first look waits a while for a draft still being written.
    pub(super) fn draft_for_look(&mut self) -> (Option<Draft>, bool) {
        let first = self.looks == 0;
        self.looks += 1;
        let ready = match self.drafting.take() {
            Some(Drafting::Ready(draft)) => Some(draft),
            Some(Drafting::Coming(waiting)) => {
                match waiting.recv_timeout(if first { DRAFT_WAIT } else { Duration::ZERO }) {
                    Ok(online) => online.draft,
                    Err(RecvTimeoutError::Timeout) => {
                        self.drafting = Some(Drafting::Coming(waiting));
                        None
                    }
                    Err(RecvTimeoutError::Disconnected) => None,
                }
            }
            None => None,
        };
        (ready, first)
    }

    /// Whether a draft of another page than the one looked at may be opened to check it there.
    pub(super) fn may_open(&self, shown: &str, draft: &str) -> DraftPage {
        if without_fragment(shown) == without_fragment(draft) {
            DraftPage::Shown
        } else if search::on_task_site(self.start_url.as_deref(), draft) {
            DraftPage::Open
        } else {
            DraftPage::Elsewhere
        }
    }
}

/// Where the page a draft came from is, as seen from the page looked at.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum DraftPage {
    /// It is the one looked at, which is looked at again.
    Shown,
    /// Another one, which the run may go to.
    Open,
    /// One on another site than the task's, where the run is not taken.
    Elsewhere,
}

/// The run's lines to and from the window.
pub(super) struct Window {
    pub events: Sender<Event>,
    pub commands: Receiver<Command>,
    pub cancelled: Arc<AtomicBool>,
}

/// Carries out one request, and says what to tell the person at its end.
pub(super) fn conduct(mut job: Job, window: &Window) -> Result<String, String> {
    let started = Instant::now();
    let (events, cancelled) = (&window.events, &*window.cancelled);
    let (folder, run_id) = run_folder(&job.runs, &job.goal)?;
    let chat = job.chat.clone();
    let mut told = chat.render();
    let compacting = chat
        .compaction()
        .map(|plan| summarize(&job.options, &chat, &run_id, plan));

    let mut task = job
        .options
        .task(&job.goal, std::mem::take(&mut job.catalog));
    // What the person allowed on earlier runs: asking first, a kind of action they said yes to
    // on a site is not asked about again there.
    if let Some(path) = &job.grants {
        task.grants = grants::load(path);
    }
    let reading = intake::needed(&task)
        .then(|| read(&job.options, &task, &told.intake, told.carried.as_ref()));

    let router = job.options.decisions().routing();
    let routing = match route::classify_asking(
        &router,
        &job.goal,
        &offer(&task.tools),
        &told.brief,
        job.options.asks_depth(),
        job.options.image().is_some(),
    ) {
        Ok(mut routing) => {
            routing.follow(told.prior.as_ref());
            Some(routing)
        }
        Err(error) => {
            note(
                events,
                "Choosing how to do this took too long, so I am opening the page.",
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
                job.options.client(job.options.reader()),
                job.options.decisions(),
                job.goal.clone(),
                routing.drafts(),
                events.clone(),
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
            format!("{covered} earlier turns")
        } else {
            String::new()
        };
        note(
            events,
            "Summarized the earlier conversation so I keep track of it",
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
        if !task.tools.is_empty() {
            let mut task = task;
            task.mode = Mode::Dom;
            task.conversation = told.full.clone();
            let leg = Leg {
                task,
                model: answering.unwrap_or_else(|| job.options.driving().to_owned()),
                journey: Journey::default(),
                by: "apps",
                carried: None,
            };
            return browse(&job, leg, &folder, &outcome, window);
        }
        if route == Some(Route::Talk) {
            let _ = events.send(Event::Progress("Writing a reply".into()));
            let writer = answering
                .or_else(|| job.options.planning().map(str::to_owned))
                .unwrap_or_else(|| job.options.driving().to_owned());
            let answer = talk::reply(
                &job.options.client(&writer),
                &job.goal,
                &job.options.profile.vault,
                &job.kit.run.resources,
                &told.full,
                &job.options.language,
            )
            .map_err(|why| format!("The answer could not be written: {why}"));
            check(cancelled)?;
            return outcome.words("talk", answer);
        }
    }
    // A picture to make: the image model draws it, and no page is opened.
    if route == Some(Route::Image)
        && let Some(model) = job.options.image()
    {
        let _ = events.send(Event::Progress("Drawing the picture".into()));
        let drawing = job
            .options
            .download_folder
            .as_deref()
            .ok_or_else(|| "Sid could not locate the Downloads folder.".to_owned())
            .and_then(|downloads| {
                pictures::draw(
                    &job.options.provider,
                    model,
                    &job.goal,
                    downloads,
                    cancelled,
                )
            })
            .map_err(|why| format!("The picture could not be made: {why}"));
        check(cancelled)?;
        let answer = drawing.map(|drawing| {
            if let Some(picture) = drawing.picture {
                let _ = events.send(Event::Picture(picture));
            }
            drawing.answer
        });
        return outcome.words("image", answer);
    }

    // The browser: the request read into the sheet the run works from.
    let mut understood = String::new();
    if let Some(reading) = reading {
        let sheet = wait_for(&reading, Duration::MAX, cancelled)?
            .ok_or_else(|| "The request could not be understood: the reading stopped".to_owned())
            .and_then(|sheet| sheet);
        let sheet = match sheet {
            Ok(sheet) => sheet,
            Err(error) => return outcome.broke(error),
        };
        understood = sheet.summary.clone();
        intake::apply(&sheet, &mut task);
        tell(events, &understood, &task);
    }
    let announced = task.start_url.clone();
    let carried = intake::carried(&task, &understood);
    // The conversation goes to the browser only when the message belongs to it.
    task.conversation = conversation_for_browser(routing.as_ref(), &told.browser);
    let gathering = route == Some(Route::Gather);
    let homeless = task.start_url.as_deref().is_none_or(search::is_home);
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
            "Opening the page the web search found",
            start.clone(),
        );
    }
    let drafting = match (found, looking) {
        (Some(online), _) => online.draft.map(Drafting::Ready),
        (None, Some(waiting)) => Some(Drafting::Coming(waiting)),
        (None, None) => None,
    };
    let leg = Leg {
        task,
        model: job.options.driving().to_owned(),
        journey: Journey {
            drafting,
            ..Journey::default()
        },
        by: "browser",
        carried: Some(carried),
    };
    browse(&job, leg, &folder, &outcome, window)
}

fn allowed_phrase(kind: Irreversible) -> &'static str {
    match kind {
        Irreversible::Send => "Sending or submitting",
        Irreversible::Post => "Posting",
        Irreversible::CreateAccount => "Creating an account",
        Irreversible::Attest => "Agreeing, certifying or signing for you",
        // Never kept: each is its own.
        Irreversible::Pay => "Paying",
        Irreversible::Delete => "Deleting",
    }
}

/// A run of the harness on the tab.
struct Leg {
    task: Task,
    /// The model that drives it.
    model: String,
    journey: Journey,
    by: &'static str,
    carried: Option<Carried>,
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
        .map_err(|why| format!("The answer could not be written: {why}"));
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

/// Runs the harness on the tab, and keeps how it ended in the chat.
fn browse(
    job: &Job,
    leg: Leg,
    folder: &Path,
    outcome: &Outcome<'_>,
    window: &Window,
) -> Result<String, String> {
    let Leg {
        task,
        model,
        mut journey,
        by,
        carried,
    } = leg;
    let cancelled = &*window.cancelled;
    let mut browser = TabBrowser::new(window.events.clone(), window.cancelled.clone())
        .with_vault(job.kit.clone());
    // A run that goes on with the chat works on the page as it is when it already shows where the
    // run starts: opening it again would lose what was typed on it.
    if let Some(url) = &task.start_url
        && (task.conversation.trim().is_empty() || !browser.shows(url))
        && let Err(error) = browser.open(url)
    {
        check(cancelled)?;
        return outcome.broke(format!("Could not open {url}: {}", error.message));
    }
    journey.chat = Some((outcome.chat.clone(), outcome.run.to_owned()));
    journey.start_url = task.start_url.clone();
    journey.keeping = job.grants.clone().map(|path| (path, job.goal.clone()));
    if !task.milestones.is_empty() {
        let _ = window.events.send(Event::Plan(Milestones::with_tools(
            &task.milestones,
            !task.tools.is_empty(),
        )));
    }
    let agent = agent(&job.options, &model, folder);
    let id = agent.start(task, job.options.profile.clone());
    let result = run(
        &agent,
        &id,
        &mut browser,
        &window.commands,
        &job.tools,
        &mut journey,
    );
    browser.release_pickers();
    browser.hide_cursor();
    agent.end(&id);
    if by == "browser" {
        let _ = window.events.send(Event::Draft(DraftNote::Settled {
            checked: journey.checked_draft,
        }));
    }
    let stopped = cancelled.load(Ordering::Acquire);
    match (&journey.last, &result) {
        (Some(last), _) => outcome.ran(by, last, &journey, &result, carried),
        // A run stopped while it waited for the person is theirs to go on with.
        (None, Err(_)) if stopped && journey.waiting.is_some() => {
            outcome.waiting(by, &journey, carried);
        }
        (None, Err(error)) if !stopped => {
            let _ = outcome.broke(error.clone());
        }
        _ => {}
    }
    result
}

/// The harness as the reference runner sets it up, with the models chosen in Settings.
fn agent(options: &RunOptions, model: &str, folder: &Path) -> Agent {
    let config = Config {
        history_tokens: history_budget(model),
        answer_waits: true,
        ..Config::default()
    };
    let mut agent = Agent::new(config, Box::new(options.client(model)))
        .with_trace_dir(folder)
        .with_decider(Box::new(options.decisions()));
    if let Some(writer) = options.summary().filter(|writer| *writer != model) {
        agent = agent.with_summarizer(Box::new(options.client(writer)));
    }
    if let Some(planner) = options.planning().filter(|planner| *planner != model) {
        agent = agent.with_planner(Box::new(options.client(planner)));
    }
    if let Some(stronger) = options.escalation().filter(|stronger| stronger != model) {
        agent = agent.with_escalation(Box::new(options.client(&stronger)));
    }
    agent
}

/// How a run ended, as the chat keeps it.
struct Outcome<'a> {
    chat: &'a Chat,
    run: &'a str,
    route: Option<Route>,
    started: Instant,
}

impl Outcome<'_> {
    fn ending(&self, by: &'static str, status: &'static str, text: String) -> Ending {
        Ending {
            route: self.route.map(route_name),
            by,
            status,
            text,
            seconds: self.started.elapsed().as_secs_f64(),
            ..Ending::default()
        }
    }

    fn record(&self, by: &'static str, status: &'static str, text: String) {
        self.chat.ended(self.run, self.ending(by, status, text));
    }

    /// An answer in words, or why none could be written.
    fn words(&self, by: &'static str, answer: Result<String, String>) -> Result<String, String> {
        match &answer {
            Ok(text) => self.record(by, "done", text.clone()),
            Err(why) => self.record(by, "failed", why.clone()),
        }
        answer
    }

    /// The run failed: it is kept as the runner's own failure, of no route.
    fn broke(&self, why: String) -> Result<String, String> {
        let mut ending = self.ending("runner", "failed", why.clone());
        ending.route = None;
        self.chat.ended(self.run, ending);
        Err(why)
    }

    /// A browser run that ended by itself.
    fn ran(
        &self,
        by: &'static str,
        last: &Step,
        journey: &Journey,
        result: &Result<String, String>,
        carried: Option<Carried>,
    ) {
        let report = last.report.as_ref();
        let text = match result {
            Ok(text) | Err(text) => text.clone(),
        };
        let mut ending = self.ending(by, if result.is_ok() { "done" } else { "stuck" }, text);
        ending.page = journey.page.clone();
        ending.quotes = report
            .map(|report| report.source.clone())
            .unwrap_or_default();
        ending.assumed = report
            .map(|report| report.assumed.clone())
            .unwrap_or_default();
        ending.stop = last.stop.as_ref().map(|stop| {
            serde_json::json!({"reason": stop.reason, "problem": stop.problem, "action": stop.action})
        });
        ending.cost = report.map_or(last.usage.cost, |report| report.usage.cost);
        ending.carried = carried;
        self.chat.ended(self.run, ending);
    }

    /// A run stopped while it waited for the person.
    fn waiting(&self, by: &'static str, journey: &Journey, carried: Option<Carried>) {
        let mut ending = self.ending(
            by,
            "need_person",
            journey.waiting.clone().unwrap_or_default(),
        );
        ending.page = journey.page.clone();
        ending.carried = carried;
        self.chat.ended(self.run, ending);
    }
}

/// The name of a route, as the thread writes it.
fn route_name(route: Route) -> String {
    serde_json::to_value(route)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// What the tools let the agent do, a line each, for the router to offer the apps' route with.
/// Every call of one waits for the person's yes.
fn offer(tools: &[Tool]) -> Vec<String> {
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

/// What the browser is told of the conversation: the record without what messages and events
/// said, unless the decision model said the message stands on its own, when it is told nothing.
fn conversation_for_browser(routing: Option<&Routing>, record: &str) -> String {
    match routing.and_then(|routing| routing.refers_back) {
        Some(weight) if weight < route::FOLLOW_UP_AT_LEAST => String::new(),
        _ => record.to_owned(),
    }
}

/// Writes the summary of a long conversation on a thread of its own, with a client of its own,
/// and says how many turns it covers once it is kept.
fn summarize(
    options: &RunOptions,
    chat: &Chat,
    run: &str,
    plan: sid_harness::thread::Plan,
) -> Receiver<Option<usize>> {
    let (sent, got) = mpsc::channel();
    let name = options
        .summary()
        .unwrap_or_else(|| options.driving())
        .to_owned();
    let writer: OpenRouter = options.provider.client_with(
        &name,
        "none",
        Box::new(UreqTransport::with_timeout(COMPACT_TIMEOUT)),
    );
    let (chat, run) = (chat.clone(), run.to_owned());
    thread::spawn(move || {
        let written = match compact::write(&writer, &plan) {
            Ok(written) => {
                chat.summarized(&run, written.text, &plan, &name);
                Some(plan.covered)
            }
            Err(error) => {
                eprintln!("Sid: the conversation could not be summarized: {error}");
                None
            }
        };
        let _ = sent.send(written);
    });
    got
}

/// Reads the request into its sheet on a thread of its own, while the router decides.
fn read(
    options: &RunOptions,
    task: &Task,
    conversation: &str,
    carried: Option<&Carried>,
) -> Receiver<Result<Sheet, String>> {
    let (sent, got) = mpsc::channel();
    let model = options.client(options.reader());
    let profile = options.profile.clone();
    let language = options.language.clone();
    let (goal, autonomy) = (task.goal.clone(), task.autonomy);
    let conversation = conversation.to_owned();
    let in_force = carried.map(intake::in_force).unwrap_or_default();
    thread::spawn(move || {
        let sheet = intake::understand_in_language(
            &model,
            &goal,
            &profile,
            &[],
            &conversation,
            &in_force,
            autonomy,
            &language,
        )
        .map_err(|error| format!("The request could not be understood: {error}"));
        let _ = sent.send(sheet);
    });
    got
}

/// The person sees what was understood of the request as soon as it is.
fn tell(events: &Sender<Event>, summary: &str, task: &Task) {
    let mut detail = Vec::new();
    if let Some(url) = task.start_url.as_deref().filter(|url| !url.is_empty()) {
        detail.push(format!("Starting at {url}"));
    }
    if !task.done_when.trim().is_empty() {
        detail.push(format!("Done when {}", task.done_when.trim()));
    }
    let text = match summary.trim() {
        "" => "Understood.",
        summary => summary,
    };
    note(events, text, detail.join("\n"));
}

fn note(events: &Sender<Event>, text: &str, detail: String) {
    let _ = events.send(Event::Note(Note {
        text: text.to_owned(),
        detail,
    }));
}

fn check(cancelled: &AtomicBool) -> Result<(), String> {
    if cancelled.load(Ordering::Acquire) {
        Err("Stopped.".into())
    } else {
        Ok(())
    }
}

/// What comes on `receiver` within `wait`, looking for a stop meanwhile; `None` when nothing came
/// in time or the sender went away.
fn wait_for<T>(
    receiver: &Receiver<T>,
    wait: Duration,
    cancelled: &AtomicBool,
) -> Result<Option<T>, String> {
    let deadline = Instant::now().checked_add(wait);
    loop {
        check(cancelled)?;
        let slice = deadline.map_or(Duration::from_millis(100), |deadline| {
            deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(100))
        });
        match receiver.recv_timeout(slice) {
            Ok(value) => return Ok(Some(value)),
            Err(RecvTimeoutError::Disconnected) => return Ok(None),
            Err(RecvTimeoutError::Timeout) => {
                if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                    return Ok(receiver.try_recv().ok());
                }
            }
        }
    }
}

/// How many tokens of history a run keeps before it folds the oldest, by the model that drives
/// it: a fifth of the model's window, within 30 000 and 80 000.
fn history_budget(model: &str) -> usize {
    let name = model.to_lowercase();
    let window: usize = if name.contains("gemini") {
        1_000_000
    } else if name.contains("claude") {
        200_000
    } else {
        128_000
    };
    (window / 5).clamp(30_000, 80_000)
}

/// A new folder for this run, named by the time it began, holding the request as it was typed.
fn run_folder(runs: &Path, goal: &str) -> Result<(PathBuf, String), String> {
    let failed = |error: std::io::Error| format!("Could not save the task: {error}");
    let mut bytes = [0u8; 2];
    getrandom::fill(&mut bytes).map_err(|error| format!("Could not save the task: {error}"))?;
    let now = crate::window::local_now();
    let name = format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:02x}{:02x}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        bytes[0],
        bytes[1]
    );
    let folder = runs.join(&name);
    fs::create_dir_all(&folder).map_err(failed)?;
    fs::write(folder.join("task.md"), goal).map_err(failed)?;
    Ok((folder, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_is_told_the_conversation_only_when_the_message_belongs_to_it() {
        let routed = |refers_back: Option<f64>| Routing {
            route: Route::Act,
            weights: Default::default(),
            usage: Default::default(),
            latency: Default::default(),
            attempts: 1,
            refers_back,
            apps_offered: false,
            followed: false,
            deep: None,
        };
        assert_eq!(
            conversation_for_browser(Some(&routed(Some(0.9))), "record"),
            "record"
        );
        assert_eq!(
            conversation_for_browser(Some(&routed(Some(0.1))), "record"),
            ""
        );
        assert_eq!(
            conversation_for_browser(Some(&routed(None)), "record"),
            "record"
        );
        assert_eq!(conversation_for_browser(None, "record"), "record");
        assert_eq!(history_budget("openai/gpt-6-luna"), 30_000);
        assert_eq!(history_budget("anthropic/claude-opus-5-5"), 40_000);
        assert_eq!(history_budget("google/gemini-3-pro"), 80_000);
    }

    #[test]
    fn the_router_is_offered_what_the_connected_apps_can_do() {
        let tool = |id: &str, kind, title: &str| Tool {
            id: id.into(),
            title: title.into(),
            description: "Does things".into(),
            kind,
        };
        let lines = offer(&[
            tool("gmail-1", ResourceKind::App, "Gmail"),
            tool("calendar-1", ResourceKind::App, "Calendar"),
            tool("mcp-1-0", ResourceKind::Mcp, "Notes · search"),
        ]);
        assert_eq!(
            lines,
            [
                route::OFFER_MAIL.to_owned(),
                route::OFFER_CALENDAR.to_owned(),
                format!("Notes · search (Does things) {}", route::ASKS_FIRST),
            ]
        );
        assert!(offer(&[]).is_empty());
    }

    #[test]
    fn each_run_gets_a_folder_of_its_own_with_the_task() {
        let temp = tempfile::tempdir().unwrap();
        let (folder, name) = run_folder(temp.path(), "Find the hours").unwrap();
        assert_eq!(
            fs::read_to_string(folder.join("task.md")).unwrap(),
            "Find the hours"
        );
        assert_eq!(name.len(), "20261204-101500-abcd".len(), "{name}");
    }
}
