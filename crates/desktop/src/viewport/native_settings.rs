//! Settings drawn in GPUI, on Sid's design tokens (`design_tokens`), as the design canvas draws
//! it: a column on the left with the title, the search and the list of sections, and the section
//! shown beside it, its title and line over cards of rows.
//!
//! It is drawn over the page of Settings it stands for, which stays loaded beneath it: the address,
//! the history and every section not drawn here yet are the page's, and going from one section to
//! another loads the page's address. The sections move here one at a time; `Section` names those
//! that have.

mod about;
mod accessibility;
mod account;
mod agent;
mod annotations;
mod appearance;
mod autofill;
mod choices;
mod collections;
mod command_line;
mod connected_apps;
mod content;
mod content_site;
mod days;
mod detail;
mod diary;
mod display;
mod downloads;
mod entries;
mod extensions;
mod forms;
mod found;
mod gestures;
mod icons;
mod keys;
mod languages;
mod lasso;
mod library;
mod limits;
mod memory;
mod parts;
mod performance;
mod plugins;
mod privacy;
mod profiles;
mod search;
mod sections;
mod seen;
mod shortcuts;
mod side;
mod start_page;
mod startup;
mod system;
#[cfg(test)]
mod tests;
mod theme;
mod tor;
mod web_apps;
mod wire;

use std::sync::OnceLock;

use browser_core::{InternalUrl, Route};
use design_tokens::{Tokens, text};
use design_ui::{Page, SectionHead};
use gpui::{App, Context, FontWeight, Window, div, prelude::*};

pub(crate) use design_ui::glyph;
pub(crate) use detail::Detail;
pub(crate) use found::first_found;
pub(crate) use icons::icon;
pub(crate) use side::first_match;

use crate::{locale::t, window::BrowserWindow};
use entries::{Entry, GROUPS, LIBRARY};

/// A section of Settings drawn here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    Appearance,
    Search,
    Privacy,
    Content,
    Tor,
    Reset,
    Profiles,
    Keys,
    SignIn,
    Autofill,
    Account,
    Agent,
    Memory,
    WebApps,
    CommandLine,
    Diary,
    Plugins,
    ConnectedApps,
    Lasso,
    Extensions,
    About,
    Highlights,
    Collections,
    History,
    Bookmarks,
    DefaultBrowser,
    OnStartup,
    StartPage,
    Performance,
    Downloads,
    Languages,
    Gestures,
    Accessibility,
    System,
}

impl Section {
    /// The section an address shows, when it is a section of Settings drawn here.
    pub(crate) fn of(address: &str) -> Option<Self> {
        Self::of_url(&settings_url(address)?)
    }

    /// The same, for an address of Settings read already.
    fn of_url(url: &InternalUrl) -> Option<Self> {
        // Some sections have a second name too, Chrome's among them, and Settings opens on You
        // and the Agent.
        match url.path.as_str() {
            "" => Some(Self::Agent),
            "defaultBrowser" => Some(Self::DefaultBrowser),
            "onStartup" | "startup" => Some(Self::OnStartup),
            "start-page" | "tabs" => Some(Self::StartPage),
            "performance" => Some(Self::Performance),
            "downloads" => Some(Self::Downloads),
            "languages" => Some(Self::Languages),
            "appearance" | "fonts" => Some(Self::Appearance),
            "search" | "searchEngines" => Some(Self::Search),
            "privacy" | "clearBrowserData" => Some(Self::Privacy),
            // A site's own page belongs to Site Settings.
            "content" | "content/site" | "content/all" | "site-settings" => Some(Self::Content),
            "tor" => Some(Self::Tor),
            "profiles" | "people" => Some(Self::Profiles),
            "keys" => Some(Self::Keys),
            "sign-in" | "signin" | "passwords" => Some(Self::SignIn),
            "autofill" | "payments" | "addresses" => Some(Self::Autofill),
            "account" => Some(Self::Account),
            "agent" => Some(Self::Agent),
            "memory" | "vault" => Some(Self::Memory),
            "webapps" => Some(Self::WebApps),
            "command-line" | "terminal" => Some(Self::CommandLine),
            "diary" => Some(Self::Diary),
            "plugins" => Some(Self::Plugins),
            "connected-apps" | "apps" => Some(Self::ConnectedApps),
            "lasso" => Some(Self::Lasso),
            "extensions" => Some(Self::Extensions),
            // Its credits stay the page's own (`help/credits`).
            "help" => Some(Self::About),
            "annotations" => Some(Self::Highlights),
            "collections" => Some(Self::Collections),
            // Clearing it has an address of its own, which clears it straight away.
            "history" | "history/clear" => Some(Self::History),
            "bookmarks" => Some(Self::Bookmarks),
            "reset" | "resetProfileSettings" => Some(Self::Reset),
            "gestures" => Some(Self::Gestures),
            "accessibility" => Some(Self::Accessibility),
            "system" => Some(Self::System),
            _ => None,
        }
    }

