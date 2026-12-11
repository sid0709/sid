//! What a run tells the sidebar while it works, and what it asks of it: the requests its thread sends, and the lines the
//! sidebar shows.

use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use browser_core::{NavigationCommand, TabId};
use engine_cef::{PageReply, PageRequest};
use serde_json::Value;
use sid_harness::{action::Kind, learn::Proposal, run::Question};

use super::pictures;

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
    OpenResearch(Vec<String>, Sender<PageReply>),
    ResearchPage(usize, PageRequest, Sender<PageReply>),
    CloseResearch,
    CursorWorld(i64),
    Progress(String),
    /// What the run is held up by, as the header shows it while it lasts; none when the wait is over.
    Status(Option<String>),
    Resources(Vec<sid_harness::resource::ResourceEvent>),
    Plan(sid_harness::milestones::Milestones),
    Action(String),
    Question(Question),
    Paused(String),
    /// The run has nothing else left to do, and waits for the answer to this question.
    Awaiting(String),
    /// The wait for the person is over, and the run goes on.
    Resumed,
    /// Answers the run typed that the vault does not have, which the person may keep.
    Proposals(Vec<Proposal>),
    /// A yes-or-no question about the person that the run stopped on.
    Fact(String),
    Finished(Result<String, String>),
    Picture(pictures::Picture),
    /// A line of what the run is doing, such as what it understood of the request.
    Note(Note),
    /// The answer a web search drafted, while it is checked on its page.
    Draft(DraftNote),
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
            Self::OpenResearch(..) => "open_research",
            Self::ResearchPage(..) => "research_page",
            Self::CloseResearch => "close_research",
            Self::CursorWorld(..) => "cursor_world",
            Self::Progress(..) => "progress",
            Self::Status(..) => "status",
            Self::Resources(..) => "resources",
            Self::Plan(..) => "plan",
            Self::Action(..) => "action",
            Self::Question(..) => "question",
            Self::Paused(..) => "paused",
            Self::Awaiting(..) => "awaiting",
            Self::Resumed => "resumed",
            Self::Proposals(..) => "proposals",
            Self::Fact(..) => "fact",
            Self::Finished(..) => "finished",
            Self::Picture(..) => "picture",
            Self::Note(..) => "note",
            Self::Draft(..) => "draft",
            Self::TabChanged => "tab_changed",
            Self::TabPreload(..) => "tab_preload",
            Self::ResearchPreload(..) => "research_preload",
            Self::Observed => "observed",
        }
    }
}

/// What a run's tool asks of the browser's own data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DataAsk {
    /// The visits whose title or address hold all these words (the latest when there are none),
    /// the newest first.
    History(String),
    /// The bookmarks whose title, address or folder hold all these words (all when none).
    Bookmarks(String),
    /// Bookmarks a web page.
    AddBookmark { title: String, url: String },
}

pub(crate) struct Note {
    pub text: String,
    pub detail: String,
}

pub(crate) enum DraftNote {
    /// The answer as the search is still writing it.
    Writing(String),
    /// What was shown as it was written is taken back.
    Withdrawn,
    /// The answer the search found, being checked on its page.
    Checking {
        answer: String,
        url: String,
        title: String,
    },
    /// The browser run ended; `checked` when the page confirmed the draft.
    Settled { checked: bool },
}

/// How long the sidebar is given to say what the run's tab shows (`Event::TabState`): it answers from its own tab strip, at once.
const TAB_STATE_WAIT: Duration = Duration::from_secs(2);

/// The run's tab as Sid's tab strip shows it (`Event::TabState`); none when the sidebar does not answer in time.
pub(crate) fn tab_state(events: &Sender<Event>) -> Option<Value> {
    let (reply, answer) = mpsc::channel();
    events.send(Event::TabState(reply)).ok()?;
    answer.recv_timeout(TAB_STATE_WAIT).ok()?.ok()
}
