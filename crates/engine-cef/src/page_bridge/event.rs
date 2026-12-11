//! What a page reports through the bridge: the events and how they are trimmed.

use serde::Deserialize;

use super::{MAX_ADDRESS, MAX_BODY, MAX_TITLE, MAX_USER};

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
    /// The person held a link pressed, or clicked it with Shift and Option, to preview it. The
    /// address is checked here to be a web page's.
    Peek {
        #[serde(default)]
        address: String,
    },
    /// The page was pinch-zoomed in, or back out to its own size.
    Zoom {
        #[serde(default)]
        zoomed: bool,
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
            Self::Peek { .. } => formatter.debug_struct("Peek").finish_non_exhaustive(),
            Self::Zoom { zoomed } => formatter
                .debug_struct("Zoom")
                .field("zoomed", zoomed)
                .finish(),
        }
    }
}

impl PageEvent {
    pub(super) fn clip(&mut self) {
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
            Self::Peek { address } => clip(address, MAX_ADDRESS),
            Self::NewPassword { .. }
            | Self::FillField { .. }
            | Self::Gesture { .. }
            | Self::Zoom { .. } => {}
        }
    }
}

/// A link's address as a web page's, or none: only `http` and `https` addresses with a host and
/// no user name or password in them are previewed.
pub(super) fn web_link(address: &str) -> Option<String> {
    browser_core::web_address(address).filter(|link| link.starts_with("http"))
}

/// The origin of a page on HTTPS, the only pages whose sign-ins are offered for saving.
pub(super) fn secure_origin(address: &str) -> Option<String> {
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
