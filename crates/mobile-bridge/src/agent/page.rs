//! The app's web view as the harness's page port (`sid_harness::browse::Page`, docs/agent-core.md
//! H4.2): what the app answers, in shapes Swift and Kotlin take (`MobilePage`), and the harness's
//! page script, which this side writes the calls of. The app runs a call as the body of an async
//! function in a content world of the agent's own and hands back its JSON as text; it takes the
//! page's picture, goes where it is told and opens the pages read out of sight. A web view has no
//! real input: the harness works the page by the page script's events instead, and what those
//! cannot do (a drag, a file to attach) is the person's (`Tab`, docs/agent-core.md H4.4).

mod site;

use std::sync::Arc;

use serde_json::{Value, json};
use sid_harness::{
    action::Kind,
    browse::{FileAsk, Frame, Input, Navigation, Page, PageError, PageId, SessionFetch, SitePage},
    page::SCRIPT,
};

/// One of the run's pages: its own tab, or one read out of sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobilePageId {
    Run,
    Research { index: u32 },
}

/// The page's main frame, as the web view shows it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileFrame {
    pub url: String,
    /// Which document the frame shows: a new one at each committed navigation.
    pub document: String,
    /// Why the last load failed, when it did.
    pub load_failure: Option<String>,
    /// The tab shows the app's start page, not a web page.
    pub start_page: bool,
}

/// Where the run's tab goes.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileNavigation {
    Load { url: String },
    Back,
    Forward,
    Reload { ignore_cache: bool },
    Stop,
}

/// Whether the run's tab can go back or forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileHistory {
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

/// Why the app could not do what the page was asked.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Error)]
pub enum PageFailure {
    Failed {
        reason: String,
    },
    /// No answer came in time.
    NoAnswer {
        reason: String,
    },
}

impl std::fmt::Display for PageFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed { reason } | Self::NoAnswer { reason } => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for PageFailure {}

impl From<PageFailure> for PageError {
    fn from(failure: PageFailure) -> Self {
        match failure {
            PageFailure::Failed { reason } => PageError::new(reason),
            PageFailure::NoAnswer { reason } => PageError::no_answer(reason),
        }
    }
}

/// The app's web view. The harness calls it from a run's own thread, never the main one: the app
/// hops to its main thread for the web view, and answers when it is done.
#[uniffi::export(with_foreign)]
pub trait MobilePage: Send + Sync {
    /// The page's main frame.
    fn frame(&self, page: MobilePageId) -> Result<MobileFrame, PageFailure>;
    /// Runs `body` as the body of an async function in the agent's content world of the page, and
    /// gives the text it returned; empty when it returned nothing.
    fn run_script(&self, page: MobilePageId, body: String) -> Result<String, PageFailure>;
    /// A JPEG of the page's viewport.
    fn picture(&self, page: MobilePageId) -> Result<Vec<u8>, PageFailure>;
    /// Where the run's tab goes.
    fn navigate(&self, to: MobileNavigation) -> Result<(), PageFailure>;
    fn history(&self) -> Result<MobileHistory, PageFailure>;
    /// Opens these pages out of sight, each in a web view of its own, to be read at once.
    fn open_research(&self, urls: Vec<String>) -> Result<(), PageFailure>;
    fn close_research(&self);
    /// The names, never the values, of the cookies the run's tab would send to `address`.
    fn cookie_names(&self, address: String) -> Result<Vec<String>, PageFailure>;
    /// Runs `body` as the body of an async function in the agent's content world of a web view of
    /// `origin` the app keeps out of sight for the run (opening `origin` + `path` first, with the run's
    /// tab's data store), and gives the text it returned; empty when it returned nothing. It may wait
    /// for the page to load, and then up to `timeout_ms` for the body.
    fn site_page(&self, origin: String, path: String, body: String, timeout_ms: u64) -> Result<String, PageFailure>;
    /// A look was taken, which the app may show.
    fn looked(&self);
}

/// The app's web view as the harness asks it.
pub(super) struct ForeignPage(pub Arc<dyn MobilePage>);

