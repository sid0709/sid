//! Settings > Connected Apps, as the window answers it (docs/connected-apps.md): the person's
//! sign-ins are checked when the page is opened, and again as a sign-in tab it opened moves on or
//! closes. The harness makes the check (`sid_harness::connect::check`) on a thread of its own; each
//! of its asks comes to the window, which hands it to the engine with the profile's storage and no
//! page, and the engine's answer goes back to the thread. The window decides nothing of the page.
//! Other jobs of the harness that read with the browser's sign-in and no page (the Today rail's
//! calendars) ask the same way, through `session_port`.

use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    time::{Duration, Instant},
};

use browser_core::{NavigationCommand, TabId};
use engine_cef::{PageReply, SessionRequest};
use gpui::{AppContext as _, Context, Window};
use serde_json::Value;
use sid_harness::{browse::SessionFetch, connect};

use crate::window::BrowserWindow;

/// How long a page opened again shows what was found before the sign-ins are checked again.
const FRESH: Duration = Duration::from_secs(20);
/// How long a sign-in tab is watched for the person to finish.
const WATCH_FOR: Duration = Duration::from_secs(600);
/// How long one ask of a check waits for the engine.
const COOKIES_WAIT: Duration = Duration::from_secs(10);
const FETCH_WAIT: Duration = Duration::from_secs(20);
/// The page whose tabs are drawn again when a check is done.
const PAGE: &str = "sid://settings/connected-apps";

/// One ask of a check, for the window to hand the engine.
enum Ask {
    Cookies(String, Sender<PageReply>),
    Fetch(SessionRequest, Sender<PageReply>),
}

/// The window's part of Connected Apps.
#[derive(Default)]
pub(in crate::window) struct Connections {
    /// The asks of the jobs under way (a check, a read of the calendars), each with the tab whose
    /// storage answers them, until the job lets its port go.
    bridges: Vec<(Receiver<Ask>, TabId)>,
    /// A check is under way.
    checking: bool,
    /// Another check is due once the one under way is done.
    again: bool,
    /// The Google accounts once connected with OAuth were revoked and forgotten in this window
    /// (`services::google::retire`).
    retired: bool,
    /// A tab opened to sign in.
    sign_in: Option<SignIn>,
    checked: Option<Instant>,
}

/// A tab opened to sign in: the address it starts on until the person signed in, the address it
/// was last seen on, and when it opened.
struct SignIn {
    tab: TabId,
    away_from: String,
    last: String,
    since: Instant,
}

impl Connections {
    /// Whether a job asks through the window, which keeps the window's ticks quick.
    pub(in crate::window) fn busy(&self) -> bool {
        !self.bridges.is_empty()
    }
}

/// The harness's port, answered by the window through the asks.
struct Asking(Sender<Ask>);

impl Asking {
    fn ask(&self, ask: Ask, answer: &Receiver<PageReply>, wait: Duration) -> Result<Value, String> {
        self.0
            .send(ask)
            .map_err(|_| "The window has closed.".to_owned())?;
        answer
            .recv_timeout(wait)
            .map_err(|_| "The browser did not answer.".to_owned())?
    }
}

impl connect::Port for Asking {
    fn session_cookies(&mut self, address: &str) -> Result<Value, String> {
        let (reply, answer) = mpsc::channel();
        self.ask(
            Ask::Cookies(address.to_owned(), reply),
            &answer,
            COOKIES_WAIT,
        )
    }

    fn session_fetch(&mut self, request: SessionFetch) -> Result<Value, String> {
        let (reply, answer) = mpsc::channel();
        let request = SessionRequest {
            url: request.url,
            method: request.method,
            body: request.body,
            headers: request.headers,
        };
        self.ask(Ask::Fetch(request, reply), &answer, FETCH_WAIT)
    }
}

impl BrowserWindow {
    /// Opens a site's sign-in in a new tab in front; the sign-ins are checked again as it moves on.
    pub(super) fn connect_sign_in(
        &mut self,
        address: String,
        away_from: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_popup();
        let tab = self.tabs.open(address.clone());
        self.selection_changed(window, cx);
        self.focus_page(window);
        cx.notify();
        self.connections.sign_in = Some(SignIn {
            tab,
            away_from,
            last: address,
            since: Instant::now(),
        });
    }