    /// Its id in the list of sections.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::DefaultBrowser => "defaultBrowser",
            Self::OnStartup => "onStartup",
            Self::StartPage => "start-page",
            Self::Performance => "performance",
            Self::Downloads => "downloads",
            Self::Languages => "languages",
            Self::Appearance => "appearance",
            Self::Search => "search",
            Self::Privacy => "privacy",
            Self::Content => "content",
            Self::Tor => "tor",
            Self::Profiles => "profiles",
            Self::Keys => "keys",
            Self::SignIn => "sign-in",
            Self::Autofill => "autofill",
            Self::Account => "account",
            Self::Agent => "agent",
            Self::Memory => "memory",
            Self::WebApps => "webapps",
            Self::CommandLine => "command-line",
            Self::Diary => "diary",
            Self::Plugins => "plugins",
            Self::ConnectedApps => "connected-apps",
            Self::Lasso => "lasso",
            Self::Extensions => "extensions",
            Self::About => "help",
            Self::Highlights => "annotations",
            Self::Collections => "collections",
            Self::History => "history",
            Self::Bookmarks => "bookmarks",
            Self::Reset => "reset",
            Self::Gestures => "gestures",
            Self::Accessibility => "accessibility",
            Self::System => "system",
        }
    }

    fn entry(self) -> Option<&'static Entry> {
        // The library's pages are reached from the browser's menu, not the list: they are named
        // as the page names them, and no entry of the list is marked (`navigation.rs`).
        GROUPS
            .iter()
            .flat_map(|(_, entries)| *entries)
            .chain(LIBRARY)
            .find(|entry| entry.id == self.id())
    }
}

/// What the window draws of Settings over the page in front: a section of its list, or a page that
/// is none (what this build is, the task manager, the downloads).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Section(Section),
    Detail(Detail),
}

/// An address of Settings, read: none for an address that is another page's.
fn settings_url(address: &str) -> Option<InternalUrl> {
    match browser_core::route(address)? {
        Route::Page(url) if url.host == "settings" => Some(url),
        _ => None,
    }
}

impl Shown {
    /// What an address shows, when Settings draws it.
    pub(crate) fn of(address: &str) -> Option<Self> {
        Self::of_url(&settings_url(address)?)
    }

    /// The same, for an address read already.
    pub(crate) fn of_url(url: &InternalUrl) -> Option<Self> {
        if url.host != "settings" {
            return None;
        }
        Section::of_url(url)
            .map(Self::Section)
            .or_else(|| Detail::of_url(url).map(Self::Detail))
    }

    /// The section marked in the list while this is shown.
    pub(crate) fn section(self) -> Option<Section> {
        match self {
            Self::Section(section) => Some(section),
            Self::Detail(detail) => detail.section(),
        }
    }
}