fn mobile(page: PageId) -> MobilePageId {
    match page {
        PageId::Run => MobilePageId::Run,
        PageId::Research(index) => MobilePageId::Research {
            index: u32::try_from(index).unwrap_or(u32::MAX),
        },
    }
}

/// The body of an async function that runs the page script's `operation` and returns its value as
/// JSON text, or nothing when it returned nothing.
pub(super) fn script_body(operation: &str, args: &Value) -> String {
    format!(
        "const value = await ({SCRIPT})({operation:?}, {args}); return value === undefined ? undefined : JSON.stringify(value);"
    )
}

impl Page for ForeignPage {
    fn frame(&self, page: PageId) -> Result<Frame, PageError> {
        let frame = self.0.frame(mobile(page))?;
        Ok(Frame {
            url: frame.url,
            document: frame.document,
            load_failure: frame.load_failure,
            start_page: frame.start_page,
        })
    }

    /// A content world is the agent's on every document: nothing is made ready.
    fn ready(&self, _page: PageId) -> Result<(), PageError> {
        Ok(())
    }

    fn script(&self, page: PageId, operation: &str, args: Value) -> Result<Value, PageError> {
        let text = self
            .0
            .run_script(mobile(page), script_body(operation, &args))?;
        match (page, text.as_str()) {
            // A page read out of sight that gave nothing is one not ready to read, as its reading
            // says in its own words.
            (PageId::Research(_), "") => Ok(Value::Null),
            (PageId::Run, "") => Err(PageError::new("The page observation was unavailable.")),
            (_, text) => {
                serde_json::from_str(text).map_err(|error| PageError::new(error.to_string()))
            }
        }
    }

    fn picture(&self, page: PageId) -> Result<Vec<u8>, PageError> {
        Ok(self.0.picture(mobile(page))?)
    }

    fn real_input(&self) -> bool {
        false
    }

    fn input(&self, _input: Input) -> Result<(), PageError> {
        Err(PageError::new("This page takes no real input."))
    }

    fn navigate(&self, to: Navigation) -> Result<Value, PageError> {
        let to = match to {
            Navigation::Load(url) => MobileNavigation::Load { url },
            Navigation::Back => MobileNavigation::Back,
            Navigation::Forward => MobileNavigation::Forward,
            Navigation::Reload { ignore_cache } => MobileNavigation::Reload { ignore_cache },
            Navigation::Stop => MobileNavigation::Stop,
            Navigation::Find { .. } => return Err(PageError::new("This browser has no find bar.")),
        };
        self.0.navigate(to)?;
        Ok(json!({}))
    }

    fn tab_state(&self) -> Result<Value, PageError> {
        let history = self.0.history()?;
        Ok(json!({"canGoBack": history.can_go_back, "canGoForward": history.can_go_forward}))
    }

    fn tabs(&self) -> Result<Value, PageError> {
        Ok(json!([]))
    }

    fn tab(&self, _action: &Kind) -> Result<Value, PageError> {
        Err(PageError::new("The run has one tab here."))
    }

    fn open_research(&self, urls: Vec<String>) -> Result<Value, PageError> {
        self.0.open_research(urls)?;
        Ok(json!({}))
    }

    fn close_research(&self) {
        self.0.close_research();
    }

    fn files(&self, _ask: FileAsk) -> Result<Value, PageError> {
        Err(PageError::new(
            "A file cannot be handed to the page here: ask the person to attach it on the page, then go on.",
        ))
    }

    fn session_fetch(&self, request: SessionFetch) -> Result<Value, PageError> {
        site::fetch(&*self.0, request)
    }

    fn site_page(&self, call: SitePage) -> Result<Value, PageError> {
        site::run(&*self.0, call)
    }

    fn session_cookies(&self, address: &str) -> Result<Value, PageError> {
        let names = self.0.cookie_names(address.to_owned())?;
        Ok(json!({ "cookies": names }))
    }

    fn looked(&self) {
        self.0.looked();
    }
}