    /// Each poll: hands the engine the asks of the check under way, follows a sign-in tab, and
    /// checks the sign-ins when the page was opened or the sign-in tab moved on or closed.
    pub(in crate::window) fn watch_connections(&mut self, cx: &mut Context<Self>) {
        self.watch_mcp_sign_in_tab();
        self.answer_connect_asks();
        self.retire_google_grants(cx);
        let opened = self.internal_pages.take_connect_opened();
        let mut due = opened
            && self
                .connections
                .checked
                .is_none_or(|at| at.elapsed() >= FRESH);
        let mut done_watching = false;
        if let Some(sign_in) = self.connections.sign_in.as_mut() {
            match self.tabs.iter().find(|tab| tab.id == sign_in.tab) {
                None => {
                    due = true;
                    done_watching = true;
                }
                Some(tab) if tab.address != sign_in.last => {
                    sign_in.last.clone_from(&tab.address);
                    due |= !tab.address.is_empty() && !tab.address.starts_with(&sign_in.away_from);
                }
                Some(_) => {}
            }
            done_watching |= sign_in.since.elapsed() >= WATCH_FOR;
        }
        if done_watching {
            self.connections.sign_in = None;
        }
        if !due {
            return;
        }
        if self.connections.checking {
            self.connections.again = true;
        } else {
            self.check_connections(cx);
        }
    }

    /// A port to the profile's storage with no page, for a job of the harness on a thread of its
    /// own: its asks are answered at each poll with the storage of the tab in front (the profile's
    /// own), until the job lets the port go. None with no tab.
    pub(crate) fn session_port(&mut self) -> Option<Box<dyn connect::Port + Send>> {
        let tab = self.tabs.active().map(|tab| tab.id)?;
        let (asks, heard) = mpsc::channel();
        self.connections.bridges.push((heard, tab));
        Some(Box::new(Asking(asks)))
    }

    /// Hands the engine what the jobs under way asked since the last poll, and forgets a job that
    /// let its port go.
    fn answer_connect_asks(&mut self) {
        let engine = &mut self.engine;
        self.connections.bridges.retain(|(asks, tab)| {
            loop {
                match asks.try_recv() {
                    Ok(Ask::Cookies(address, reply)) => {
                        engine.cookie_names(*tab, &[address], reply)
                    }
                    Ok(Ask::Fetch(request, reply)) => engine.session_fetch(*tab, request, reply),
                    Err(TryRecvError::Empty) => break true,
                    Err(TryRecvError::Disconnected) => break false,
                }
            }
        });
    }

    /// Starts a check with the storage of the tab in front (the settings page's, or the sign-in
    /// tab's: the profile's own), on a thread of its own; the pages are drawn again when it is done.
    fn check_connections(&mut self, cx: &mut Context<Self>) {
        let Some(mut port) = self.session_port() else {
            return;
        };
        let (done, found) = futures::channel::oneshot::channel();
        self.connections.checking = true;
        self.connections.again = false;
        let started = std::thread::Builder::new()
            .name("connected-apps".into())
            .spawn(move || {
                let _ = done.send(connect::check(&mut *port));
            });
        if started.is_err() {
            self.connections.checking = false;
            return;
        }
        cx.spawn(async move |browser, cx| {
            let found = found.await;
            let _ = browser.update(cx, |browser, cx| {
                browser.connections.checking = false;
                browser.connections.checked = Some(Instant::now());
                if let Ok(found) = found {
                    browser.internal_pages.set_connect_found(found);
                    browser.redraw_connected_apps();
                }
                if std::mem::take(&mut browser.connections.again) {
                    browser.check_connections(cx);
                }
            });
        })
        .detach();
    }

    /// Once a window has its private store: the Google accounts connected with OAuth before
    /// Google's apps were read with the browser's sign-in are revoked at Google and forgotten
    /// (docs/connected-apps.md §8), on a thread of its own.
    fn retire_google_grants(&mut self, cx: &mut Context<Self>) {
        if self.connections.retired {
            return;
        }
        let Some(store) = self.private_store() else {
            return;
        };
        self.connections.retired = true;
        cx.background_spawn(async move {
            match crate::services::google::retire(&store) {
                Ok(0) => {}
                Ok(retired) => eprintln!(
                    "Sid: revoked and forgot {retired} Google account(s) once connected with OAuth."
                ),
                Err(error) => eprintln!(
                    "Sid: could not forget the Google accounts once connected with OAuth: {error}"
                ),
            }
        })
        .detach();
    }

    /// Draws Connected Apps again wherever it is open.
    fn redraw_connected_apps(&self) {
        for tab in self.tabs.iter().filter(|tab| tab.address.starts_with(PAGE)) {
            self.engine.command(tab.id, NavigationCommand::Reload);
        }
    }
}
