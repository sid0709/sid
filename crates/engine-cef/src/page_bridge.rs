//! A narrow channel from web pages to the browser for what the system shows on their behalf:
//! notifications a site may show, whether it is playing media, and the sign-ins it sends, which
//! the browser offers to save.
//!
//! The renderer gives each web page's main frame a bridge function before the page's own
//! scripts run. Reports arrive here on the browser's main thread and wait, keyed by Chromium's
//! browser ID, until the window that holds the page takes them. Tab IDs are not unique across
//! windows, so they cannot key this queue.

use std::{
    cell::RefCell,
    collections::HashMap,
    time::{Duration, Instant},
};

use browser_core::TabId;
use cef::*;
use serde::Deserialize;

const MESSAGE: &str = "sid-page-bridge";
/// Reports longer than this are dropped in the renderer, before they cross processes.
const MAX_PAYLOAD: usize = 4096;
/// Unclaimed reports a page may queue.
const MAX_PENDING: usize = 64;
/// The shortest gap between two notifications from one page.
const NOTIFICATION_INTERVAL: Duration = Duration::from_millis(500);
/// Reports no window claimed in this time belong to pages that have gone.
const STALE: Duration = Duration::from_secs(10);
const MAX_TITLE: usize = 256;
const MAX_BODY: usize = 1024;
const MAX_USER: usize = 256;
const MAX_PASSWORD: usize = 512;
/// The points of a gesture's path a report keeps.
const MAX_GESTURE_POINTS: usize = 128;

/// What a page reported through the bridge.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PageEvent {
    /// The page showed a web notification while it holds the notification permission.
    Notification {
        /// The page's host, taken from the frame here rather than from the page's report.
        #[serde(skip)]
        site: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        body: String,
        #[serde(default)]
        tag: String,
    },
    /// The page's media started, paused or stopped. `playing` is true while something plays;
    /// `active` is true while the page has media the person can resume (playing, or paused part
    /// way). A page that has played nothing reports neither, which is how the browser knows to
    /// show no media button for it.
    Media {
        playing: bool,
        #[serde(default)]
        active: bool,
        #[serde(default)]
        title: String,
    },
    /// The page sent a sign-in: a user name and password, to offer to save. HTTPS pages only.
    Login {
        /// The page's origin, taken from the frame here rather than from the page's report.
        #[serde(skip)]
        origin: String,
        #[serde(default)]
        user: String,
        #[serde(default)]
        password: String,
    },
    /// A field for a new password took the keyboard, to offer a strong password.
    NewPassword {
        #[serde(skip)]
        origin: String,
    },
    /// A sign-in, card or address field took the keyboard, to suggest a saved entry. Nothing
    /// the page holds comes with it.
    #[serde(rename = "fillfield")]
    FillField {
        #[serde(skip)]
        origin: String,
        field: FillField,
    },
    /// The right button went down on the page, came up, or was let go of some other way, while
    /// mouse gestures are on for the page. `points` is the path it took, in page pixels.
    Gesture {
        /// `down`, `up` or `cancel`.
        phase: String,
        /// Whether the pointer went as far as a gesture needs.
        #[serde(default)]
        far: bool,
        #[serde(default)]
        points: Vec<[i32; 2]>,
    },
}

/// What kind of form a focused field belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FillField {
    Login,
    Email,
    Card,
    Address,
    /// A verification code's field.
    Code,
}

// The password never reaches a log through a debug print.
impl std::fmt::Debug for PageEvent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Notification { site, title, .. } => formatter
                .debug_struct("Notification")
                .field("site", site)
                .field("title", title)
                .finish_non_exhaustive(),
            Self::Media {
                playing, active, ..
            } => formatter
                .debug_struct("Media")
                .field("playing", playing)
                .field("active", active)
                .finish_non_exhaustive(),
            Self::Login { origin, .. } => formatter
                .debug_struct("Login")
                .field("origin", origin)
                .finish_non_exhaustive(),
            Self::NewPassword { origin } => formatter
                .debug_struct("NewPassword")
                .field("origin", origin)
                .finish(),
            Self::Gesture { phase, far, .. } => formatter
                .debug_struct("Gesture")
                .field("phase", phase)
                .field("far", far)
                .finish_non_exhaustive(),
            Self::FillField { origin, field } => formatter
                .debug_struct("FillField")
                .field("origin", origin)
                .field("field", field)
                .finish(),
        }
    }
}