/// What a section is drawn with: the tokens, the weight of medium text in the face Settings is
/// drawn in, the browser and window it is drawn in (the menu open, the fields typed in, the
/// sheet open, the window's size), and the address it is drawn for (a site's page, the kind of
/// app shown).
#[derive(Clone, Copy)]
pub(super) struct Look<'a> {
    pub tk: Tokens,
    pub medium: FontWeight,
    pub browser: &'a BrowserWindow,
    pub window: &'a Window,
    pub address: &'a str,
}

impl<'a> Look<'a> {
    /// What Settings is drawn with in `browser`'s window.
    pub(super) fn of(browser: &'a BrowserWindow, window: &'a Window, cx: &App) -> Self {
        Self {
            tk: Tokens::of(!browser.is_light()),
            medium: text::medium(family(cx)),
            browser,
            window,
            address: browser.settings_address().unwrap_or_default(),
        }
    }

    /// The same, drawn for the section's own address: what the sections say when no site and no
    /// kind of app is chosen.
    pub(super) fn plain_address(self) -> Self {
        Self {
            address: "sid://settings",
            ..self
        }
    }
}

/// The face Settings is drawn in: Figtree where it is installed, the system's where it is not.
fn family(cx: &App) -> &'static str {
    static FAMILY: OnceLock<&'static str> = OnceLock::new();
    FAMILY.get_or_init(|| text::family(&cx.text_system().all_font_names()))
}

pub(super) fn render(
    browser: &BrowserWindow,
    shown: Shown,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let look = Look::of(browser, window, cx);
    let (tk, medium) = (look.tk, look.medium);
    let family = family(cx);
    let query = browser.settings_search.read(cx).text().to_owned();
    // What is typed in the search shows what it found in place of the section; the section a
    // search led to has the rows it found lit, and the page scrolled to the first of them.
    let (title, line, status, body, sheet) = if found::words(&query).is_empty() {
        let address = browser.settings_address().unwrap_or_default();
        match shown {
            Shown::Section(section) => {
                let (title, line) = section
                    .entry()
                    .map_or(("", ""), |entry| (t(entry.title), t(entry.detail)));
                let (status, body, sheet) = browser.with_settings(|snap| {
                    let body = seen::lighting(
                        found::found_words(address),
                        (&browser.settings_scroll, address.to_owned().into()),
                        || sections::body(section, snap, &look, cx),
                    );
                    (
                        snap.status.clone(),
                        body,
                        sections::sheet(section, snap, &look, cx),
                    )
                });
                (title.to_owned(), line.to_owned(), status, body, sheet)
            }
            Shown::Detail(detail) => {
                let (title, line) = detail.head();
                let (status, body, sheet) = browser.with_settings(|snap| {
                    (
                        snap.status.clone(),
                        detail::body(detail, snap, &look, cx),
                        detail::sheet(detail, snap, &look, cx),
                    )
                });
                (title, line, status, body, sheet)
            }
        }
    } else {
        let (heading, body) = found::results(tk, medium, &look, cx, &query);
        let status = browser.with_settings(|snap| snap.status.clone());
        (heading, String::new(), status, body, None)
    };
    div()
        .id("native-settings")
        .absolute()
        .inset_0()
        .flex()
        .rounded(design_tokens::pane::RADIUS)
        .bg(tk.panel)
        .text_color(tk.ink)
        .font_family(family)
        .text_size(text::BODY.size)
        .line_height(text::BODY.line_height)
        .child(side::render(
            browser,
            shown.section(),
            tk,
            medium,
            window,
            cx,
        ))
        .child(
            Page::new("native-settings-content")
                .scroll(&browser.settings_scroll)
                .when_some(status, |page, (said, error)| {
                    page.child(forms::feedback(tk, said.into(), error))
                })
                .child(SectionHead::new(parts::plain(tk), title).line(line))
                .children(body),
        )
        .when_some(sheet, |settings, sheet| settings.child(sheet))
}
