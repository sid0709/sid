//! The sections drawn in GPUI, by name: the rows of each, and the sheet that may be open over it.
//! Both the page that shows a section and the search over every section draw them from here.

use gpui::{AnyElement, Context};

use super::{
    Look, Section, about, accessibility, account, agent, annotations, appearance, autofill,
    collections, command_line, connected_apps, content, diary, downloads, extensions, gestures,
    keys, languages, lasso, library, memory, performance, plugins, privacy, profiles, search,
    start_page, startup, system, tor, web_apps,
};
use crate::{pages::PageSnapshot, window::BrowserWindow};

/// The rows and groups of a section, as the page shows them.
pub(super) fn body(
    section: Section,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    match section {
        Section::DefaultBrowser => system::default_browser(snap, look, cx),
        Section::OnStartup => startup::render(snap, look, cx),
        Section::StartPage => start_page::render(snap, look, cx),
        Section::Performance => performance::render(snap, look, cx),
        Section::Downloads => downloads::render(snap, look, cx),
        Section::Languages => languages::render(snap, look, cx),
        Section::Appearance => appearance::render(snap, look, cx),
        Section::Search => search::render(snap, look, cx),
        Section::Privacy => privacy::render(snap, look, cx),
        Section::Content => content::render(snap, look, cx),
        Section::Tor => tor::render(snap, look, cx),
        Section::Profiles => profiles::render(snap, look, cx),
        Section::Keys => keys::render(snap, look, cx),
        Section::SignIn => autofill::sign_in(snap, look, cx),
        Section::Autofill => autofill::autofill(snap, look, cx),
        Section::Account => account::render(snap, look, cx),
        Section::Agent => agent::render(snap, look, cx),
        Section::Memory => memory::render(snap, look, cx),
        Section::WebApps => web_apps::render(snap, look, cx),
        Section::CommandLine => command_line::render(snap, look, cx),
        Section::Diary => diary::render(snap, look, cx),
        Section::Plugins => plugins::render(snap, look, cx),
        Section::ConnectedApps => connected_apps::render(snap, look, cx),
        Section::Lasso => lasso::render(snap, look, cx),
        Section::Extensions => extensions::render(snap, look, cx),
        Section::About => about::render(snap, look, cx),
        Section::Highlights => annotations::render(snap, look, cx),
        Section::Collections => collections::render(snap, look, cx),
        Section::History => library::history(snap, look, cx),
        Section::Bookmarks => library::bookmarks(snap, look, cx),
        Section::Reset => tor::reset(look, cx),
        Section::Gestures => gestures::render(snap, look, cx),
        Section::Accessibility => accessibility::render(snap, look, cx),
        Section::System => system::system(snap, look, cx),
    }
}

/// The sheet open over a section, if one is.
pub(super) fn sheet(
    section: Section,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    match section {
        Section::Performance => performance::sheet(snap, look, cx),
        Section::Languages => languages::sheet(snap, look, cx),
        Section::StartPage => start_page::sheet(look, cx),
        Section::Accessibility => accessibility::sheet(look, cx),
        Section::Search => search::sheet(snap, look, cx),
        Section::Privacy => privacy::sheet(snap, look, cx),
        Section::Content => content::sheet(look, cx),
        Section::Tor => tor::sheet(look, cx),
        Section::Profiles => profiles::sheet(look, cx),
        Section::Keys => keys::sheet(snap, look, cx),
        Section::SignIn | Section::Autofill => autofill::sheet(snap, look, cx),
        Section::Account => account::sheet(snap, look, cx),
        Section::Agent => agent::sheet(snap, look, cx),
        Section::Memory => memory::sheet(snap, look, cx),
        Section::WebApps => web_apps::sheet(snap, look, cx),
        Section::Diary => diary::sheet(look, cx),
        Section::Plugins => plugins::sheet(snap, look, cx),
        Section::ConnectedApps => connected_apps::sheet(snap, look, cx),
        Section::Lasso => lasso::sheet(snap, look, cx),
        Section::Highlights => annotations::sheet(snap, look, cx),
        Section::Collections => collections::sheet(snap, look, cx),
        Section::History => library::history_sheet(look, cx),
        Section::Bookmarks => library::bookmarks_sheet(snap, look, cx),
        Section::Reset => tor::reset_sheet(look, cx),
        _ => None,
    }
}