impl PageEvent {
    fn clip(&mut self) {
        match self {
            Self::Notification {
                title, body, tag, ..
            } => {
                clip(title, MAX_TITLE);
                clip(body, MAX_BODY);
                clip(tag, MAX_TITLE);
            }
            Self::Media { title, .. } => clip(title, MAX_TITLE),
            Self::Login { user, .. } => clip(user, MAX_USER),
            Self::NewPassword { .. } | Self::FillField { .. } | Self::Gesture { .. } => {}
        }
    }
}

/// The origin of a page on HTTPS, the only pages whose sign-ins are offered for saving.
fn secure_origin(address: &str) -> Option<String> {
    url::Url::parse(address)
        .ok()
        .filter(|address| address.scheme() == "https")
        .map(|address| address.origin().ascii_serialization())
}

fn clip(text: &mut String, limit: usize) {
    if let Some((end, _)) = text.char_indices().nth(limit) {
        text.truncate(end);
    }
}

struct Pending {
    browser: i32,
    event: PageEvent,
    at: Instant,
}

#[derive(Default)]
struct Queue {
    pending: Vec<Pending>,
    last_notification: HashMap<i32, Instant>,
}

impl Queue {
    fn push(&mut self, browser: i32, event: PageEvent, now: Instant) {
        self.pending
            .retain(|item| now.duration_since(item.at) < STALE);
        self.last_notification
            .retain(|_, at| now.duration_since(*at) < NOTIFICATION_INTERVAL);
        match event {
            PageEvent::Notification { .. } => {
                if self.last_notification.contains_key(&browser) {
                    return;
                }
                self.last_notification.insert(browser, now);
            }
            // Only the latest playback state matters, so it replaces any still waiting.
            PageEvent::Media { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::Media { .. })
            }),
            // Only the latest sign-in a page sent is offered.
            PageEvent::Login { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::Login { .. })
            }),
            PageEvent::NewPassword { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::NewPassword { .. })
            }),
            PageEvent::FillField { .. } => self.pending.retain(|item| {
                item.browser != browser || !matches!(item.event, PageEvent::FillField { .. })
            }),
            // The button going down and coming up both count, in order.
            PageEvent::Gesture { .. } => {}
        }
        if self
            .pending
            .iter()
            .filter(|item| item.browser == browser)
            .count()
            < MAX_PENDING
        {
            self.pending.push(Pending {
                browser,
                event,
                at: now,
            });
        }
    }

    fn take(&mut self, tab_for: impl Fn(i32) -> Option<TabId>) -> Vec<(TabId, PageEvent)> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        let mut taken = Vec::new();
        let mut kept = Vec::new();
        for item in std::mem::take(&mut self.pending) {
            match tab_for(item.browser) {
                Some(tab) => taken.push((tab, item.event)),
                None => kept.push(item),
            }
        }
        self.pending = kept;
        taken
    }
}

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::default();
}

/// Queues a bridge message from a page's renderer. Returns whether the message was the bridge's.
pub(crate) fn receive(browser: &Browser, frame: &Frame, message: &ProcessMessage) -> bool {
    if CefString::from(&message.name()).to_string() != MESSAGE {
        return false;
    }
    let payload = message
        .argument_list()
        .map(|args| CefString::from(&args.string(0)).to_string())
        .unwrap_or_default();
    if frame.is_main() != 1 {
        return true;
    }
    let Ok(mut event) = serde_json::from_str::<PageEvent>(&payload) else {
        return true;
    };
    let address = CefString::from(&frame.url()).to_string();
    match &mut event {
        PageEvent::Notification { site, .. } => {
            // The renderer is not trusted with the permission: the site's setting is checked here.
            let host = url::Url::parse(&address)
                .ok()
                .and_then(|address| address.host_str().map(str::to_owned));
            match host {
                Some(host) if notifications_allowed(browser, &address) => *site = host,
                _ => return true,
            }
        }
        PageEvent::Login {
            origin, password, ..
        } => match secure_origin(&address) {
            Some(secure) if !password.is_empty() && password.chars().count() <= MAX_PASSWORD => {
                *origin = secure;
            }
            _ => return true,
        },
        PageEvent::NewPassword { origin } | PageEvent::FillField { origin, .. } => {
            match secure_origin(&address) {
                Some(secure) => *origin = secure,
                None => return true,
            }
        }
        PageEvent::Media { .. } => {}
        PageEvent::Gesture { phase, points, .. } => {
            if !matches!(phase.as_str(), "down" | "up" | "cancel") {
                return true;
            }
            points.truncate(MAX_GESTURE_POINTS);
        }
    }
    event.clip();
    let id = browser.identifier();
    QUEUE.with_borrow_mut(|queue| queue.push(id, event, Instant::now()));
    true
}

