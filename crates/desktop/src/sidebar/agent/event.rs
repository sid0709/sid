//! What a run tells the sidebar while it works, and what it asks of it: the requests its thread sends, and the lines the
//! sidebar shows.

use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use browser_core::{NavigationCommand, TabId};
use engine_cef::{PageReply, PageRequest};
use serde_json::Value;
pub(crate) use sid_harness::conduct::toolbox::DataAsk;
use sid_harness::{
    action::Kind,
    mission::{Teller, Told},
};

use super::{parts::NewPart, pictures};

pub(crate) enum Event {
    Page(PageRequest, Sender<PageReply>),
    /// A session script's request, sent by Chromium with the run's tab's storage and no page.
    SessionFetch(engine_cef::SessionRequest, Sender<PageReply>),
    /// The names (never the values) of the cookies the run's tab would send to this address.
    SessionLogin(String, Sender<PageReply>),
    Navigate(NavigationCommand, Sender<PageReply>),
    Tabs(Sender<PageReply>),
    /// The person's own browser data, asked by a tool of the run (`tools/browser_data.rs`): the
    /// window answers from the profile.
    BrowserData(DataAsk, Sender<PageReply>),
    /// The run's tab as Sid's tab strip shows it: its address and title, and whether it can go back or forward. Sid keeps these
    /// itself, so nothing is asked of the page: Chromium's history (`PageRequest::NavigationHistory`), asked at each look, went
    /// unanswered on web pages, and every look waited out the 10 seconds a page request is given.
    TabState(Sender<PageReply>),
    TabAction(Kind, Sender<PageReply>),
    /// A part of the task begins beside the others: it needs a tab of its own (`parts.rs`).
    Beside(NewPart),
    /// Said by a part, on its own channel, as it is over: whether its tab is left for the person.
    Over(bool),
    /// The files the run's tabs gave the browser (`cef_page/downloads.rs`); with an address, that file is downloaded first.
    Downloads(Option<String>, Sender<PageReply>),
    OpenResearch(Vec<String>, Sender<PageReply>),
    /// A request on the page of a site the run's skills reach, kept out of sight (`site_pages.rs`):
    /// the site's origin, the address on it to open first, and the request.
    SitePage((String, String), PageRequest, Sender<PageReply>),
    /// The run is done with a page it had opened out of sight (one it printed): the address it was opened at.
    LeavePage(String),
    ResearchPage(usize, PageRequest, Sender<PageReply>),
    CloseResearch,
    CursorWorld(i64),
    /// What the run tells the person (docs/agent-core.md): the window records it as a change
    /// of the chat's mission.
    Told(Told),
    Finished(Result<String, String>),
    /// The image of a picture the run made, decoded on the run's thread, ahead of the `Told`
    /// that names its file.
    Shown(pictures::Picture),
    /// The run's tab as its last look saw it, made on the run's thread: Full Agent's mission
    /// card and page show it. No change of the mission.
    Preview(pictures::Preview),
    /// Where the run moved the cursor the person sees it by on its tab, in the page's CSS
    /// pixels, and whether it pressed there; none when it put the cursor away. Full Agent
    /// draws it over the tab's picture. No change of the mission.
    Cursor(Option<(f64, f64, bool)>),
    TabChanged,
    TabPreload(TabId, String),
    ResearchPreload(Vec<(TabId, String)>),
    Observed,
}

impl Event {
    /// The event's name, for a line of the diagnostics log. Every kind is named here with no
    /// catch-all, so whoever adds one is told by the compiler to name it, and to see who shows it.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Page(..) => "page",
            Self::SessionFetch(..) => "session_fetch",
            Self::SessionLogin(..) => "session_login",
            Self::Navigate(..) => "navigate",
            Self::Tabs(..) => "tabs",
            Self::BrowserData(..) => "browser_data",
            Self::TabState(..) => "tab_state",
            Self::TabAction(..) => "tab_action",
            Self::Beside(..) => "beside",
            Self::Over(..) => "over",
            Self::Downloads(..) => "downloads",
            Self::OpenResearch(..) => "open_research",
            Self::SitePage(..) => "site_page",
            Self::LeavePage(..) => "leave_page",
            Self::ResearchPage(..) => "research_page",
            Self::CloseResearch => "close_research",
            Self::CursorWorld(..) => "cursor_world",
            Self::Told(told) => told.name(),
            Self::Finished(..) => "finished",
            Self::Shown(..) => "shown",
            Self::Preview(..) => "preview",
            Self::Cursor(..) => "cursor",
            Self::TabChanged => "tab_changed",
            Self::TabPreload(..) => "tab_preload",
            Self::ResearchPreload(..) => "research_preload",
            Self::Observed => "observed",
        }
    }
}

/// Where the run's parts that the harness runs (its web search, its watched model calls) tell
/// the window what they do: as `Event::Told`, on the run's channel.
pub(crate) fn teller(events: &Sender<Event>) -> Teller {
    let events = events.clone();
    Teller::new(move |told| {
        // A picture is shown from its file: its image is decoded here, on the run's thread, and
        // goes ahead of what names it. One that does not decode is not shown.
        if let Told::Picture(path) = &told {
            let Some(image) = std::fs::read(path)
                .ok()
                .and_then(|bytes| pictures::shown(&bytes))
            else {
                return;
            };
            let _ = events.send(Event::Shown(pictures::Picture {
                image,
                path: path.clone(),
            }));
        }
        let _ = events.send(Event::Told(told));
    })
}

/// How long the sidebar is given to say what the run's tab shows (`Event::TabState`): it answers from its own tab strip, at once.
const TAB_STATE_WAIT: Duration = Duration::from_secs(2);

/// The run's tab as Sid's tab strip shows it (`Event::TabState`); none when the sidebar does not answer in time.
pub(crate) fn tab_state(events: &Sender<Event>) -> Option<Value> {
    let (reply, answer) = mpsc::channel();
    events.send(Event::TabState(reply)).ok()?;
    answer.recv_timeout(TAB_STATE_WAIT).ok()?.ok()
}
