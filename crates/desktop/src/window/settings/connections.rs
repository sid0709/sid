//! Settings > Connected Apps, as the window answers it (docs/connected-apps.md): the person's
//! sign-ins are checked when the page is opened, and again as a sign-in tab it opened moves on or
//! closes. The harness makes the check (`sid_harness::connect::check`) on a thread of its own; each
//! of its asks comes to the window, which hands it to the engine with the profile's storage and no
//! page, and the engine's answer goes back to the thread. The window decides nothing of the page.

use std::{
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

use browser_core::{NavigationCommand, TabId};
use engine_cef::{PageReply, SessionRequest};
use gpui::{Context, Window};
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
    /// The asks of the check under way, and the tab whose storage answers them.
    check: Option<(Receiver<Ask>, TabId)>,
    /// Another check is due once the one under way is done.
    again: bool,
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
    /// Whether a check is under way, which keeps the window's ticks quick.
    pub(in crate::window) fn busy(&self) -> bool {
        self.check.is_some()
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
        if self.connections.check.is_some() {
            self.connections.again = true;
        } else {
            self.check_connections(cx);
        }
    }

    /// Hands the engine what the check under way asked since the last poll.
    fn answer_connect_asks(&mut self) {
        let Some((asks, tab)) = &self.connections.check else {
            return;
        };
        let tab = *tab;
        while let Ok(ask) = asks.try_recv() {
            match ask {
                Ask::Cookies(address, reply) => self.engine.cookie_names(tab, &[address], reply),
                Ask::Fetch(request, reply) => self.engine.session_fetch(tab, request, reply),
            }
        }
    }

    /// Starts a check with the storage of the tab in front (the settings page's, or the sign-in
    /// tab's: the profile's own), on a thread of its own; the pages are drawn again when it is done.
    fn check_connections(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.active().map(|tab| tab.id) else {
            return;
        };
        let (asks, heard) = mpsc::channel();
        let (done, found) = futures::channel::oneshot::channel();
        self.connections.check = Some((heard, tab));
        self.connections.again = false;
        let started = std::thread::Builder::new()
            .name("connected-apps".into())
            .spawn(move || {
                let _ = done.send(connect::check(&mut Asking(asks)));
            });
        if started.is_err() {
            self.connections.check = None;
            return;
        }
        cx.spawn(async move |browser, cx| {
            let found = found.await;
            let _ = browser.update(cx, |browser, cx| {
                browser.connections.check = None;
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

    /// Draws Connected Apps again wherever it is open.
    fn redraw_connected_apps(&self) {
        for tab in self.tabs.iter().filter(|tab| tab.address.starts_with(PAGE)) {
            self.engine.command(tab.id, NavigationCommand::Reload);
        }
    }
}