/// Takes the queued reports of the pages `tab_for` knows, as the tabs it names.
pub(crate) fn take(tab_for: impl Fn(i32) -> Option<TabId>) -> Vec<(TabId, PageEvent)> {
    QUEUE.with_borrow_mut(|queue| queue.take(tab_for))
}

fn notifications_allowed(browser: &Browser, address: &str) -> bool {
    let address = CefString::from(address);
    let Some(context) = browser.host().and_then(|host| host.request_context()) else {
        return false;
    };
    context.content_setting(
        Some(&address),
        Some(&address),
        ContentSettingTypes::NOTIFICATIONS,
    ) == ContentSettingValues::ALLOW
}

pub(crate) use renderer::install;

/// The renderer process's handler on the systems where Developer Tools are not embedded (Linux;
/// macOS and Windows use the one in `inspector`, which installs the bridge as well): it only gives
/// each web page's main frame the bridge. It is compiled everywhere, so that a macOS or Windows
/// build checks it too.
mod bridge_renderer {
    #![cfg_attr(any(target_os = "macos", target_os = "windows"), allow(dead_code))]

    use cef::*;

    pub(crate) fn render_handler() -> RenderProcessHandler {
        BridgeRenderer::new()
    }

    wrap_render_process_handler! {
        struct BridgeRenderer;

        impl RenderProcessHandler {
            fn on_process_message_received(
                &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
                source: ProcessId, message: Option<&mut ProcessMessage>,
            ) -> i32 {
                crate::history_text::render(frame.as_deref(), source, message.as_deref())
            }

            fn on_context_created(
                &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>,
                context: Option<&mut V8Context>,
            ) {
                if let (Some(frame), Some(context)) = (frame, context) {
                    super::install(frame, context);
                }
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) use bridge_renderer::render_handler;

/// The renderer side: the bridge function and the script that wraps the page's APIs.
mod renderer {
    use cef::*;

    use super::{MAX_PAYLOAD, MESSAGE};

    const FUNCTION: &str = "sidPageBridge";
    const SCRIPT: &str = include_str!("page_bridge.js");

    /// Gives a web page's main frame the bridge, then runs the script that wraps Notification
    /// and reports media playback. Called as the frame's context is created, before any of the
    /// page's scripts; the script removes the global so the page cannot call it directly.
    pub(crate) fn install(frame: &Frame, context: &V8Context) {
        let address = CefString::from(&frame.url()).to_string();
        if frame.is_main() != 1
            || !(address.starts_with("http://") || address.starts_with("https://"))
        {
            return;
        }
        let Some(global) = context.global() else {
            return;
        };
        let name = CefString::from(FUNCTION);
        let mut handler = SendToBrowser::new();
        let Some(mut function) = v8_value_create_function(Some(&name), Some(&mut handler)) else {
            return;
        };
        global.set_value_bykey(
            Some(&name),
            Some(&mut function),
            V8Propertyattribute::default(),
        );
        context.eval(
            Some(&CefString::from(SCRIPT)),
            Some(&CefString::from("")),
            1,
            Some(&mut None),
            Some(&mut None),
        );
    }

    wrap_v8_handler! {
        struct SendToBrowser;

        impl V8Handler {
            fn execute(
                &self, _name: Option<&CefString>, _object: Option<&mut V8Value>,
                args: Option<&[Option<V8Value>]>, _result: Option<&mut Option<V8Value>>,
                _error: Option<&mut CefString>,
            ) -> i32 {
                let Some(value) = args.and_then(|args| args.first()).and_then(Option::as_ref) else {
                    return 1;
                };
                let Some(frame) = v8_context_get_current_context().and_then(|context| context.frame()) else {
                    return 1;
                };
                if value.is_string() == 0 || frame.is_main() != 1 {
                    return 1;
                }
                let payload = CefString::from(&value.string_value()).to_string();
                if payload.len() <= MAX_PAYLOAD
                    && let Some(mut message) = process_message_create(Some(&CefString::from(MESSAGE)))
                    && let Some(args) = message.argument_list()
                {
                    args.set_string(0, Some(&CefString::from(payload.as_str())));
                    frame.send_process_message(ProcessId::BROWSER, Some(&mut message));
                }
                1
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notification(title: &str) -> PageEvent {
        PageEvent::Notification {
            site: "example.com".into(),
            title: title.into(),
            body: String::new(),
            tag: String::new(),
        }
    }

    #[test]
    fn reports_parse_from_the_page_script() {
        let event: PageEvent =
            serde_json::from_str(r#"{"kind":"media","playing":true,"active":true,"title":"Song"}"#)
                .unwrap();
        assert_eq!(
            event,
            PageEvent::Media {
                playing: true,
                active: true,
                title: "Song".into()
            }
        );
        assert!(serde_json::from_str::<PageEvent>(r#"{"kind":"other"}"#).is_err());
    }

    #[test]
    fn a_media_report_without_active_is_not_media_the_person_can_resume() {
        // A page that only says it is not playing has no media: the browser shows no button.
        let event: PageEvent =
            serde_json::from_str(r#"{"kind":"media","playing":false,"title":"A page"}"#).unwrap();
        assert_eq!(
            event,
            PageEvent::Media {
                playing: false,
                active: false,
                title: "A page".into()
            }
        );
    }

    #[test]
    fn email_focus_report_names_only_the_field_kind() {
        let event: PageEvent = serde_json::from_str(
            r#"{"kind":"fillfield","field":"email","origin":"https://untrusted.example"}"#,
        )
        .unwrap();
        assert_eq!(
            event,
            PageEvent::FillField {
                origin: String::new(),
                field: FillField::Email
            }
        );
    }

    #[test]
    fn a_sign_in_parses_keeps_only_https_and_hides_its_password() {
        let event: PageEvent = serde_json::from_str(
            r#"{"kind":"login","user":"ana","password":"s3cret","origin":"https://evil.example"}"#,
        )
        .unwrap();
        let PageEvent::Login {
            origin,
            user,
            password,
        } = &event
        else {
            panic!("a sign-in");
        };
        assert!(origin.is_empty(), "the page never names the origin");
        assert_eq!((user.as_str(), password.as_str()), ("ana", "s3cret"));
        assert!(!format!("{event:?}").contains("s3cret"));
        assert_eq!(
            secure_origin("https://accounts.example:8443/login?next=/"),
            Some("https://accounts.example:8443".into())
        );
        assert_eq!(secure_origin("http://accounts.example/login"), None);
        assert_eq!(secure_origin("sid://settings"), None);
        let focus: PageEvent = serde_json::from_str(r#"{"kind":"newpassword"}"#).unwrap();
        assert!(matches!(focus, PageEvent::NewPassword { .. }));
        let field: PageEvent = serde_json::from_str(
            r#"{"kind":"fillfield","field":"card","origin":"https://evil.example"}"#,
        )
        .unwrap();
        assert_eq!(
            field,
            PageEvent::FillField {
                origin: String::new(),
                field: FillField::Card
            }
        );
        assert!(
            serde_json::from_str::<PageEvent>(r#"{"kind":"fillfield","field":"vault"}"#).is_err()
        );
    }

    #[test]
    fn only_the_latest_sign_in_of_a_page_waits() {
        let tab = browser_core::Tabs::default().open("https://example.com/".into());
        let mut queue = Queue::default();
        let now = Instant::now();
        for password in ["first", "second"] {
            let login = PageEvent::Login {
                origin: "https://example.com".into(),
                user: "ana".into(),
                password: password.into(),
            };
            queue.push(4, login, now);
        }
        let taken = queue.take(|_| Some(tab));
        assert_eq!(taken.len(), 1);
        assert!(matches!(&taken[0].1, PageEvent::Login { password, .. } if password == "second"));
    }

    #[test]
    fn notifications_are_rate_limited_per_page() {
        let tab = browser_core::Tabs::default().open("https://example.com/".into());
        let mut queue = Queue::default();
        let start = Instant::now();
        queue.push(1, notification("a"), start);
        queue.push(1, notification("b"), start + Duration::from_millis(100));
        queue.push(2, notification("c"), start + Duration::from_millis(100));
        queue.push(1, notification("d"), start + NOTIFICATION_INTERVAL);
        let titles: Vec<_> = queue
            .take(|browser| (browser == 1).then_some(tab))
            .into_iter()
            .map(|(_, event)| match event {
                PageEvent::Notification { title, .. } => title,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(titles, ["a", "d"]);
        assert_eq!(queue.pending.len(), 1);
    }

    #[test]
    fn only_the_latest_media_state_waits() {
        let mut queue = Queue::default();
        let now = Instant::now();
        for playing in [true, false, true] {
            queue.push(
                3,
                PageEvent::Media {
                    playing,
                    active: true,
                    title: String::new(),
                },
                now,
            );
        }
        assert_eq!(queue.pending.len(), 1);
        assert!(matches!(
            queue.pending[0].event,
            PageEvent::Media { playing: true, .. }
        ));
    }
}
