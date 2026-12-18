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
mod diary;
mod display;
mod downloads;
mod extensions;
mod forms;
mod gestures;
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

use browser_core::Route;
use design_tokens::{Tokens, text};
use design_ui::{Page, SectionHead};
use gpui::{App, Context, FontWeight, Window, div, prelude::*};

pub(crate) use design_ui::glyph;
pub(crate) use side::first_match;

use crate::{
    locale::t,
    pages::settings_shared::{Entry, GROUPS, LIBRARY},
    window::BrowserWindow,
};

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
        let Some(Route::Page(url)) = browser_core::route(address) else {
            return None;
        };
        if url.host != "settings" {
            return None;
        }
        // The page knows some sections by a second name too, Chrome's among them, and Settings
        // opens on You and the Agent (`pages/settings.rs`).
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

/// What a section is drawn with: the tokens, the weight of medium text in the face Settings is
/// drawn in, and the browser and window it is drawn in (the menu open, the fields typed in, the
/// sheet open, the window's size).
pub(super) struct Look<'a> {
    pub tk: Tokens,
    pub medium: FontWeight,
    pub browser: &'a BrowserWindow,
    pub window: &'a Window,
}

/// The face Settings is drawn in: Figtree where it is installed, the system's where it is not.
fn family(cx: &App) -> &'static str {
    static FAMILY: OnceLock<&'static str> = OnceLock::new();
    FAMILY.get_or_init(|| text::family(&cx.text_system().all_font_names()))
}

pub(super) fn render(
    browser: &BrowserWindow,
    section: Section,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let tk = Tokens::of(!browser.is_light());
    let family = family(cx);
    let medium = text::medium(family);
    let (title, line) = section
        .entry()
        .map_or(("", ""), |entry| (t(entry.title), t(entry.detail)));
    let look = Look {
        tk,
        medium,
        browser,
        window,
    };
    let (status, body, sheet) = browser.with_settings(|snap| {
        let body = match section {
            Section::DefaultBrowser => system::default_browser(snap, &look, cx),
            Section::OnStartup => startup::render(snap, &look, cx),
            Section::StartPage => start_page::render(snap, &look, cx),
            Section::Performance => performance::render(snap, &look, cx),
            Section::Downloads => downloads::render(snap, &look, cx),
            Section::Languages => languages::render(snap, &look, cx),
            Section::Appearance => appearance::render(snap, &look, cx),
            Section::Search => search::render(snap, &look, cx),
            Section::Privacy => privacy::render(snap, &look, cx),
            Section::Content => content::render(snap, &look, cx),
            Section::Tor => tor::render(snap, &look, cx),
            Section::Profiles => profiles::render(snap, &look, cx),
            Section::Keys => keys::render(snap, &look, cx),
            Section::SignIn => autofill::sign_in(snap, &look, cx),
            Section::Autofill => autofill::autofill(snap, &look, cx),
            Section::Account => account::render(snap, &look, cx),
            Section::Agent => agent::render(snap, &look, cx),
            Section::Memory => memory::render(snap, &look, cx),
            Section::WebApps => web_apps::render(snap, &look, cx),
            Section::CommandLine => command_line::render(snap, &look, cx),
            Section::Diary => diary::render(snap, &look, cx),
            Section::Plugins => plugins::render(snap, &look, cx),
            Section::ConnectedApps => connected_apps::render(snap, &look, cx),
            Section::Lasso => lasso::render(snap, &look, cx),
            Section::Extensions => extensions::render(snap, &look, cx),
            Section::About => about::render(snap, &look, cx),
            Section::Highlights => annotations::render(snap, &look, cx),
            Section::Collections => collections::render(snap, &look, cx),
            Section::History => library::history(snap, &look, cx),
            Section::Bookmarks => library::bookmarks(snap, &look, cx),
            Section::Reset => tor::reset(&look, cx),
            Section::Gestures => gestures::render(snap, &look, cx),
            Section::Accessibility => accessibility::render(snap, &look, cx),
            Section::System => system::system(snap, &look, cx),
        };
        let sheet = match section {
            Section::Performance => performance::sheet(snap, &look, cx),
            Section::Languages => languages::sheet(snap, &look, cx),
            Section::StartPage => start_page::sheet(&look, cx),
            Section::Accessibility => accessibility::sheet(&look, cx),
            Section::Search => search::sheet(snap, &look, cx),
            Section::Privacy => privacy::sheet(snap, &look, cx),
            Section::Content => content::sheet(&look, cx),
            Section::Tor => tor::sheet(&look, cx),
            Section::Profiles => profiles::sheet(&look, cx),
            Section::Keys => keys::sheet(snap, &look, cx),
            Section::SignIn | Section::Autofill => autofill::sheet(snap, &look, cx),
            Section::Account => account::sheet(snap, &look, cx),
            Section::Agent => agent::sheet(snap, &look, cx),
            Section::Memory => memory::sheet(snap, &look, cx),
            Section::WebApps => web_apps::sheet(snap, &look, cx),
            Section::Diary => diary::sheet(&look, cx),
            Section::Plugins => plugins::sheet(snap, &look, cx),
            Section::ConnectedApps => connected_apps::sheet(snap, &look, cx),
            Section::Lasso => lasso::sheet(snap, &look, cx),
            Section::Highlights => annotations::sheet(snap, &look, cx),
            Section::Collections => collections::sheet(snap, &look, cx),
            Section::History => library::history_sheet(&look, cx),
            Section::Bookmarks => library::bookmarks_sheet(snap, &look, cx),
            Section::Reset => tor::reset_sheet(&look, cx),
            _ => None,
        };
        (snap.status.clone(), body, sheet)
    });
    div()
        .id("native-settings")
        .absolute()
        .inset_0()
        .flex()
        .bg(tk.panel)
        .text_color(tk.ink)
        .font_family(family)
        .text_size(text::BODY.size)
        .line_height(text::BODY.line_height)
        .child(side::render(browser, section, tk, medium, window, cx))
        .child(
            Page::new("native-settings-content")
                .when_some(status, |page, (said, error)| {
                    page.child(forms::feedback(tk, said.into(), error))
                })
                .child(SectionHead::new(parts::plain(tk), title).line(line))
                .children(body),
        )
        .when_some(sheet, |settings, sheet| settings.child(sheet))
}
